use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostWorldStop {
    pub stopped: bool,
    pub total_ms: u64,
}
