pub const POD_PROGRAM_BUTTON_HELD_BIT: u32 = 0x10;
pub const BODY_POD_PROGRAM_REQUEST_ACTIVE_OFFSET: u32 = 0x1_5EA0;
pub const BODY_POD_PROGRAM_REQUEST_ID_OFFSET: u32 = 0x1_5EA8;
pub const FIRST_POD_SKILL_STATE: i32 = 0xA6;
pub const LAST_POD_SKILL_STATE: i32 = 0xAB;
pub const POD_SKILL_STATE_IS_WATCHED_FOR_MS: u64 = 1_000;
pub const POD_SKILL_WATCH_LOGS_LIMIT: u32 = 40;
pub const POD_PROGRAM_STEP_FUNCTION_START: [u8; 12] = [
    0x40, 0x57, 0x48, 0x81, 0xEC, 0x90, 0x01, 0x00, 0x00, 0x48, 0x8B, 0x05,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PodSkillWatchEvent {
    PressReached,
    EnteredSkillState { state: i32, after_ms: u64 },
    StayedOutOfSkillStates { state: i32 },
}

/// Follows one fed pod-program press on the partner body until its pod enters a skill state or
/// the watch time runs out.
#[derive(Debug, Clone, Copy, Default)]
pub struct PodSkillWatch {
    watching_since_ms: Option<u64>,
    waiting_for_release: bool,
}

impl PodSkillWatch {
    pub const fn new() -> Self {
        Self {
            watching_since_ms: None,
            waiting_for_release: false,
        }
    }

    pub fn observe(
        &mut self,
        now_ms: u64,
        button_held: bool,
        state: i32,
    ) -> Option<PodSkillWatchEvent> {
        if !button_held {
            self.waiting_for_release = false;
        }
        if let Some(since_ms) = self.watching_since_ms {
            let waited_ms = now_ms.saturating_sub(since_ms);
            if is_a_pod_skill_state(state) {
                return Some(self.finish(PodSkillWatchEvent::EnteredSkillState {
                    state,
                    after_ms: waited_ms,
                }));
            }
            if waited_ms >= POD_SKILL_STATE_IS_WATCHED_FOR_MS {
                return Some(self.finish(PodSkillWatchEvent::StayedOutOfSkillStates { state }));
            }
            return None;
        }
        if button_held && !self.waiting_for_release {
            self.watching_since_ms = Some(now_ms);
            return Some(PodSkillWatchEvent::PressReached);
        }
        None
    }

    fn finish(&mut self, event: PodSkillWatchEvent) -> PodSkillWatchEvent {
        self.watching_since_ms = None;
        self.waiting_for_release = true;
        event
    }
}

pub fn is_a_pod_skill_state(state: i32) -> bool {
    (FIRST_POD_SKILL_STATE..=LAST_POD_SKILL_STATE).contains(&state)
}

pub fn pod_program_button_is_held(held_buttons: u32) -> bool {
    held_buttons & POD_PROGRAM_BUTTON_HELD_BIT != 0
}
