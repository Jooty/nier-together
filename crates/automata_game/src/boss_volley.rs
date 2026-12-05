use std::collections::HashMap;

use crate::enemies::EnemyId;

pub const FIRE_VOLLEY_FUNCTION_START: [u8; 18] = [
    0x40, 0x55, 0x53, 0x48, 0x8D, 0xAC, 0x24, 0x58, 0xFE, 0xFF, 0xFF, 0x48, 0x81, 0xEC, 0xA8, 0x02,
    0x00, 0x00,
];
pub const VOLLEY_TIMER_OFFSET: u64 = 0x27E54;
pub const VOLLEY_TIMER_DUE_VALUE: f32 = 0.0;
pub const EVERY_VOLLEY_LOGGED_UP_TO: u32 = 40;
pub const ONE_VOLLEY_IN_THIS_MANY_LOGGED_AFTER_THAT: u32 = 10;

/// Who decides a boss's volleys on this copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolleyLead {
    NotLed,
    LedByThisCopy,
    FollowedFromTheHost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolleyStep {
    FireOwn,
    FireOwnAndTell,
    Skip,
}

pub fn volley_step(lead: VolleyLead, a_heard_volley_is_replayed: bool) -> VolleyStep {
    match lead {
        VolleyLead::NotLed => VolleyStep::FireOwn,
        VolleyLead::LedByThisCopy => VolleyStep::FireOwnAndTell,
        VolleyLead::FollowedFromTheHost if a_heard_volley_is_replayed => VolleyStep::FireOwn,
        VolleyLead::FollowedFromTheHost => VolleyStep::Skip,
    }
}

/// The fire function resets the timer to a positive count when it shoots; a timer still due
/// afterwards means it was held back (the boss's hold word) and nothing was shot.
pub fn volley_fired(timer_before: f32, timer_after: f32) -> bool {
    timer_before <= VOLLEY_TIMER_DUE_VALUE && timer_after > VOLLEY_TIMER_DUE_VALUE
}

/// The ids of the led bosses whose bodies fired a volley, in the order they fired; a body that
/// is no longer in the boss list is dropped.
pub fn told_volleys(fired: &[usize], bosses: &[(usize, EnemyId)]) -> Vec<EnemyId> {
    fired
        .iter()
        .filter_map(|body| {
            bosses
                .iter()
                .find(|(boss_body, _)| boss_body == body)
                .map(|(_, id)| *id)
        })
        .collect()
}

/// One replay per heard volley, in the order heard, for the led enemy it names; a volley that
/// names an enemy this copy does not lead, or one that is not ready, is dropped.
pub fn volleys_to_replay<T: Copy>(
    heard: &[EnemyId],
    led: &[(EnemyId, T)],
    mut ready: impl FnMut(&T) -> bool,
) -> Vec<(EnemyId, T)> {
    heard
        .iter()
        .filter_map(|id| led.iter().find(|(led_id, _)| led_id == id))
        .filter(|(_, enemy)| ready(enemy))
        .copied()
        .collect()
}

/// Volleys counted per boss on this copy. The count rides in every line and a boss that
/// leaves the list gets a closing line, so thinning the lines never hides how a fight ended.
#[derive(Debug, Default)]
pub struct VolleyLog {
    counts: HashMap<EnemyId, u32>,
}

impl VolleyLog {
    pub fn note(&mut self, id: EnemyId) -> (u32, bool) {
        let count = self.counts.entry(id).or_insert(0);
        *count += 1;
        let logged = *count <= EVERY_VOLLEY_LOGGED_UP_TO
            || count.is_multiple_of(ONE_VOLLEY_IN_THIS_MANY_LOGGED_AFTER_THAT);
        (*count, logged)
    }

    pub fn keep_only(&mut self, ids: &[EnemyId]) -> Vec<String> {
        let mut closing = Vec::new();
        self.counts.retain(|id, count| {
            let kept = ids.contains(id);
            if !kept {
                closing.push(volley_fight_over_line(*id, *count));
            }
            kept
        });
        closing
    }
}

pub fn volley_hook_on_line() -> String {
    "boss volleys: the fire function is hooked; the host tells each volley of a boss it leads, the guest skips its own and fires on each heard".to_owned()
}

pub fn volley_hook_missing_line(address: u64) -> String {
    format!(
        "boss volleys: the start of the fire function at {address:#x} is not the noted one, nothing hooked"
    )
}

pub fn volley_sent_line(id: EnemyId, number: u32) -> String {
    format!(
        "boss volleys: the host fired volley {number} of {} and told the partner",
        id.label()
    )
}

pub fn volley_replayed_line(id: EnemyId, number: u32, own_skipped: u32) -> String {
    format!(
        "boss volleys: replayed the host's volley {number} of {} here ({own_skipped} own volleys skipped since the last)",
        id.label()
    )
}

pub fn volley_fight_over_line(id: EnemyId, volleys: u32) -> String {
    format!(
        "boss volleys: {} is no longer led here after {volleys} volleys",
        id.label()
    )
}
