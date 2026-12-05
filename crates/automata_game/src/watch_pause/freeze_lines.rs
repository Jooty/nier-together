use crate::watch_pause::{FreezeRelease, RequestGlance};

pub fn freeze_started_line() -> String {
    "pause: the partner's world stopped, this copy's world stops with it (bit 31 of the pause word set, event clock stopped if it ran)".to_owned()
}

pub fn freeze_waits_for_the_own_pause_line() -> String {
    "pause: this copy's own pause is open while the partner's world is stopped; the freeze waits for its close".to_owned()
}

pub fn freeze_ended_line(release: FreezeRelease, held_ms: u64, undone_now: bool) -> String {
    format!(
        "pause: the freeze ends after {held_ms} ms: {}; {}",
        release.label(),
        if undone_now {
            "this copy's world runs again"
        } else {
            "what it set is undone when this copy's own pause closes"
        }
    )
}

pub fn freeze_finished_after_the_own_pause_line() -> String {
    "pause: this copy's own pause closed, the freeze's bit and clock stop are undone".to_owned()
}

pub fn pause_timer_probe_line(edge: &str, scales: Option<[f32; 2]>) -> String {
    match scales {
        Some([group_3, other]) => format!(
            "pause probe: {edge}: time system scale +0xA4 (group 3, the story delay timers) {group_3}, +0xB0 {other}"
        ),
        None => format!("pause probe: {edge}: time system scales are not mapped on this exe"),
    }
}

pub fn world_stop_told_line(stopped: bool, total_ms: u64) -> String {
    format!(
        "pause: this copy's world stop ({stopped}, {total_ms} ms stopped in all) is told to the partner"
    )
}

pub fn world_stop_first_heard_line(stopped: bool, total_ms: u64) -> String {
    format!(
        "pause: the partner's first world stop since the link began is heard ({stopped}, {total_ms} ms stopped in all)"
    )
}

pub fn world_stop_silent_line(silent_for_ms: u64) -> String {
    format!(
        "pause: no world stop from the partner was heard in {silent_for_ms} ms of the link, though each copy tells its current value when a partner appears"
    )
}

pub fn freeze_detached_line() -> String {
    "pause: the mod detaches, what the freeze set is released".to_owned()
}

pub fn freeze_starts_late_line(too_much_ms: u64, late_ms: u64) -> String {
    format!(
        "pause: this copy has stopped {too_much_ms} ms more than the partner, the freeze starts {late_ms} ms late"
    )
}

pub fn freeze_lacks_line(lacks_ms: u64, extra_ms: u64) -> String {
    format!(
        "pause: this copy has stopped {lacks_ms} ms less than the partner, the freeze stays {extra_ms} ms after the partner's resume"
    )
}

pub fn freeze_not_started_line(
    reason: &str,
    pause_state: Option<i32>,
    glance: &RequestGlance,
) -> String {
    format!(
        "pause: the partner's world is stopped and this copy does not freeze: {reason} (pause state {pause_state:?}, scene {}, phase system {}, requested phase {}, pending equals current {})",
        glance.scene_state,
        glance.phase_system_state,
        glance.requested_phase_id,
        glance.pending_equals_current
    )
}

pub fn freeze_rebased_line(host_total_ms: u64, own_total_ms: u64) -> String {
    format!(
        "pause: the partner's stopped total fell to {host_total_ms} ms (this copy had {own_total_ms} ms), the partner's game restarted; this copy's total starts from the partner's"
    )
}

pub fn freeze_pending_unequal_tolerated_line(differed_ms: u64) -> String {
    format!(
        "pause: pending has differed from current for {differed_ms} ms with the phase system idle, no load is taken to be pending any more"
    )
}
