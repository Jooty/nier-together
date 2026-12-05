#[cfg(feature = "probes")]
mod boss_bar_probe;
mod boss_gauge_log;
mod boss_hit_log;
#[cfg(feature = "probes")]
mod boss_motion_probe;
mod bullet_hit_hook;
#[cfg(feature = "probes")]
mod ca_gauge_probe;
mod combat;
mod combat_view;
mod companion;
mod counters;
mod drop_hook;
#[cfg(feature = "probes")]
mod fight_actor_probe;
mod fill_in_copies;
mod game_calls;
mod gauge_opening_replay;
mod guest_combat;
mod hit_hook;
mod hold_hook;
mod host_combat;
mod install;
pub(crate) mod kaine_boss;
mod kaine_boss_gauge;
mod shared_actors;
mod spawn_hook;
mod status;
mod stone;
mod sync;
mod word_drop_hook;

pub(crate) use combat_view::applying_remote;
pub use counters::CombatCounts;
pub(crate) use fill_in_copies::existing_copies_line;
pub(crate) use gauge_opening_replay::{OpeningReplayStep, replay_guest_opening_hit};
pub(crate) use hold_hook::{cut_copy_step_before_move, is_held, set_driven_boss};
pub use install::install;
pub(crate) use kaine_boss::{
    apply_guest_boss_hits, boss_kaine_life, drive_kaine_boss, reset_boss_pvp,
};
pub use shared_actors::{shared_actor_id, shared_actor_of, shared_enemy_actors};
pub use status::{
    EnemySyncRole, EnemySyncStatus, enemy_id_text, enemy_sync_status, set_snap_enabled,
    snap_enabled,
};
pub use sync::tick_enemy_sync;

const MAX_RECENT_ENEMY_EVENTS: usize = 6;
const COPY_KILL_ATTEMPTS: u32 = 3;
const MOTION_FRAME_MOVED: f32 = 0.01;
const MOTION_STALL_MS: u64 = 1000;
const MOTION_RESTART_INTERVAL_MS: u64 = 500;
const SECOND_MOTION_LAYER: u32 = 1;
const PENDING_KILL_MAX_AGE_MS: u64 = 3000;
