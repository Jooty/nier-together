use serde::{Deserialize, Serialize};

use crate::event_follow::EventId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventClockNote {
    pub id: EventId,
    pub seq: u32,
    pub sent_ms: u64,
    pub frame: i32,
    pub paused: bool,
    pub echo_sent_ms: u64,
    pub echo_held_ms: u64,
}

impl EventClockNote {
    pub fn is_valid(&self) -> bool {
        self.id.is_valid()
    }

    pub fn carries_an_echo(&self) -> bool {
        self.echo_sent_ms != 0
    }
}
