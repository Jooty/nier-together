use crate::signal_replay::{ObservedPost, SignalPost, SignalReplay};
use crate::story_steps::StoryStepsMode;

pub fn signal_replay_on_line(mode: StoryStepsMode) -> String {
    format!(
        "signals: the action-state post is hooked (story_steps {}); {}",
        mode.label(),
        if mode.holds_and_applies() {
            "the host tells story-sorted signals, the guest replays them"
        } else {
            "posts are only logged, nothing is told or replayed"
        }
    )
}

pub fn signal_replay_off_line() -> String {
    "signals: story_steps is off, the action-state post is not hooked".to_owned()
}

pub fn signal_hook_missing_line(label: &str, address: u64) -> String {
    format!("signals: the start of {label} at {address:#x} is not the noted one, nothing hooked")
}

pub fn signal_watched_line(post: &ObservedPost, sort: Option<&str>) -> String {
    format!(
        "signals: post by action {:#x}, hash {:#x}, value {}, sender class {}",
        post.sender(),
        post.hash,
        post.value,
        sort.unwrap_or("none")
    )
}

pub fn signal_told_line(post: &SignalPost) -> String {
    format!(
        "signals: told the partner action {:#x} posted {:#x} ({})",
        post.sender, post.hash, post.value
    )
}

pub fn signal_replayed_line(post: &SignalPost, replay: &SignalReplay) -> String {
    format!(
        "signals: replayed action {:#x} posting {:#x} ({}){}",
        post.sender,
        post.hash,
        post.value,
        if replay.name == 0 {
            ", its name is not known here"
        } else {
            ""
        }
    )
}

pub fn signal_sender_unknown_line(post: &SignalPost, loaded: bool) -> String {
    format!(
        "signals: not replayed, action {:#x} posting {:#x} {}",
        post.sender,
        post.hash,
        if loaded {
            "has not posted on this copy yet"
        } else {
            "is not loaded here"
        }
    )
}
