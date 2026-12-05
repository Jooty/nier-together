use crate::event_follow::EventId;

pub fn own_pause_told_line(id: EventId, paused: bool) -> String {
    let what = if paused { "opened" } else { "closed" };
    format!(
        "event: the event pause {what} here for {}, told the partner",
        id.describe()
    )
}

pub fn own_pause_outside_a_cutscene_line() -> String {
    "event: the pause opened here while no cutscene plays, so it is not an event pause: the world stop tells the partner".to_owned()
}

pub fn own_pause_outside_the_rule_line(id: EventId) -> String {
    format!(
        "event: the pause opened here during {}, but the partner is not told: the link is down or a copy is out of play",
        id.describe()
    )
}

pub fn partner_pause_heard_line(id: EventId, paused: bool) -> String {
    let what = if paused { "opened" } else { "closed" };
    format!(
        "event: the partner's event pause for {} {what}",
        id.describe()
    )
}

pub fn partner_pause_ended_line(held: EventId, now_playing: EventId) -> String {
    format!(
        "event: this copy moved on to {} so the partner's held pause for {} was released",
        now_playing.describe(),
        held.describe()
    )
}

pub fn partner_pause_event_ended_here_line(id: EventId) -> String {
    format!(
        "event: the partner's event pause for {} is dropped, the event ended here",
        id.describe()
    )
}

pub fn partner_pause_rule_ended_line(id: EventId) -> String {
    format!(
        "event: the partner's event pause for {} is dropped, the link is down or a copy is out of play",
        id.describe()
    )
}

pub fn pause_clock_line(id: EventId) -> String {
    format!(
        "event: the event clock is paused here for the partner's pause of {}",
        id.describe()
    )
}

pub fn resume_clock_line() -> String {
    "event: the event clock is resumed here, the partner's pause is over".to_owned()
}

pub fn clock_hold_line(id: EventId, ahead_frames: i32, held_frames: i32) -> String {
    format!(
        "event: the event clock is held for {held_frames} frames to match the partner, this copy is {ahead_frames} frames ahead in {}",
        id.describe()
    )
}

pub fn clock_hold_released_line() -> String {
    "event: the held event clock is released, the correction is done".to_owned()
}

pub fn clock_correction_given_up_line(id: EventId, why: &str) -> String {
    format!(
        "event: the clock correction is given up for {}, {why}; this copy runs on",
        id.describe()
    )
}
