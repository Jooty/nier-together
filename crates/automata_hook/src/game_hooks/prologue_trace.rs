use std::sync::Mutex;

use automata_game::event_follow::{EventId, EventProgress};
use automata_game::prologue_probes::{EventTrace, MOST_EVENT_STARTS_KEPT, OwnEventAction};

static EVENT_TRACE: Mutex<EventTrace> = Mutex::new(EventTrace::new());
static DATA_ID_STARTS: Mutex<Vec<(EventId, u64)>> = Mutex::new(Vec::new());
static OWN_ACTION_FIRST_STEPS: Mutex<Vec<(EventId, u64)>> = Mutex::new(Vec::new());

pub fn note_event_progress(progress: Option<EventProgress>, now_ms: u64) {
    let Ok(mut trace) = EVENT_TRACE.lock() else {
        return;
    };
    let playing_before = trace.playing_id();
    trace.note(progress, now_ms);
    // A stale start or first step of an earlier run would answer the next play's probe wrongly.
    if let Some(ended) = playing_before.filter(|id| Some(*id) != trace.playing_id()) {
        forget(&DATA_ID_STARTS, ended);
        forget(&OWN_ACTION_FIRST_STEPS, ended);
    }
}

pub fn event_trace() -> EventTrace {
    EVENT_TRACE.lock().map(|trace| *trace).unwrap_or_default()
}

pub fn note_event_started_by_data_id(id: EventId, now_ms: u64) -> OwnEventAction {
    keep(&DATA_ID_STARTS, id, now_ms);
    let stepped = OWN_ACTION_FIRST_STEPS
        .lock()
        .ok()
        .and_then(|steps| ms_of(&steps, id));
    stepped.map_or(OwnEventAction::NotSteppedYet, |at| {
        OwnEventAction::SteppedMsAgo(now_ms.saturating_sub(at))
    })
}

pub fn note_own_event_action_first_step(id: EventId, now_ms: u64) -> Option<u64> {
    keep(&OWN_ACTION_FIRST_STEPS, id, now_ms);
    let started = DATA_ID_STARTS
        .lock()
        .ok()
        .and_then(|starts| ms_of(&starts, id))?;
    Some(now_ms.saturating_sub(started))
}

fn keep(list: &Mutex<Vec<(EventId, u64)>>, id: EventId, now_ms: u64) {
    let Ok(mut list) = list.lock() else {
        return;
    };
    list.retain(|(kept, _)| *kept != id);
    if list.len() >= MOST_EVENT_STARTS_KEPT {
        list.remove(0);
    }
    list.push((id, now_ms));
}

fn forget(list: &Mutex<Vec<(EventId, u64)>>, id: EventId) {
    if let Ok(mut list) = list.lock() {
        list.retain(|(kept, _)| *kept != id);
    }
}

fn ms_of(list: &[(EventId, u64)], id: EventId) -> Option<u64> {
    list.iter()
        .find_map(|(kept, at)| (*kept == id).then_some(*at))
}
