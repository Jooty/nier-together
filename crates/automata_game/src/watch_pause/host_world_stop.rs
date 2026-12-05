use crate::event_follow::event_pause_is_open;
use crate::watch_pause::{
    PAUSE_STATE_PLAIN_PAUSE, PAUSE_STATE_SYSTEM_MENU, PAUSE_STATE_TAKING_A_SKIP, WORLD_STOP_BIT,
};

pub fn host_world_is_stopped(word: Option<u32>, state: Option<i32>, step: Option<i32>) -> bool {
    let bit_is_set = word.is_some_and(|word| word & WORLD_STOP_BIT != 0);
    bit_is_set
        && (matches!(
            state,
            Some(PAUSE_STATE_SYSTEM_MENU | PAUSE_STATE_PLAIN_PAUSE | PAUSE_STATE_TAKING_A_SKIP)
        ) || event_pause_is_open(state, step))
}
