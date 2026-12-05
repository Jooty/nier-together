use automata_game::boss_volley::VolleyLog;
use automata_game::enemies::EnemyId;
use automata_game::enemy_lead::{
    BossPlaceLog, BossStartLog, EnemyPose, LeadFollower, PlaceLog, StartTally,
};
use automata_game::minute_line_budget::MinuteLineBudget;

/// One shared enemy as the last count found it on this copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LedEnemy {
    pub id: EnemyId,
    pub body: usize,
    pub handle: u32,
}

/// A boss the host's last round sent, kept so its pose can be sent again between rounds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LedBossPose {
    pub pose: EnemyPose,
    pub body: usize,
    pub handle: u32,
}

/// The host-led part of the enemies driver: what the host counts and sends, what the guest
/// heard and follows each frame, and the place log both keep.
#[derive(Debug, Default)]
pub(super) struct LeadState {
    pub active: bool,
    pub states_are_hooked: bool,
    pub targets_are_hooked: bool,
    pub volleys_are_hooked: bool,
    pub volley_log: VolleyLog,
    pub volleys_heard: Vec<EnemyId>,
    pub tally: StartTally,
    pub follower: LeadFollower,
    pub enemies: Vec<LedEnemy>,
    pub place_log: PlaceLog,
    pub boss_starts: BossStartLog,
    pub boss_poses: Vec<LedBossPose>,
    pub boss_poses_sent_ms: Option<u64>,
    pub boss_places: BossPlaceLog,
    pub first_pose_heard: bool,
    pub first_start_played: bool,
    pub first_place_written: bool,
    pub first_target_written: bool,
    pub refused_start_lines: MinuteLineBudget,
}
