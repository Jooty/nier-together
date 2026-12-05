mod event_trace;
mod probe_lines;

pub use event_trace::{EventFrameClock, EventTrace};
pub use probe_lines::{
    ActionStart, OwnEventAction, event_frame_line, flight_mode_line, guest_event_start_line,
    sound_name_hash, sound_post_line,
};

use crate::load_gate::StoryPlace;

pub const ACTION_START_LINES_LOGGED_PER_MINUTE_OUTSIDE_EVENTS: u32 = 150;
pub const SOUND_POST_LINES_LOGGED_PER_MINUTE: u32 = 80;
pub const SOUND_POSTS_ALWAYS_LOGGED_LAST_FRAMES: i32 = 90;
pub const SOUND_POST_LOGGED_AFTER_AN_EVENT_MS: u64 = 3_000;
pub const EVENT_FRAME_LINE_EVERY_MS: u64 = 250;
pub const MOST_EVENT_STARTS_KEPT: usize = 16;
pub const GAME_IMAGE_MOST_BYTES: u64 = 0x200_0000;
pub const SOUND_NAME_MOST_BYTES: usize = 64;
pub const FLIGHT_STAGE_SUB_PHASE_PREFIXES: [&str; 2] = ["00_50", "00_60"];
pub const CRASH_IN_EVENT_IDS: [i32; 2] = [0x10, 0x11];
pub const ACTION_STEP_FUNCTION_START: [u8; 24] = [
    0x40, 0x56, 0x48, 0x83, 0xEC, 0x50, 0x48, 0xC7, 0x44, 0x24, 0x20, 0xFE, 0xFF, 0xFF, 0xFF, 0x48,
    0x89, 0x5C, 0x24, 0x68, 0x48, 0x89, 0x6C, 0x24,
];
pub const SOUND_POST_BY_NAME_FUNCTION_START: [u8; 15] = [
    0x40, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x8B, 0xDA, 0x48, 0x89, 0x4C, 0x24, 0x20, 0x33, 0xD2,
];
pub const FLIGHT_MODE_SETTER_FUNCTION_START: [u8; 13] = [
    0x40, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x48, 0x8B, 0xD9, 0x85, 0xD2, 0x74, 0x70,
];

pub fn action_start_is_always_logged(event_plays: bool, place: &StoryPlace) -> bool {
    let sub_phase = place.sub_phase();
    event_plays
        || FLIGHT_STAGE_SUB_PHASE_PREFIXES
            .iter()
            .any(|prefix| sub_phase.starts_with(prefix))
}
