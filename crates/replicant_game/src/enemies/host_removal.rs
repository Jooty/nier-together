use crate::enemies::LARGEST_STORY_ACTOR_MAX_HP;

/// Whether the guest destroys its copy when the host's game removes that enemy. A story actor
/// (a 1 HP prop or villager) or one running its own talk or script is left to the guest's own
/// game: its scripts may wait on it, and the host may have removed an older actor of the same id.
/// Inside a host-led stretch the guest's scripts do not run, so nothing of its own would ever
/// remove the copy and it goes whatever it is.
pub fn host_removal_destroys_copy(
    max_hp: Option<i32>,
    runs_own_event: bool,
    in_host_led_stretch: bool,
) -> bool {
    in_host_led_stretch
        || (!runs_own_event && max_hp.is_some_and(|max_hp| max_hp > LARGEST_STORY_ACTOR_MAX_HP))
}
