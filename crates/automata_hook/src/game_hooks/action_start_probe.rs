use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::{ACTION_STEP_FUNCTION, GameAddress, PHASE_EVENT_ACTION_VTABLE};
use automata_game::event_follow::PHASE_EVENT_ACTION_DATA_ID_OFFSET;
use automata_game::minute_line_budget::MinuteLineBudget;
use automata_game::partner::code_starts_with;
use automata_game::prologue_probes::{
    ACTION_START_LINES_LOGGED_PER_MINUTE_OUTSIDE_EVENTS, ACTION_STEP_FUNCTION_START, ActionStart,
    action_start_is_always_logged,
};
use automata_game::story_steps::{
    ACTION_FLAGS_OFFSET, ACTION_ID_OFFSET, ACTION_STARTED_FLAG, StepClassLookup,
};
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::budgeted_log::log_within;
use crate::game_calls::GameCalls;
use crate::game_hooks::prologue_trace::{event_trace, note_own_event_action_first_step};
use crate::net::local_story_place;

static ORIGINAL_ACTION_STEP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PROBE: OnceLock<ActionStartProbe> = OnceLock::new();
static OUTSIDE_LINES: Mutex<MinuteLineBudget> = Mutex::new(MinuteLineBudget::new(
    ACTION_START_LINES_LOGGED_PER_MINUTE_OUTSIDE_EVENTS,
));

type ActionStep = unsafe extern "system" fn(usize, usize);

struct ActionStartProbe {
    calls: GameCalls,
    lookup: StepClassLookup,
    module_base: usize,
}

/// Hooks the story action step to log the first step of every action; changes nothing the game
/// does. False, with nothing hooked, when the function does not start as noted.
pub fn install_action_start_probe(calls: GameCalls, lookup: StepClassLookup) -> bool {
    let starts_as_noted = calls
        .read_bytes(ACTION_STEP_FUNCTION, ACTION_STEP_FUNCTION_START.len())
        .is_ok_and(|found| code_starts_with(&found, &ACTION_STEP_FUNCTION_START));
    let module_base = calls
        .address_value(GameAddress::new(0, 0))
        .try_into()
        .unwrap_or_default();
    if !starts_as_noted
        || PROBE
            .set(ActionStartProbe {
                calls,
                lookup,
                module_base,
            })
            .is_err()
    {
        log_line(
            "probe: the story action step does not start as noted, action starts are not logged",
        );
        return false;
    }
    super::story_step_hooks::hook(
        "story action step (a probe: one line per action start)",
        &calls,
        ACTION_STEP_FUNCTION,
        action_step_detour as *const (),
        &ORIGINAL_ACTION_STEP,
    )
}

#[expect(
    unsafe_code,
    reason = "calls the original action step through the trampoline MinHook built"
)]
extern "system" fn action_step_detour(action: usize, context: usize) {
    let original = ORIGINAL_ACTION_STEP.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    let not_started_before = action != 0 && !is_started(action);
    // SAFETY: the trampoline continues into the original function with the game's arguments.
    unsafe { core::mem::transmute::<*mut c_void, ActionStep>(original)(action, context) };
    if not_started_before
        && is_started(action)
        && let Some(probe) = PROBE.get()
    {
        probe.log_first_step(action);
    }
}

fn is_started(action: usize) -> bool {
    super::story_step_hooks::read_u32(action + ACTION_FLAGS_OFFSET) & ACTION_STARTED_FLAG != 0
}

impl ActionStartProbe {
    fn log_first_step(&self, action: usize) {
        let now_ms = net_clock_ms();
        let place = local_story_place();
        let trace = event_trace();
        let vftable = super::story_step_hooks::read_usize(action);
        let class = vftable
            .checked_sub(self.module_base)
            .and_then(|rva| u32::try_from(rva).ok())
            .and_then(|rva| self.lookup.row_of_vftable_rva(rva));
        let event = (vftable as u64 == self.calls.address_value(PHASE_EVENT_ACTION_VTABLE))
            .then(|| {
                self.calls
                    .read_event_id_at(action as u64 + PHASE_EVENT_ACTION_DATA_ID_OFFSET)
            })
            .flatten();
        let by_data_id_ms_ago = event.and_then(|id| note_own_event_action_first_step(id, now_ms));
        let start = ActionStart {
            id: super::story_step_hooks::read_u32(action + ACTION_ID_OFFSET),
            class_name: class.map_or("(not in the table)", |row| row.name),
            event,
            event_started_by_data_id_ms_ago: by_data_id_ms_ago,
        };
        if action_start_is_always_logged(trace.plays(), &place) {
            log_line(&start.line(&place, now_ms, &trace));
            return;
        }
        log_within(&OUTSIDE_LINES, "probe: action start lines", || {
            start.line(&place, now_ms, &trace)
        });
    }
}
