use kindred_hook::ping::ping_point_is_sane;
use serde::{Deserialize, Serialize};

use crate::enemies::EnemyId;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PingNote {
    pub phase_id: i32,
    pub point: [f32; 3],
    pub target: Option<EnemyId>,
}

impl PingNote {
    pub fn is_valid(&self) -> bool {
        ping_point_is_sane(self.point)
    }
}
