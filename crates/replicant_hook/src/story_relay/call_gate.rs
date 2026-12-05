use std::sync::{Mutex, PoisonError};

use replicant_game::fight_sync::{SlotState, script_slot_state};
use replicant_game::scene_follow::{
    LocalCut, StaleCutLoad, StaleSceneEnd, StaleSceneStart, stale_cut_load, stale_scene_end,
    stale_scene_start,
};
use replicant_game::script_functions::shows_modal_ui;
use replicant_game::shared_events::phase_name;
use replicant_game::story_relay::{
    CallKey, LongRelayWait, MAX_WAITING_RELAY_CALLS, QueueRetry, RelayCallFlight, RelayCallGate,
    RelayCallNotice, RelayCallSubmitted, WaitingRelayCall,
};
use replicant_proto::StoryCall;

use crate::build_gate::VerifiedBuild;
use crate::cutscene_skip::{
    close_menus_for_modal_entry, describe_scene_state, event_scene_running, expect_handler_run,
    forget_handler_run, local_cut,
};
use crate::diagnostics::log_line;
use crate::game_hooks::{last_native, last_pop};
use crate::net::net_clock_ms;
use crate::stay_together::{main_menu_open, pause_menu_open};
use crate::story_relay::inject::{queue_call_now, queue_call_unmarked};
use crate::story_relay::state::LEDGER;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelayPath {
    CallbackFollow,
    MessageHandler,
    SharedFunction,
    SceneFollow,
    StoryEvent(CallKey),
    HeldOwnCall,
}

static RELAY_CALLS: Mutex<RelayCallGate<RelayPath>> = Mutex::new(RelayCallGate::new());
static PATH_OF_THE_QUEUED_CALL: Mutex<Option<(u64, RelayPath)>> = Mutex::new(None);

impl RelayPath {
    /// True for every path that carries the partner's call; a held own call is this side's.
    pub(crate) const fn is_partners_copy(self) -> bool {
        !matches!(self, Self::HeldOwnCall)
    }
}

pub(crate) fn submit_relay_call(call: &StoryCall, path: RelayPath) -> bool {
    let submitted = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .submit(call.clone(), path, net_clock_ms());
    match submitted {
        RelayCallSubmitted::Waiting { position } => {
            if position > 1 {
                log_line(&format!(
                    "relay calls: {} waits at position {position}, one partner call goes into your game's queue at a time",
                    call.function
                ));
            }
            true
        }
        RelayCallSubmitted::Full => {
            log_line(&format!(
                "relay calls: {} not queued, {MAX_WAITING_RELAY_CALLS} partner calls wait already",
                call.function
            ));
            false
        }
    }
}

pub(crate) fn relay_queue_has_room() -> bool {
    RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .waiting_len()
        < MAX_WAITING_RELAY_CALLS
}

