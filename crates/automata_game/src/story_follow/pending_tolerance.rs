use crate::story_follow::{
    PENDING_UNEQUAL_TO_CURRENT_TOLERATED_AFTER_MS, RequestReadiness,
    pending_unequal_to_current_tolerated_line,
};
use crate::watch_pause::freeze_pending_unequal_tolerated_line;

#[derive(Debug, Clone, Default)]
pub struct PendingTolerance {
    unequal_since_ms: Option<u64>,
    tolerated_logged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RequestVerdict {
    Takeable,
    Waiting,
    ToleratedNow { differed_ms: u64 },
    Tolerated,
}

impl PendingTolerance {
    pub(super) fn can_take_a_request(
        &mut self,
        readiness: &RequestReadiness,
        now_ms: u64,
        logs: &mut Vec<String>,
    ) -> bool {
        match self.verdict(readiness, now_ms) {
            RequestVerdict::Takeable | RequestVerdict::Tolerated => true,
            RequestVerdict::Waiting => false,
            RequestVerdict::ToleratedNow { differed_ms } => {
                logs.push(pending_unequal_to_current_tolerated_line(
                    differed_ms,
                    readiness,
                ));
                true
            }
        }
    }

    pub fn a_load_is_pending(
        &mut self,
        readiness: &RequestReadiness,
        now_ms: u64,
        logs: &mut Vec<String>,
    ) -> bool {
        match self.verdict(readiness, now_ms) {
            RequestVerdict::Takeable | RequestVerdict::Tolerated => false,
            RequestVerdict::Waiting => true,
            RequestVerdict::ToleratedNow { differed_ms } => {
                logs.push(freeze_pending_unequal_tolerated_line(differed_ms));
                false
            }
        }
    }

    fn verdict(&mut self, readiness: &RequestReadiness, now_ms: u64) -> RequestVerdict {
        if readiness.can_take_a_request() {
            self.unequal_since_ms = None;
            self.tolerated_logged = false;
            return RequestVerdict::Takeable;
        }
        if !readiness.is_idle_with_pending_unequal_to_current() {
            self.unequal_since_ms = None;
            self.tolerated_logged = false;
            return RequestVerdict::Waiting;
        }
        let since_ms = *self.unequal_since_ms.get_or_insert(now_ms);
        let differed_ms = now_ms.saturating_sub(since_ms);
        if differed_ms < PENDING_UNEQUAL_TO_CURRENT_TOLERATED_AFTER_MS {
            return RequestVerdict::Waiting;
        }
        if self.tolerated_logged {
            return RequestVerdict::Tolerated;
        }
        self.tolerated_logged = true;
        RequestVerdict::ToleratedNow { differed_ms }
    }
}
