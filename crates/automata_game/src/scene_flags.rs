mod flag_lines;
mod flag_names;
mod flag_parts;
mod flags_machine;
mod flags_step;

pub use flag_names::{flag_is_kept_local, flag_name_is_valid};
pub use flag_parts::{SceneFlagsPart, parts_of};
pub use flags_machine::{SceneFlagsMachine, SceneFlagsReadings};
pub use flags_step::SceneFlagsStep;

pub const SCENE_FLAG_PREFIXES_KEPT_LOCAL: [&str; 5] = ["Buddy/", "PL/", "DLC_", "playgo", "auto/"];
pub const MOST_SCENE_FLAG_NAME_BYTES: usize = 48;
pub const MOST_SCENE_FLAGS_SENT: usize = 1_500;
pub const MOST_SCENE_FLAGS_SET_IN_ONE_STEP: usize = 64;
pub const SCENE_FLAG_PART_NAME_BYTES: usize = 400;
pub const SCENE_FLAGS_CHECKED_EVERY_MS: u64 = 1_000;
pub const SCENE_FLAGS_RESENT_EVERY_MS: u64 = 5_000;
pub const HOST_LISTS_WITHOUT_A_FLAG_BEFORE_ITS_REMOVAL: u32 = 3;
pub const SCENE_STATE_FLAG_LIST_OFFSET: u64 = 0x98;
pub const SCENE_STATE_FLAG_COUNT_OFFSET: u64 = 0xA0;
pub const SCENE_STATE_FLAG_ENTRY_LEN: usize = 0x20;
pub const SCENE_STATE_FLAG_NAME_OFFSET: usize = 0x10;
pub const INTERNED_NAME_TEXT_OFFSET: u64 = 0x28;
pub const MOST_SCENE_STATE_FLAGS_READ: u64 = 8_192;
