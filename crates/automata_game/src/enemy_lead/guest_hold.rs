use crate::enemies::EnemyId;
use crate::enemy_lead::LeadFollower;

/// Whether the guest holds a shared enemy to the host's lead this step, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestHold {
    Following,
    Paused,
    DefeatToldByTheHost,
    NewHere,
    NoFreshPose,
}

impl GuestHold {
    pub fn is_held(self) -> bool {
        self == Self::Following
    }

    /// The tail of a place line, saying who moves the enemy and why.
    pub fn note(self) -> &'static str {
        match self {
            Self::Following => "following the host",
            Self::Paused => "not held (this copy is paused or frozen), on its own",
            Self::DefeatToldByTheHost => "not held (the host told its defeat), on its own",
            Self::NewHere => "not held (new here), on its own",
            Self::NoFreshPose => "no fresh pose from the host, on its own",
        }
    }
}

/// The guest's hold of one shared enemy: only the host's told defeat, a pause, a body too new
/// here or a silent host lets it go.
pub fn guest_hold(
    follower: &LeadFollower,
    id: EnemyId,
    now_ms: u64,
    paused: bool,
    defeat_told_by_the_host: bool,
) -> GuestHold {
    if follower.fresh_pose(id, now_ms).is_none() {
        GuestHold::NoFreshPose
    } else if paused {
        GuestHold::Paused
    } else if defeat_told_by_the_host {
        GuestHold::DefeatToldByTheHost
    } else if !follower.holds(id, now_ms) {
        GuestHold::NewHere
    } else {
        GuestHold::Following
    }
}
