mod ping_camera;
mod ping_hit;
mod ping_rules;
mod ping_target;

pub use ping_camera::{PingRay, ping_ray};
pub use ping_hit::ping_hit_point;
pub use ping_rules::{PingInputs, ping_cannot_be_sent_reason, ping_cannot_be_shown_reason};
pub use ping_target::replicant_ping_target;

pub const PING_LINE_QUERY_REACH_UNITS: f32 = 60.0;
pub const PING_EYE_FROM_DEPTH_PLANE_TOLERANCE_UNITS: f32 = 1.0;
pub const PING_ENEMY_CANDIDATES_AT_MOST: usize = 256;
