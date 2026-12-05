use crate::talk_follow::{
    HEARD_PRESS_GOES_STALE_AFTER_MS, MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP,
    talk_press_dropped_line, talk_press_injected_line,
};

/// The advances of the host's talk that this guest still has to press, one frame each.
#[derive(Debug, Default)]
pub struct GuestTalkPresses {
    last_heard: Option<u32>,
    pending: u32,
    waiting_since_ms: Option<u64>,
    injected: u32,
    own_advances: u32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct GuestPressStep {
    pub press_next_frame: bool,
    pub logs: Vec<String>,
}

impl GuestTalkPresses {
    /// The count is the host's running total, so a repeated message adds nothing and a small step
    /// forward adds that many presses. Anything else (the first message heard, a host that restarted
    /// its count, a guest that joined late) only re-bases on this count and presses once for it.
    pub fn hear(&mut self, count: u32, now_ms: u64) {
        let new = match self.last_heard {
            Some(last) if count == last => return,
            Some(last)
                if (1..=MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP)
                    .contains(&count.wrapping_sub(last)) =>
            {
                count.wrapping_sub(last)
            }
            _ => 1,
        };
        self.last_heard = Some(count);
        self.pending = self.pending.saturating_add(new);
        self.waiting_since_ms.get_or_insert(now_ms);
    }

    /// Decides the press of the coming frame; `advance_seen` says the frame just ended held an
    /// advance, injected or the player's own.
    pub fn frame(&mut self, now_ms: u64, talk_is_open: bool, advance_seen: bool) -> GuestPressStep {
        let mut step = GuestPressStep::default();
        if advance_seen {
            self.own_advances = self.own_advances.wrapping_add(1);
        }
        let stale = self
            .waiting_since_ms
            .is_some_and(|since| now_ms.saturating_sub(since) > HEARD_PRESS_GOES_STALE_AFTER_MS);
        if stale {
            step.logs.push(talk_press_dropped_line(
                self.pending,
                self.last_heard.unwrap_or_default(),
            ));
            self.pending = 0;
            self.waiting_since_ms = None;
        }
        if self.pending > 0 && talk_is_open {
            self.pending -= 1;
            self.injected = self.injected.wrapping_add(1);
            self.waiting_since_ms = (self.pending > 0).then_some(now_ms);
            step.press_next_frame = true;
            step.logs.push(talk_press_injected_line(
                self.injected,
                self.last_heard.unwrap_or_default(),
                self.own_advances,
            ));
        }
        step
    }
}
