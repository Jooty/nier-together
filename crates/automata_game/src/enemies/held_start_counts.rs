use std::collections::BTreeMap;

use crate::enemies::EnemyId;

/// The guest's own state starts held back since the last take, counted by enemy body.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HeldStartCounts {
    by_body: BTreeMap<usize, u32>,
}

/// The enemy whose own starts were held back most often in a window; no id when the body is
/// no longer one of the led enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MostHeldStarts {
    pub enemy: Option<EnemyId>,
    pub starts: u32,
}

impl HeldStartCounts {
    pub const fn new() -> Self {
        Self {
            by_body: BTreeMap::new(),
        }
    }

    pub fn note(&mut self, body: usize) {
        let starts = self.by_body.entry(body).or_insert(0);
        *starts = starts.saturating_add(1);
    }

    /// The body held back most often and its count, the lowest body on a tie; the counts start over.
    pub fn take_most(&mut self) -> Option<(usize, u32)> {
        let most = self
            .by_body
            .iter()
            .max_by(|left, right| left.1.cmp(right.1).then(right.0.cmp(left.0)))
            .map(|(body, starts)| (*body, *starts));
        self.by_body.clear();
        most
    }
}

pub fn held_back_starts_line(
    own_starts_held: u32,
    targets_replaced: u32,
    most: Option<MostHeldStarts>,
) -> String {
    let most_part = most.map_or(String::new(), |most| {
        format!(
            "; most of them by {} ({} times)",
            most.enemy
                .map_or("an enemy no longer led".to_owned(), EnemyId::label),
            most.starts
        )
    });
    format!(
        "enemies: in the last two seconds {own_starts_held} own state starts were held back{most_part} and {targets_replaced} player targets replaced"
    )
}
