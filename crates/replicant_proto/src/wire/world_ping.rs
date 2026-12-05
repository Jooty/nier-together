use serde::{Deserialize, Serialize};

use crate::wire::{EnemyId, WireError};

pub const MAX_PING_COORDINATE_ABS: f32 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldPingNote {
    pub phase: u16,
    pub point: [f32; 3],
    pub target: Option<EnemyId>,
}

impl WorldPingNote {
    pub fn validate(&self) -> Result<(), WireError> {
        if self
            .point
            .iter()
            .any(|axis| !axis.is_finite() || axis.abs() > MAX_PING_COORDINATE_ABS)
        {
            return Err(WireError::OutOfRange {
                field: "world_ping",
            });
        }
        self.target.map_or(Ok(()), |target| target.validate())
    }
}
