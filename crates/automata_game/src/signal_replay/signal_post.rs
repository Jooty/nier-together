use serde::{Deserialize, Serialize};

/// The host tells: its story action `sender` posted the state `hash` with `value` into the
/// action-state map outside a state change of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalPost {
    pub sender: u32,
    pub hash: u32,
    pub value: i32,
}

impl SignalPost {
    pub fn is_valid(&self) -> bool {
        self.sender != 0
    }
}
