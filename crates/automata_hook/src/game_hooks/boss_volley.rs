use core::cell::Cell;
use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::FIRE_VOLLEY_FUNCTION;
use automata_game::boss_volley::{
    FIRE_VOLLEY_FUNCTION_START, VOLLEY_TIMER_DUE_VALUE, VOLLEY_TIMER_OFFSET, VolleyStep,
    volley_fired, volley_hook_missing_line, volley_hook_on_line, volley_step,
};
use automata_game::partner::code_starts_with;
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::enemy_ai_hold::volley_lead_of;

static ORIGINAL_FIRE_VOLLEY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static VOLLEY_CALLS: OnceLock<GameCalls> = OnceLock::new();
static VOLLEYS_FIRED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static OWN_VOLLEYS_SKIPPED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static A_HEARD_VOLLEY_IS_REPLAYED: Cell<bool> = const { Cell::new(false) };
}

type FireVolley = unsafe extern "system" fn(usize);

/// Hooks the boss's fire function after checking its start; installs nothing when it differs.
pub fn install_boss_volley_hook(calls: GameCalls) -> bool {
    let start_matches = calls
        .read_bytes(FIRE_VOLLEY_FUNCTION, FIRE_VOLLEY_FUNCTION_START.len())
        .is_ok_and(|found| code_starts_with(&found, &FIRE_VOLLEY_FUNCTION_START));
    if !start_matches {
        log_line(&volley_hook_missing_line(
            calls.address_value(FIRE_VOLLEY_FUNCTION),
        ));
        return false;
    }
    if VOLLEY_CALLS.set(calls).is_err() {
        return false;
    }
    #[expect(
        unsafe_code,
        reason = "hooks the boss's fire function; the replacement has the signature of the original"
    )]
    // SAFETY: the address is the boss fire function of the verified build and its start was
    // just checked; the replacement forwards the one argument or none.
    let hooked = unsafe {
        kindred_hook::detour::hook_address(
            "boss fire function (the host tells each volley, the guest fires on each heard)",
            calls.address_value(FIRE_VOLLEY_FUNCTION) as usize,
            fire_volley_detour as *const () as *mut c_void,
            &ORIGINAL_FIRE_VOLLEY,
        )
    };
    if hooked {
        log_line(&volley_hook_on_line());
    }
    hooked
}

/// The bodies of the bosses this copy led and that fired a volley since the last call.
pub fn take_volleys_fired() -> Vec<usize> {
    VOLLEYS_FIRED
        .lock()
        .map(|mut fired| core::mem::take(&mut *fired))
        .unwrap_or_default()
}

pub fn take_own_volleys_skipped() -> u32 {
    OWN_VOLLEYS_SKIPPED.swap(0, Ordering::Relaxed)
}

/// Makes the boss fire one volley now with this copy's own skeleton and part counters, as the
/// host's did; game thread only, on a body resolved from its live handle this frame.
///
/// # Safety
/// `body` must be a live boss body that the fire function takes.
#[expect(
    unsafe_code,
    reason = "calls the original fire function through the trampoline MinHook built"
)]
pub unsafe fn replay_volley(body: usize) -> bool {
    let original = ORIGINAL_FIRE_VOLLEY.load(Ordering::Acquire);
    let Some(calls) = VOLLEY_CALLS.get() else {
        return false;
    };
    if original.is_null()
        || calls
            .write_f32_at(body as u64 + VOLLEY_TIMER_OFFSET, VOLLEY_TIMER_DUE_VALUE)
            .is_err()
    {
        return false;
    }
    let before = A_HEARD_VOLLEY_IS_REPLAYED.replace(true);
    // SAFETY: the trampoline continues into the original function with the live body.
    unsafe { core::mem::transmute::<*mut c_void, FireVolley>(original)(body) };
    A_HEARD_VOLLEY_IS_REPLAYED.set(before);
    true
}

#[expect(
    unsafe_code,
    reason = "calls the original fire function through the trampoline MinHook built"
)]
extern "system" fn fire_volley_detour(body: usize) {
    let original = ORIGINAL_FIRE_VOLLEY.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    let fire = || {
        // SAFETY: the trampoline continues into the original function with the game's argument.
        unsafe { core::mem::transmute::<*mut c_void, FireVolley>(original)(body) }
    };
    match volley_step(volley_lead_of(body), A_HEARD_VOLLEY_IS_REPLAYED.get()) {
        VolleyStep::Skip => {
            OWN_VOLLEYS_SKIPPED.fetch_add(1, Ordering::Relaxed);
        }
        VolleyStep::FireOwn => fire(),
        VolleyStep::FireOwnAndTell => {
            let timer = || {
                VOLLEY_CALLS
                    .get()
                    .and_then(|calls| calls.read_f32_at(body as u64 + VOLLEY_TIMER_OFFSET).ok())
            };
            let before = timer();
            fire();
            if let (Some(before), Some(after)) = (before, timer())
                && volley_fired(before, after)
                && let Ok(mut fired) = VOLLEYS_FIRED.lock()
            {
                fired.push(body);
            }
        }
    }
}
