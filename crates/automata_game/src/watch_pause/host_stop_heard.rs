use crate::watch_pause::{
    HOST_WORLD_STOP_SILENT_AFTER_MS, HostWorldStop, world_stop_first_heard_line,
    world_stop_silent_line,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostStopHeard {
    newest: Option<HostWorldStop>,
    watching_since_ms: Option<u64>,
    first_heard_logged: bool,
    silence_logged: bool,
}

impl HostStopHeard {
    pub fn step(&mut self, linked: bool, heard: &[HostWorldStop]) -> Option<HostWorldStop> {
        if let Some(last) = heard.last() {
            self.newest = Some(*last);
        }
        if linked { self.newest } else { None }
    }

    pub fn hearing_line(
        &mut self,
        linked: bool,
        now_ms: u64,
        heard: &[HostWorldStop],
    ) -> Option<String> {
        if !linked {
            return None;
        }
        let since_ms = *self.watching_since_ms.get_or_insert(now_ms);
        if !self.first_heard_logged
            && let Some(stop) = heard.first().or(self.newest.as_ref())
        {
            self.first_heard_logged = true;
            return Some(world_stop_first_heard_line(stop.stopped, stop.total_ms));
        }
        let silent_for_ms = now_ms.saturating_sub(since_ms);
        if !self.first_heard_logged
            && !self.silence_logged
            && silent_for_ms >= HOST_WORLD_STOP_SILENT_AFTER_MS
        {
            self.silence_logged = true;
            return Some(world_stop_silent_line(silent_for_ms));
        }
        None
    }
}

pub fn detach_touches_the_game(process_is_exiting: bool) -> bool {
    !process_is_exiting
}
