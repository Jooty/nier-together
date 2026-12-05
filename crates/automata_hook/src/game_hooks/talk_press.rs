use core::ffi::c_void;
use core::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use automata_game::address::{
    CONTROLLER_STOPPING_MODE_VALUE, UI_CONFIRM_TRIGGER_FUNCTION, UI_INPUT_OBJECT,
};
use automata_game::partner::code_starts_with;
use automata_game::talk_follow::{
    TALK_TRIGGER_ADDRESS_BYTES_LEN, TALK_TRIGGER_FUNCTION_START, mode_word_is_a_talk,
    talk_hook_missing_line,
};
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::story_step_hooks::hook;

static ORIGINAL_TRIGGER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static TRIGGER_CALLS: OnceLock<GameCalls> = OnceLock::new();
static PRESS_IS_INJECTED: AtomicBool = AtomicBool::new(false);
static ADVANCE_SEEN: AtomicBool = AtomicBool::new(false);

type ConfirmTrigger = unsafe extern "system" fn(usize) -> u8;

/// Hooks the game's UI confirm trigger after checking its start; installs nothing when it
/// differs. The talk lines read this trigger on the UI input object, not the hero's buttons.
pub fn install_talk_press_hook(calls: &GameCalls) -> bool {
    let found = calls.read_bytes(
        UI_CONFIRM_TRIGGER_FUNCTION,
        TALK_TRIGGER_ADDRESS_BYTES_LEN + TALK_TRIGGER_FUNCTION_START.len(),
    );
    // The first instruction's address operand differs per exe; its flag operand and the rest do not.
    let starts_as_noted = found.is_ok_and(|found| {
        code_starts_with(
            &found[TALK_TRIGGER_ADDRESS_BYTES_LEN..],
            &TALK_TRIGGER_FUNCTION_START,
        )
    });
    if !starts_as_noted {
        log_line(&talk_hook_missing_line(
            calls.address_value(UI_CONFIRM_TRIGGER_FUNCTION),
        ));
        return false;
    }
    if TRIGGER_CALLS.set(*calls).is_err() {
        return false;
    }
    hook(
        "UI confirm trigger (talk advances)",
        calls,
        UI_CONFIRM_TRIGGER_FUNCTION,
        trigger_detour as *const (),
        &ORIGINAL_TRIGGER,
    )
}

/// While true the trigger answers yes for the UI input object, as a press would.
pub fn set_talk_press_injected(injected: bool) {
    PRESS_IS_INJECTED.store(injected, Ordering::Release);
}

/// True once per frame in which a talk was open and the trigger answered yes, injected or not.
pub fn take_talk_advance_seen() -> bool {
    ADVANCE_SEEN.swap(false, Ordering::AcqRel)
}

pub fn talk_mode_word(calls: &GameCalls) -> i32 {
    calls.read_i32(CONTROLLER_STOPPING_MODE_VALUE).unwrap_or(0)
}

#[expect(
    unsafe_code,
    reason = "calls the original trigger through the trampoline MinHook built"
)]
extern "system" fn trigger_detour(object: usize) -> u8 {
    let original = ORIGINAL_TRIGGER.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    // SAFETY: the trampoline continues into the original trigger with the game's arguments.
    let answer = unsafe { core::mem::transmute::<*mut c_void, ConfirmTrigger>(original)(object) };
    let Some(calls) = TRIGGER_CALLS.get() else {
        return answer;
    };
    if object as u64 != calls.address_value(UI_INPUT_OBJECT)
        || !mode_word_is_a_talk(talk_mode_word(calls))
    {
        return answer;
    }
    if PRESS_IS_INJECTED.load(Ordering::Acquire) {
        ADVANCE_SEEN.store(true, Ordering::Release);
        return 1;
    }
    if answer != 0 {
        ADVANCE_SEEN.store(true, Ordering::Release);
    }
    answer
}
