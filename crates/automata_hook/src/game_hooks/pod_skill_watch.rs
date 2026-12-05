use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use automata_game::address::POD_PROGRAM_STEP_FUNCTION;
use automata_game::partner::{
    BODY_CONTROLLER_OFFSET, BODY_PLAYER_CONTROLLED_OFFSET, BODY_POD_PROGRAM_REQUEST_ACTIVE_OFFSET,
    BODY_POD_PROGRAM_REQUEST_ID_OFFSET, BODY_STATE_OFFSET, CONTROLLER_HELD_BUTTONS_OFFSET,
    POD_PROGRAM_STEP_FUNCTION_START, POD_SKILL_WATCH_LOGS_LIMIT, PodSkillWatch, PodSkillWatchEvent,
    code_starts_with, pod_program_button_is_held,
};
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::partner_walk_guards::guarded_slot_body;

static ORIGINAL_POD_PROGRAM_STEP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static WATCH: Mutex<PodSkillWatch> = Mutex::new(PodSkillWatch::new());
static WATCH_STARTED_AT: OnceLock<Instant> = OnceLock::new();
static WATCH_LOGS_WRITTEN: AtomicU32 = AtomicU32::new(0);

type PodProgramStep = unsafe extern "system" fn(usize);

/// Hooks the body's pod program step to log whether the partner's fed pod-program press reaches
/// it and whether its pod enters a skill state; changes nothing in the game.
pub fn install_pod_skill_watch(calls: GameCalls) -> bool {
    let start_matches = calls
        .read_bytes(
            POD_PROGRAM_STEP_FUNCTION,
            POD_PROGRAM_STEP_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &POD_PROGRAM_STEP_FUNCTION_START));
    let hooked = start_matches
        && {
            #[expect(
                unsafe_code,
                reason = "hooks a body's pod program step; the replacement has the signature of the original"
            )]
            // SAFETY: the address is the pod program step of the verified build and its start was
            // just checked; the replacement forwards the one argument.
            unsafe {
                kindred_hook::detour::hook_address(
                    "body pod program step (the partner's pod skill watch)",
                    calls.address_value(POD_PROGRAM_STEP_FUNCTION) as usize,
                    pod_program_step_detour as *const () as *mut c_void,
                    &ORIGINAL_POD_PROGRAM_STEP,
                )
            }
        };
    if !hooked {
        log_line("pod skill watch: the pod program step is not hooked, nothing is logged for it");
    }
    hooked
}

#[expect(
    unsafe_code,
    reason = "calls the original pod program step through the trampoline MinHook built"
)]
extern "system" fn pod_program_step_detour(body: usize) {
    let original = ORIGINAL_POD_PROGRAM_STEP.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    // SAFETY: the trampoline continues into the original function with the argument received.
    unsafe { core::mem::transmute::<*mut c_void, PodProgramStep>(original)(body) };
    if let Some((calls, held_body)) = guarded_slot_body()
        && held_body == body
    {
        watch_the_partner_body(&calls, body);
    }
}

fn watch_the_partner_body(calls: &GameCalls, body: usize) {
    let controller = body + BODY_CONTROLLER_OFFSET as usize;
    let Ok(held_buttons) =
        calls.read_u32_at(calls.body_field(controller, CONTROLLER_HELD_BUTTONS_OFFSET))
    else {
        return;
    };
    let Ok(state) = calls.read_i32_at(calls.body_field(body, BODY_STATE_OFFSET)) else {
        return;
    };
    let started_at = *WATCH_STARTED_AT.get_or_init(Instant::now);
    let now_ms = u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX);
    let event = WATCH.lock().ok().and_then(|mut watch| {
        watch.observe(now_ms, pod_program_button_is_held(held_buttons), state)
    });
    let Some(event) = event else {
        return;
    };
    if WATCH_LOGS_WRITTEN.fetch_add(1, Ordering::Relaxed) >= POD_SKILL_WATCH_LOGS_LIMIT {
        return;
    }
    log_line(&describe(calls, body, event));
}

fn describe(calls: &GameCalls, body: usize, event: PodSkillWatchEvent) -> String {
    match event {
        PodSkillWatchEvent::PressReached => {
            let read = |offset| calls.read_i32_at(calls.body_field(body, offset)).ok();
            format!(
                "pod skill watch: a fed pod-program press reached the partner body's step (player flag {:?}, program request active {:?}, program request id {:?}); watching its state for one second",
                read(BODY_PLAYER_CONTROLLED_OFFSET),
                read(BODY_POD_PROGRAM_REQUEST_ACTIVE_OFFSET),
                read(BODY_POD_PROGRAM_REQUEST_ID_OFFSET),
            )
        }
        PodSkillWatchEvent::EnteredSkillState { state, after_ms } => format!(
            "pod skill watch: the partner's pod entered skill state {state:#X} {after_ms} ms after the press"
        ),
        PodSkillWatchEvent::StayedOutOfSkillStates { state } => format!(
            "pod skill watch: the partner's pod did not enter a skill state within one second of the press (state {state:#X})"
        ),
    }
}
