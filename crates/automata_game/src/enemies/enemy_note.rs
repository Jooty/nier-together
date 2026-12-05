use serde::{Deserialize, Serialize};

use crate::enemies::{FALLBACK_ENEMIES_IN_ONE_NOTE, FallbackEnemy};
use crate::story_steps::SetSpawnStart;

/// What the host tells about enemies outside the roster: an enemy set that began to spawn, and
/// the enemies it numbered that no layout entry or generator names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EnemyNote {
    SpawnStart(SetSpawnStart),
    Fallbacks(Vec<FallbackEnemy>),
}

impl EnemyNote {
    pub fn is_valid(&self) -> bool {
        match self {
            Self::SpawnStart(start) => start.is_valid(),
            Self::Fallbacks(enemies) => {
                enemies.len() <= FALLBACK_ENEMIES_IN_ONE_NOTE
                    && enemies.iter().all(FallbackEnemy::is_valid)
            }
        }
    }
}