pub fn tick_relay_calls(build: &VerifiedBuild) {
    let manager_state = crate::fight_sync::script_manager_state(build);
    let slot = script_slot_state(manager_state);
    let now = net_clock_ms();
    let fight_call_queued = crate::fight_sync::own_call_queued();
    let menu_open = main_menu_open(build) || pause_menu_open(build);
    let local = local_cut(build);
    let local_in_scene = event_scene_running(build).unwrap_or(false);
    let (due, long_wait, in_flight, stale) = {
        let mut gate = RELAY_CALLS.lock().unwrap_or_else(PoisonError::into_inner);
        let stale = gate.withdraw_waiting_if(|waiting| {
            waiting.then == RelayPath::SceneFollow
                && stale_cut_load(&waiting.call, &local, local_in_scene).is_some()
        });
        gate.check_queued(slot, now, |name, arguments| {
            crate::fight_sync::queued_call_is_ours(build, name, arguments)
        });
        let due = gate.tick(slot, fight_call_queued, |call| {
            shows_modal_ui(phase_name(call.phase).unwrap_or_default(), &call.function)
        });
        let long_wait = gate.long_wait(menu_open, now);
        // Only a long wait's log reads the call in flight, so it is copied only then.
        let in_flight = long_wait.as_ref().map(|_| gate.in_flight().clone());
        (due, long_wait, in_flight, stale)
    };
    for dropped in stale {
        log_stale_cut_load(&dropped, &local, local_in_scene, now);
    }
    if let (Some(wait), Some(in_flight)) = (long_wait, in_flight) {
        log_long_wait(&wait, &in_flight, fight_call_queued, slot, manager_state);
    }
    if let Some(due) = due {
        let stale = (due.then == RelayPath::SceneFollow)
            .then(|| {
                log_line(&format!(
                    "relay calls: the partner's {} ({:?}) is up at the pop, {}",
                    due.call.function,
                    due.then,
                    describe_scene_state(&local, local_in_scene)
                ));
                let ran_since_queued =
                    crate::cutscene_skip::fired_since(&due.call.function, due.submitted_ms);
                stale_scene_start(&due.call, &local, local_in_scene)
                    .map(StaleSceneCall::Start)
                    .or_else(|| {
                        stale_scene_end(&due.call, &local, local_in_scene, ran_since_queued)
                            .map(StaleSceneCall::End)
                    })
            })
            .flatten();
        match stale {
            Some(stale) => log_stale_scene_call(&due, stale, now),
            None => queue_now(build, due, now),
        }
    }
    let notices = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_notices();
    for notice in notices {
        log_line(&match notice {
            RelayCallNotice::QueuedCallNeverPopped { name, waited_ms } => format!(
                "relay calls: the partner's {name} was queued here but did not pop within {waited_ms} ms and left the queue, the next call may go"
            ),
            RelayCallNotice::QueuedCallStillWaiting { name, waited_ms } => format!(
                "relay calls: the partner's {name} is still in your game's queue after {waited_ms} ms, the next call waits for it"
            ),
            RelayCallNotice::QueueingGaveUp { name, tries } => format!(
                "relay calls: your game's queue refused the partner's {name} {tries} times, dropped"
            ),
        });
    }
}

fn log_stale_cut_load(
    dropped: &WaitingRelayCall<RelayPath>,
    local: &LocalCut,
    local_in_scene: bool,
    now: u64,
) {
    let why = match stale_cut_load(&dropped.call, local, local_in_scene) {
        Some(StaleCutLoad::OwnSceneRuns) => {
            "your game plays its own scene now, and the load would free the cut it plays"
        }
        Some(StaleCutLoad::CutLoadedHere) | None => "your game has that cut loaded now",
    };
    log_line(&format!(
        "relay calls: the partner's {} ({:?}) dropped after {} ms, {why}",
        dropped.call.function,
        dropped.then,
        now.saturating_sub(dropped.submitted_ms)
    ));
}

enum StaleSceneCall {
    Start(StaleSceneStart),
    End(StaleSceneEnd),
}

fn log_stale_scene_call(due: &WaitingRelayCall<RelayPath>, stale: StaleSceneCall, now: u64) {
    let why = match stale {
        StaleSceneCall::Start(StaleSceneStart::OwnSceneRuns) => "your game plays a scene already",
        StaleSceneCall::Start(StaleSceneStart::CutNotLoaded) => {
            "your game has no cut loaded, the engine would end it unplayed"
        }
        StaleSceneCall::End(StaleSceneEnd::AlreadyRan) => {
            "your game ran that end already since it was queued"
        }
        StaleSceneCall::End(StaleSceneEnd::LaterSceneRuns) => {
            "your game plays a later scene, the end would cut it short"
        }
    };
    log_line(&format!(
        "relay calls: the partner's {} ({:?}) dropped at the pop after {} ms, {why}",
        due.call.function,
        due.then,
        now.saturating_sub(due.submitted_ms)
    ));
}

