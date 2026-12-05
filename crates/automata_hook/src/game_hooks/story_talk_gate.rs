use core::ffi::c_void;
use core::ptr;
use std::panic;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use automata_game::address::{GameAddress, TALK_POST_FUNCTION};
use automata_game::partner::code_starts_with;
use automata_game::story_steps::{
    TALK_POST_FUNCTION_START, TalkLeftNamed, goal_the_talk_belongs_to, talk_gate_hook_missing_line,
    talk_gate_on_line, talk_left_to_the_host_line,
};
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::story_gate::call_is_ours;

static ORIGINAL_TALK_POST: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static TALKS_GUARDED: AtomicBool = AtomicBool::new(false);
static TALK_CALLS: OnceLock<GameCalls> = OnceLock::new();
static LEFT_NAMED: Mutex<Option<TalkLeftNamed>> = Mutex::new(None);

type TalkPost = unsafe extern "system" fn(usize);

/// Hooks the game's talk post (it posts `ON_TALK` to the target behind a talk) after checking its
/// start; installs nothing when it differs.
pub fn install_story_talk_gate(calls: &GameCalls) -> bool {
    let starts_as_noted = calls
        .read_bytes(TALK_POST_FUNCTION, TALK_POST_FUNCTION_START.len())
        .is_ok_and(|found| code_starts_with(&found, &TALK_POST_FUNCTION_START));
    if !starts_as_noted {
        log_line(&talk_gate_hook_missing_line(
            calls.address_value(TALK_POST_FUNCTION),
        ));
        return false;
    }
    if TALK_CALLS.set(*calls).is_err() {
        return false;
    }
    hook(calls, TALK_POST_FUNCTION)
}

/// True on the guest's copy while the story steps hold and apply: the talks of story targets are the host's.
pub fn set_story_talks_guarded(guarded: bool) {
    if TALKS_GUARDED.swap(guarded, Ordering::AcqRel) != guarded && guarded {
        log_line(&talk_gate_on_line());
    }
}

fn hook(calls: &GameCalls, function: GameAddress) -> bool {
    #[expect(
        unsafe_code,
        reason = "hooks the game's talk post; the replacement has the signature of the original"
    )]
    // SAFETY: the address is the talk post of the verified build whose start was just checked,
    // and the replacement takes the target behaviour and returns nothing, as the original does.
    unsafe {
        kindred_hook::detour::hook_address(
            "talk post (story talks)",
            calls.address_value(function) as usize,
            talk_post_detour as *const () as *mut c_void,
            &ORIGINAL_TALK_POST,
        )
    }
}

#[expect(
    unsafe_code,
    reason = "calls the original talk post through the trampoline MinHook built"
)]
extern "system" fn talk_post_detour(target: usize) {
    if TALKS_GUARDED.load(Ordering::Acquire)
        && target != 0
        && !call_is_ours()
        && let Some(calls) = TALK_CALLS.get()
        && panic::catch_unwind(|| leaves_the_talk_to_the_host(calls, target)).unwrap_or(false)
    {
        return;
    }
    let original = ORIGINAL_TALK_POST.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    // SAFETY: the trampoline continues into the original talk post with the game's target.
    unsafe { core::mem::transmute::<*mut c_void, TalkPost>(original)(target) }
}

fn leaves_the_talk_to_the_host(calls: &GameCalls, target: usize) -> bool {
    let goal_targets = calls.running_goal_targets();
    if goal_targets.is_empty() {
        return false;
    }
    let Some(handle) = calls.entity_handle_of_body(target) else {
        return false;
    };
    let entries = calls.layout_entries_of_handle(handle);
    let Some(goal) = goal_the_talk_belongs_to(&goal_targets, &entries) else {
        return false;
    };
    let is_new = LEFT_NAMED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(TalkLeftNamed::default)
        .is_new(goal);
    if is_new {
        log_line(&talk_left_to_the_host_line(goal, &entries));
    }
    true
}
