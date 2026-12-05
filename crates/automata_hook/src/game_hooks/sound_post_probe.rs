use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::SOUND_POST_BY_NAME_FUNCTION;
use automata_game::minute_line_budget::MinuteLineBudget;
use automata_game::partner::code_starts_with;
use automata_game::prologue_probes::{
    SOUND_NAME_MOST_BYTES, SOUND_POST_BY_NAME_FUNCTION_START, SOUND_POST_LINES_LOGGED_PER_MINUTE,
    SOUND_POST_LOGGED_AFTER_AN_EVENT_MS, sound_post_line,
};
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::budgeted_log::log_within;
use crate::game_calls::GameCalls;
use crate::game_hooks::prologue_trace::event_trace;

static ORIGINAL_POST_BY_NAME: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PROBE_CALLS: OnceLock<GameCalls> = OnceLock::new();
static POST_LINES: Mutex<MinuteLineBudget> =
    Mutex::new(MinuteLineBudget::new(SOUND_POST_LINES_LOGGED_PER_MINUTE));

type PostByName = unsafe extern "system" fn(usize, u32) -> usize;

/// Hooks the plain sound post by name to log the posts made while an event plays or just after
/// one; changes nothing the game does. False, with nothing hooked, when the function does not
/// start as noted.
pub fn install_sound_post_probe(calls: GameCalls) -> bool {
    let starts_as_noted = calls
        .read_bytes(
            SOUND_POST_BY_NAME_FUNCTION,
            SOUND_POST_BY_NAME_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &SOUND_POST_BY_NAME_FUNCTION_START));
    if !starts_as_noted || PROBE_CALLS.set(calls).is_err() {
        log_line(
            "probe: the sound post by name does not start as noted, sound posts are not logged",
        );
        return false;
    }
    super::story_step_hooks::hook(
        "sound post by name (a probe: one line per post around an event)",
        &calls,
        SOUND_POST_BY_NAME_FUNCTION,
        post_by_name_detour as *const (),
        &ORIGINAL_POST_BY_NAME,
    )
}

#[expect(
    unsafe_code,
    reason = "calls the original sound post through the trampoline MinHook built"
)]
extern "system" fn post_by_name_detour(name: usize, flags: u32) -> usize {
    let original = ORIGINAL_POST_BY_NAME.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    log_the_post(name);
    // SAFETY: the trampoline continues into the original function with the game's arguments.
    unsafe { core::mem::transmute::<*mut c_void, PostByName>(original)(name, flags) }
}

fn log_the_post(name: usize) {
    let now_ms = net_clock_ms();
    let trace = event_trace();
    let Some(calls) = PROBE_CALLS.get() else {
        return;
    };
    if name == 0 || !trace.plays_or_played_within(now_ms, SOUND_POST_LOGGED_AFTER_AN_EVENT_MS) {
        return;
    }
    let line = || {
        let text = calls.read_bounded_c_string_at(name as u64, SOUND_NAME_MOST_BYTES);
        sound_post_line(&text, now_ms, &trace)
    };
    if trace.sound_posts_are_always_logged() {
        log_line(&line());
        return;
    }
    log_within(&POST_LINES, "probe: sound post lines", line);
}
