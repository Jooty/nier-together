use core::cell::Cell;
use core::ffi::c_void;
use core::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use automata_game::address::ACTION_STATE_POST_FUNCTION;
use automata_game::partner::code_starts_with;
use automata_game::signal_replay::{
    ACTION_STATE_POST_FUNCTION_START, MOST_POSTS_QUEUED, ObservedPost, SIGNAL_KEY_BYTES,
    SIGNAL_STATE_READ_BYTES, signal_hook_missing_line,
};
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::story_step_hooks::{hook, inside_a_state_change};

static ORIGINAL_POST: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static RECORDING: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<ObservedPost>> = Mutex::new(Vec::new());

thread_local! {
    static REPLAYING: Cell<bool> = const { Cell::new(false) };
}

type PostState = unsafe extern "system" fn(usize, usize, usize) -> u8;

/// Hooks the game's action-state post after checking its start; installs nothing when the start
/// differs.
pub fn install_signal_post_hook(calls: &GameCalls) -> bool {
    let starts_as_noted = calls
        .read_bytes(
            ACTION_STATE_POST_FUNCTION,
            ACTION_STATE_POST_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &ACTION_STATE_POST_FUNCTION_START[..]));
    if !starts_as_noted {
        log_line(&signal_hook_missing_line(
            "action-state post",
            calls.address_value(ACTION_STATE_POST_FUNCTION),
        ));
        return false;
    }
    hook(
        "action-state post (signals)",
        calls,
        ACTION_STATE_POST_FUNCTION,
        post_detour as *const (),
        &ORIGINAL_POST,
    )
}

/// While false the detour only calls the original.
pub fn set_signal_posts_recorded(recorded: bool) {
    RECORDING.store(recorded, Ordering::Release);
    if !recorded && let Ok(mut queue) = QUEUE.lock() {
        queue.clear();
    }
}

pub fn take_observed_posts() -> Vec<ObservedPost> {
    QUEUE
        .lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default()
}

/// Posts made inside `call` are ours: the detour does not record them.
pub fn run_as_a_signal_replay<T>(call: impl FnOnce() -> T) -> T {
    let before = REPLAYING.with(|flag| flag.replace(true));
    let result = call();
    REPLAYING.with(|flag| flag.set(before));
    result
}

#[expect(
    unsafe_code,
    reason = "calls the original post through the trampoline MinHook built"
)]
extern "system" fn post_detour(map: usize, key: usize, state: usize) -> u8 {
    if RECORDING.load(Ordering::Acquire)
        && key != 0
        && state != 0
        && !REPLAYING.with(Cell::get)
        && let Ok(mut queue) = QUEUE.try_lock()
        && queue.len() < MOST_POSTS_QUEUED
    {
        queue.push(read_post(key, state));
    }
    let original = ORIGINAL_POST.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    // SAFETY: the trampoline continues into the original function with the game's arguments.
    unsafe { core::mem::transmute::<*mut c_void, PostState>(original)(map, key, state) }
}

#[expect(
    unsafe_code,
    reason = "reads the key and state the game passed to the hooked post"
)]
fn read_post(key: usize, state: usize) -> ObservedPost {
    let mut key_bytes = [0_u8; SIGNAL_KEY_BYTES];
    let mut state_bytes = [0_u8; SIGNAL_STATE_READ_BYTES];
    // SAFETY: the original post reads the 16-byte key and the state's fields up to +0x14 (the
    // noted start copies the key with one 16-byte load and reads +0, +8 and +0x10 of the state).
    unsafe {
        ptr::copy_nonoverlapping(key as *const u8, key_bytes.as_mut_ptr(), SIGNAL_KEY_BYTES);
        ptr::copy_nonoverlapping(
            state as *const u8,
            state_bytes.as_mut_ptr(),
            SIGNAL_STATE_READ_BYTES,
        );
    }
    ObservedPost::from_bytes(key_bytes, &state_bytes, inside_a_state_change())
}