fn log_long_wait(
    wait: &LongRelayWait,
    in_flight: &RelayCallFlight,
    other_call_queued: bool,
    slot: SlotState,
    manager_state: Option<i32>,
) {
    let in_flight = match in_flight {
        RelayCallFlight::Idle => "nothing".to_owned(),
        RelayCallFlight::Queued {
            name, waited_ms, ..
        } => format!("{name} queued {waited_ms} ms"),
        RelayCallFlight::Running { name } => format!("{name} running"),
    };
    let state = manager_state.map_or_else(|| "unread".to_owned(), |state| format!("{state:#x}"));
    let last_pop = last_pop().map_or_else(
        || "no pop yet".to_owned(),
        |(name, at)| format!("{name} {} ms ago", net_clock_ms().saturating_sub(at)),
    );
    let last_native = last_native().map_or_else(
        || "none hooked since that pop".to_owned(),
        |(native, ago)| format!("{native} {ago} ms ago"),
    );
    log_line(&format!(
        "relay calls: the partner's {} waited {} ms first in line ({} waiting), in flight {in_flight}, fight call queued {other_call_queued}, slot {slot:?} (state {state}), last pop {last_pop}, its last native {last_native}",
        wait.front, wait.waited_ms, wait.waiting
    ));
}

fn queue_now(build: &VerifiedBuild, due: WaitingRelayCall<RelayPath>, now: u64) {
    let call = &due.call;
    let name = call.function.as_str();
    let first_try = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .queue_tries()
        == 0;
    if first_try {
        close_menus_for_modal_entry(build, call.phase, name);
    }
    if due.then == RelayPath::MessageHandler {
        expect_handler_run(name, now);
    }
    let queued = if due.then == RelayPath::HeldOwnCall {
        queue_call_unmarked(build, call)
    } else {
        queue_call_now(build, call, Some(due.submitted_ms))
    };
    let Some(slot) = queued else {
        if due.then == RelayPath::MessageHandler {
            forget_handler_run(name, now);
        }
        let path = due.then;
        let name = name.to_owned();
        let retry = RELAY_CALLS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .queue_failed(due);
        if retry == (QueueRetry::Again { tries: 1 }) {
            log_line(&format!(
                "relay calls: could not queue the partner's {name} ({path:?}), your game's queue is full, tried again each tick"
            ));
        }
        return;
    };
    RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .queued(name, slot);
    *PATH_OF_THE_QUEUED_CALL
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some((slot, due.then));
    if let RelayPath::StoryEvent(key) = due.then {
        LEDGER
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .note_injected(slot, key, now);
    }
    log_line(&format!(
        "relay calls: the partner's {name} queued here ({:?}, waited {} ms)",
        due.then,
        now.saturating_sub(due.submitted_ms)
    ));
}

/// Notes a pop; the path when it is the call this gate queued (a partner's call or a released
/// own one), none when the game fired it by itself.
pub(crate) fn relay_call_popped(arguments: u64) -> Option<RelayPath> {
    let ours = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .popped(arguments);
    let path = PATH_OF_THE_QUEUED_CALL
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_if(|(slot, _)| *slot == arguments)
        .map(|(_, path)| path);
    // A gate that lost track of its call still names the path the call was queued on.
    ours.then_some(path.unwrap_or(RelayPath::SharedFunction))
}

pub(crate) fn withdraw_waiting_shared_function(name: &str) -> usize {
    RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .withdraw_waiting(name, |path| *path == RelayPath::SharedFunction)
}

pub(super) fn relay_call_cancelled(arguments: u64) {
    RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .cancelled(arguments);
}

pub(crate) fn relay_calls_are_clear() -> bool {
    RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_clear()
}

pub(crate) fn relay_calls_enter_phase(phase: Option<u16>) {
    let dropped = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .enter_phase(phase);
    if dropped > 0 {
        log_line(&format!(
            "relay calls: {dropped} waiting partner call(s) dropped, you are in another phase now"
        ));
    }
}

pub(crate) fn forget_relay_call_in_flight(why: &str) {
    let forgotten = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget_in_flight();
    if let Some(name) = forgotten {
        log_line(&format!(
            "relay calls: the partner's {name} is no longer tracked in your game's queue ({why})"
        ));
    }
}

pub(crate) fn drop_relay_calls(why: &str) {
    let dropped = RELAY_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    if dropped > 0 {
        log_line(&format!(
            "relay calls: {dropped} waiting partner call(s) dropped ({why})"
        ));
    }
}
