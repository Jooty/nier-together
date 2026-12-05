use crate::event_follow::{EventId, EventProgress};
use crate::prologue_probes::{
    CRASH_IN_EVENT_IDS, EVENT_FRAME_LINE_EVERY_MS, SOUND_POSTS_ALWAYS_LOGGED_LAST_FRAMES,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct EventTrace {
    latest: Option<EventProgress>,
    plays: bool,
    seen_ms: u64,
}

impl EventTrace {
    pub const fn new() -> Self {
        Self {
            latest: None,
            plays: false,
            seen_ms: 0,
        }
    }

    pub fn note(&mut self, progress: Option<EventProgress>, now_ms: u64) {
        self.plays = progress.is_some();
        if progress.is_some() {
            self.latest = progress;
            self.seen_ms = now_ms;
        }
    }

    pub fn plays(&self) -> bool {
        self.plays
    }

    pub fn playing_id(&self) -> Option<EventId> {
        self.latest
            .filter(|_| self.plays)
            .map(|progress| progress.id)
    }

    pub fn sound_posts_are_always_logged(&self) -> bool {
        self.latest.filter(|_| self.plays).is_some_and(|progress| {
            is_a_crash_in_event(progress.id)
                || progress.last_frame.saturating_sub(progress.frame)
                    <= SOUND_POSTS_ALWAYS_LOGGED_LAST_FRAMES
        })
    }

    pub fn plays_or_played_within(&self, now_ms: u64, ms: u64) -> bool {
        self.plays || (self.latest.is_some() && now_ms.saturating_sub(self.seen_ms) <= ms)
    }

    pub fn describe(&self, now_ms: u64) -> String {
        match (&self.latest, self.plays) {
            (Some(progress), true) => format!(
                "{} plays at frame {} of {}",
                progress.id.describe(),
                progress.frame,
                progress.last_frame
            ),
            (Some(progress), false) => format!(
                "no event plays, {} was seen {} ms ago",
                progress.id.describe(),
                now_ms.saturating_sub(self.seen_ms)
            ),
            (None, _) => "no event plays".to_owned(),
        }
    }
}

#[derive(Debug, Default)]
pub struct EventFrameClock {
    last_line_ms: Option<u64>,
}

impl EventFrameClock {
    pub const fn new() -> Self {
        Self { last_line_ms: None }
    }

    pub fn due(&mut self, now_ms: u64, progress: Option<&EventProgress>) -> bool {
        let in_the_crash_in = progress.is_some_and(|progress| is_a_crash_in_event(progress.id));
        if !in_the_crash_in {
            self.last_line_ms = None;
            return false;
        }
        let due = self
            .last_line_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= EVENT_FRAME_LINE_EVERY_MS);
        if due {
            self.last_line_ms = Some(now_ms);
        }
        due
    }
}

fn is_a_crash_in_event(id: EventId) -> bool {
    id.kind == 0 && CRASH_IN_EVENT_IDS.contains(&id.id)
}
