use crate::event_follow::{PAUSE_STATE_EVENT_PAUSE, PAUSE_STATE_TAKING_AN_EVENT_SKIP};

pub const PAUSE_STEP_FROM_WHICH_THE_EVENT_PAUSE_IS_OPEN: i32 = 1;

pub fn event_pause_is_open(state: Option<i32>, step: Option<i32>) -> bool {
    state == Some(PAUSE_STATE_EVENT_PAUSE)
        && step.is_some_and(|step| step >= PAUSE_STEP_FROM_WHICH_THE_EVENT_PAUSE_IS_OPEN)
}

pub fn event_skip_is_being_taken(state: Option<i32>) -> bool {
    state == Some(PAUSE_STATE_TAKING_AN_EVENT_SKIP)
}
