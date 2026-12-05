use std::collections::HashMap;

use crate::enemies::EnemyId;
use crate::enemy_lead::{
    BOSS_PLACE_IS_LOGGED_EVERY_MS, BOSS_PLACE_LINES_LOGGED_PER_FIGHT, BOSS_POSE_IS_SENT_EVERY_MS,
};

/// Per boss, the wall-clock second of its last place line and how many it has had this fight.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BossPlaceLog {
    bosses: HashMap<EnemyId, BossPlaceLines>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BossPlaceLines {
    logged_round: u64,
    lines: u32,
}

impl BossPlaceLog {
    /// True once per wall-clock second for each boss, so both copies log the same second,
    /// until the boss has had its lines for this fight.
    pub fn line_is_due(&mut self, id: EnemyId, wall_clock_ms: u64) -> bool {
        let round = wall_clock_ms / BOSS_PLACE_IS_LOGGED_EVERY_MS;
        let lines = self.bosses.entry(id).or_insert(BossPlaceLines {
            logged_round: round.wrapping_sub(1),
            lines: 0,
        });
        if lines.logged_round == round || lines.lines >= BOSS_PLACE_LINES_LOGGED_PER_FIGHT {
            return false;
        }
        lines.logged_round = round;
        lines.lines += 1;
        true
    }

    /// A boss that left the shared enemies ends its fight; its next one counts again.
    pub fn keep_only(&mut self, ids: &[EnemyId]) {
        self.bosses.retain(|id, _| ids.contains(id));
    }

    pub fn forget(&mut self) {
        self.bosses.clear();
    }
}

/// The host's boss place line: its own place and state, which the guest's line is paired with.
pub fn host_boss_place_line(id: EnemyId, position: [f32; 3], state: [i32; 4]) -> String {
    format!(
        "boss place: {}: host at {:.2} {:.2} {:.2}, state {:#X} {}, led by this copy (host)",
        id.label(),
        position[0],
        position[1],
        position[2],
        state[0],
        state[1]
    )
}

/// The guest's boss place line: its own place and state, the host's newest pose and the gap.
pub fn guest_boss_place_line(
    id: EnemyId,
    position: [f32; 3],
    state: [i32; 4],
    host: Option<([f32; 3], [i32; 4])>,
    note: &str,
) -> String {
    let guest = format!(
        "guest at {:.2} {:.2} {:.2}, state {:#X} {}",
        position[0], position[1], position[2], state[0], state[1]
    );
    let Some((host_position, host_state)) = host else {
        return format!(
            "boss place: {}: {guest}, no pose of the host, {note}",
            id.label()
        );
    };
    let gap = host_position
        .iter()
        .zip(position)
        .map(|(host_axis, axis)| (host_axis - axis) * (host_axis - axis))
        .sum::<f32>()
        .sqrt();
    format!(
        "boss place: {}: {guest}, host at {:.2} {:.2} {:.2}, state {:#X} {}, gap {gap:.2}, {note}",
        id.label(),
        host_position[0],
        host_position[1],
        host_position[2],
        host_state[0],
        host_state[1]
    )
}

/// Whether the host sends its bosses' poses between the rounds of all poses this frame.
pub fn boss_poses_are_due(last_sent_ms: Option<u64>, now_ms: u64) -> bool {
    last_sent_ms.is_none_or(|sent_ms| now_ms.saturating_sub(sent_ms) >= BOSS_POSE_IS_SENT_EVERY_MS)
}
