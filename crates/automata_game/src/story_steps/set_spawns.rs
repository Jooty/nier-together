use serde::{Deserialize, Serialize};

use crate::story_steps::{
    ACTION_DONE_STATE_HASH, ENEMY_SET_SPAWN_DELAY_STATE_HASH, ENEMY_SET_SPAWN_START_WAITS_MS,
    ENEMY_SET_SPAWN_STATE_HASH, ENEMY_SET_WAIT_STATE_HASH, MOST_SET_SPAWN_STARTS_WAITING,
};

/// The host tells: its enemy set action `action` began to spawn (it left its wait for the spawn delay).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSpawnStart {
    pub action: u32,
}

/// The state hash of this copy's story action with an id (none: no such action is loaded here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetStateLook {
    pub id: u32,
    pub state_hash: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SetSpawnStep {
    pub start: Vec<u32>,
    pub logs: Vec<String>,
}

/// The guest's side: the host's spawn starts that wait for this copy's own set to be in its wait.
#[derive(Debug, Clone, Default)]
pub struct SetSpawnFollow {
    waiting: Vec<(u32, u64)>,
}

impl SetSpawnStart {
    pub fn is_valid(&self) -> bool {
        self.action != 0
    }
}

impl SetSpawnFollow {
    pub fn hear(&mut self, now_ms: u64, start: &SetSpawnStart) -> String {
        if self
            .waiting
            .iter()
            .any(|(action, _)| *action == start.action)
        {
            return format!(
                "story steps: the host's enemy set {:#X} began to spawn again; already waiting for it here",
                start.action
            );
        }
        if self.waiting.len() >= MOST_SET_SPAWN_STARTS_WAITING {
            self.waiting.remove(0);
        }
        self.waiting.push((start.action, now_ms));
        format!(
            "story steps: the host's enemy set {:#X} began to spawn, this copy's set follows once it waits",
            start.action
        )
    }

    pub fn ids_waiting(&self) -> Vec<u32> {
        self.waiting.iter().map(|(action, _)| *action).collect()
    }

    pub fn step(&mut self, now_ms: u64, looks: &[SetStateLook]) -> SetSpawnStep {
        let mut step = SetSpawnStep::default();
        self.waiting.retain(|(action, since_ms)| {
            let hash = looks
                .iter()
                .find(|look| look.id == *action)
                .and_then(|look| look.state_hash);
            match hash {
                Some(ENEMY_SET_WAIT_STATE_HASH) => {
                    step.start.push(*action);
                    false
                }
                Some(
                    ENEMY_SET_SPAWN_DELAY_STATE_HASH
                    | ENEMY_SET_SPAWN_STATE_HASH
                    | ACTION_DONE_STATE_HASH,
                ) => {
                    step.logs.push(format!(
                        "story steps: the enemy set {action:#X} already spawns or is over here, the host's start needs nothing"
                    ));
                    false
                }
                _ if now_ms.saturating_sub(*since_ms) >= ENEMY_SET_SPAWN_START_WAITS_MS => {
                    step.logs.push(format!(
                        "story steps: the enemy set {action:#X} was not in its wait here (state hash {}) within {ENEMY_SET_SPAWN_START_WAITS_MS} ms, the host's start is dropped",
                        hash.map_or("none: not loaded".to_owned(), |hash| format!("{hash:#X}"))
                    ));
                    false
                }
                _ => true,
            }
        });
        step
    }

    pub fn forget(&mut self) {
        self.waiting.clear();
    }
}
