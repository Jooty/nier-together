mod freeze_lines;
mod host_stop_heard;
mod host_world_stop;
mod pause_sounds;
mod request_glance;
mod watch_freeze;
mod world_stop_told;
mod world_stop_value;

pub use freeze_lines::{
    freeze_detached_line, freeze_ended_line, freeze_finished_after_the_own_pause_line,
    freeze_lacks_line, freeze_not_started_line, freeze_pending_unequal_tolerated_line,
    freeze_rebased_line, freeze_started_line, freeze_starts_late_line,
    freeze_waits_for_the_own_pause_line, pause_timer_probe_line, world_stop_first_heard_line,
    world_stop_silent_line, world_stop_told_line,
};
pub use host_stop_heard::{HostStopHeard, detach_touches_the_game};
pub use host_world_stop::host_world_is_stopped;
pub use pause_sounds::{PausePost, PauseSounds};
pub use request_glance::RequestGlance;
pub use watch_freeze::{FreezeRelease, WatchFreeze, WatchFreezeReadings, WatchFreezeStep};
pub use world_stop_told::{WorldStopTold, world_stop_goes_to_the_partner, world_stop_is_told};
pub use world_stop_value::HostWorldStop;

pub const HOST_STATE_COUNTS_AS_FRESH_FOR_MS: u64 = 3_000;
pub const WORLD_STOP_BIT: u32 = 0x8000_0000;
pub const PAUSE_STATE_IDLE: i32 = 1;
pub const PAUSE_STATE_SYSTEM_MENU: i32 = 2;
pub const PAUSE_STATE_PLAIN_PAUSE: i32 = 3;
pub const PAUSE_STATE_TAKING_A_SKIP: i32 = 6;
pub const OWN_CORRECTION_AT_MOST_MS: u64 = 1_000;
pub const HOST_WORLD_STOP_SILENT_AFTER_MS: u64 = 5_000;
