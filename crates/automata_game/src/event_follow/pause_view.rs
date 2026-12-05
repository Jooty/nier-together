use crate::event_follow::{EventClockNote, EventId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseView<'a> {
    pub now_ms: u64,
    pub rule_active: bool,
    pub event: Option<EventId>,
    pub local_open: bool,
    pub skipping: bool,
    pub own_frame: Option<i32>,
    pub own_clock_stopped: bool,
    pub heard: &'a [(EventId, bool)],
    pub clocks_heard: &'a [EventClockNote],
}
