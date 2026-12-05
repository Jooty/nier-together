use crate::travel::JumpRole;
use crate::watch_pause::HostWorldStop;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorldStopTold {
    told: Option<bool>,
    total_ms: u64,
    last_tick_ms: Option<u64>,
    was_stopped: bool,
}

impl WorldStopTold {
    pub fn step(&mut self, linked: bool, stopped: bool, now_ms: u64) -> Option<HostWorldStop> {
        if self.was_stopped
            && let Some(last_ms) = self.last_tick_ms
        {
            self.total_ms += now_ms.saturating_sub(last_ms);
        }
        self.last_tick_ms = Some(now_ms);
        self.was_stopped = stopped;
        if !linked {
            self.told = None;
            return None;
        }
        if self.told == Some(stopped) {
            return None;
        }
        self.told = Some(stopped);
        Some(HostWorldStop {
            stopped,
            total_ms: self.total_ms,
        })
    }
}

/// Either player tells its world stop while a partner is linked, and hears the partner's.
pub fn world_stop_goes_to_the_partner(role: JumpRole, partner_present: bool) -> bool {
    role != JumpRole::Solo && partner_present
}

/// A stop counts only outside a mirrored cutscene: there the event pause is shared instead.
pub fn world_stop_is_told(world_is_stopped: bool, a_cutscene_plays_here: bool) -> bool {
    world_is_stopped && !a_cutscene_plays_here
}
