mod guest_presses;
mod host_advances;
mod talk_lines;
mod talk_state;

pub use guest_presses::{GuestPressStep, GuestTalkPresses};
pub use host_advances::HostTalkAdvances;
pub use talk_lines::{
    talk_hook_missing_line, talk_hook_on_line, talk_press_dropped_line, talk_press_injected_line,
    talk_press_told_line, talk_presses_setting_line,
};
pub use talk_state::{
    TalkFrame, TalkFrameResult, TalkRole, TalkState, held_by_the_talk_only, mode_word_is_a_talk,
};

pub const TALK_MODE_WORD_VALUES: [i32; 2] = [4, 2];
pub const TALK_TRIGGER_ADDRESS_BYTES_LEN: usize = 6;
pub const TALK_TRIGGER_FUNCTION_START: [u8; 23] = [
    0x00, 0x02, 0x00, 0x00, 0x4C, 0x8B, 0xC1, 0x74, 0x0E, 0x8B, 0x41, 0x6C, 0x85, 0x01, 0xB8, 0x00,
    0x00, 0x00, 0x00, 0x0F, 0x95, 0xC0, 0xC3,
];
pub const HEARD_PRESS_GOES_STALE_AFTER_MS: u64 = 2_000;
pub const MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP: u32 = 8;
