mod observed_post;
mod signal_lines;
mod signal_post;
mod signal_relay;

pub use observed_post::ObservedPost;
pub use signal_lines::{
    signal_hook_missing_line, signal_replay_off_line, signal_replay_on_line, signal_replayed_line,
    signal_sender_unknown_line, signal_told_line, signal_watched_line,
};
pub use signal_post::SignalPost;
pub use signal_relay::{SignalRelay, SignalReplay};

pub const SIGNAL_KEY_BYTES: usize = 16;
pub const SIGNAL_KEY_ACTION_ID_OFFSET: usize = 8;
pub const SIGNAL_STATE_READ_BYTES: usize = 0x14;
pub const SIGNAL_STATE_BUFFER_BYTES: usize = 0x20;
pub const SIGNAL_STATE_HASH_OFFSET: usize = 0;
pub const SIGNAL_STATE_NAME_OFFSET: usize = 8;
pub const SIGNAL_STATE_VALUE_OFFSET: usize = 0x10;
pub const MOST_SIGNAL_SENDERS_LEARNED: usize = 1_024;
pub const MOST_SIGNAL_NAMES_LEARNED: usize = 1_024;
pub const MOST_SIGNALS_LOGGED: usize = 256;
pub const MOST_POSTS_QUEUED: usize = 256;
pub const MOST_SIGNALS_TOLD_PER_TICK: usize = 32;
pub const ACTION_STATE_POST_FUNCTION_START: [u8; 33] = [
    0x48, 0x8B, 0xC4, 0x56, 0x57, 0x41, 0x56, 0x48, 0x83, 0xEC, 0x50, 0x48, 0xC7, 0x40, 0xB8, 0xFE,
    0xFF, 0xFF, 0xFF, 0x48, 0x89, 0x58, 0x10, 0x48, 0x89, 0x68, 0x18, 0x49, 0x8B, 0xF8, 0x48, 0x8B,
    0xE9,
];
