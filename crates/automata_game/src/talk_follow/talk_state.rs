use crate::partner::NotFree;
use crate::talk_follow::{
    GuestTalkPresses, HostTalkAdvances, TALK_MODE_WORD_VALUES, talk_press_told_line,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TalkRole {
    HostWithPartner,
    Guest,
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct TalkFrame<'a> {
    pub role: TalkRole,
    pub now_ms: u64,
    pub advance_seen: bool,
    pub told: &'a [u32],
    pub watching: bool,
    pub mode_word: i32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TalkFrameResult {
    pub tell_advance: Option<u32>,
    pub press_next_frame: bool,
    pub logs: Vec<String>,
}

/// Both halves of the talk follow: a host counts its advances, a guest presses the ones it heard.
#[derive(Debug, Default)]
pub struct TalkState {
    host: HostTalkAdvances,
    guest: GuestTalkPresses,
}

impl TalkState {
    pub fn frame(&mut self, frame: TalkFrame) -> TalkFrameResult {
        let mut result = TalkFrameResult::default();
        match frame.role {
            TalkRole::HostWithPartner => {
                result.tell_advance = self.host.frame(frame.advance_seen);
                if let Some(count) = result.tell_advance {
                    result.logs.push(talk_press_told_line(count));
                }
            }
            TalkRole::Guest => {
                for count in frame.told {
                    self.guest.hear(*count, frame.now_ms);
                }
                let talk_to_press = frame.watching && mode_word_is_a_talk(frame.mode_word);
                let step = self
                    .guest
                    .frame(frame.now_ms, talk_to_press, frame.advance_seen);
                result.press_next_frame = step.press_next_frame;
                result.logs = step.logs;
            }
            TalkRole::Other => {}
        }
        result
    }
}

/// The values the mode word showed per line of the post-boss talk (4, then 2); any other value
/// is another UI scene holding the controls, such as a menu, and is never a talk to press into.
pub fn mode_word_is_a_talk(mode: i32) -> bool {
    TALK_MODE_WORD_VALUES.contains(&mode)
}

/// True when the only thing holding the guest's hero is a talk: the mode word shows a talk value
/// and no event plays on this copy.
pub fn held_by_the_talk_only(local_not_free: Option<NotFree>, a_local_event_plays: bool) -> bool {
    !a_local_event_plays
        && matches!(
            local_not_free,
            Some(NotFree::ControllerStoppingMode(mode)) if mode_word_is_a_talk(mode)
        )
}
