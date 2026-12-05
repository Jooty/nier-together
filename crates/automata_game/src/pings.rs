mod ping_camera;
mod ping_note;
mod ping_rules;

pub use ping_camera::automata_ping_target;
pub use ping_note::PingNote;
pub use ping_rules::{PingInputs, ping_cannot_be_sent_reason, ping_cannot_be_shown_reason};

pub const PING_ENEMY_CANDIDATES_AT_MOST: usize = 256;
