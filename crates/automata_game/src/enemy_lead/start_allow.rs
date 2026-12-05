use std::collections::HashSet;

use crate::enemy_lead::MOST_OWN_STARTS_LEARNED;

/// The state starts this copy's own game made (or would have made, when held) on an enemy,
/// by the enemy's class (its vftable) and the four arguments. The host's start is played on the
/// guest only when this copy's game has made that very start before, since data from the other
/// copy must not reach the game's start function with arguments it never uses.
#[derive(Debug, Clone, Default)]
pub struct StartAllowList {
    learned: HashSet<(u64, [i32; 4])>,
}

impl StartAllowList {
    pub fn learn(&mut self, vftable: u64, state: [i32; 4]) {
        if self.learned.len() < MOST_OWN_STARTS_LEARNED {
            self.learned.insert((vftable, state));
        }
    }

    pub fn allows(&self, vftable: u64, state: [i32; 4]) -> bool {
        self.learned.contains(&(vftable, state))
    }

    pub fn len(&self) -> usize {
        self.learned.len()
    }

    pub fn is_empty(&self) -> bool {
        self.learned.is_empty()
    }

    pub fn forget(&mut self) {
        self.learned.clear();
    }
}

pub fn refused_start_line(
    enemy_label: &str,
    vftable_rva: Option<u64>,
    state: [i32; 4],
    learned: usize,
) -> String {
    let class = vftable_rva.map_or("class not read".to_owned(), |rva| {
        format!("class vftable rva {rva:#X}")
    });
    format!(
        "enemies: the host's start state {:#X} {} {} {} of {enemy_label} ({class}) is not played: this copy's own game has made no such start ({learned} learned); the pose still follows",
        state[0], state[1], state[2], state[3]
    )
}
