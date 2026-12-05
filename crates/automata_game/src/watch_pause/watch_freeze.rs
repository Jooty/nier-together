use crate::event_follow::PAUSE_STATE_EVENT_PAUSE;
use crate::watch_pause::{
    HOST_STATE_COUNTS_AS_FRESH_FOR_MS, HostWorldStop, OWN_CORRECTION_AT_MOST_MS, PAUSE_STATE_IDLE,
    PAUSE_STATE_PLAIN_PAUSE, PAUSE_STATE_SYSTEM_MENU, PAUSE_STATE_TAKING_A_SKIP, PauseSounds,
    RequestGlance, freeze_detached_line, freeze_ended_line,
    freeze_finished_after_the_own_pause_line, freeze_lacks_line, freeze_not_started_line,
    freeze_rebased_line, freeze_started_line, freeze_starts_late_line,
    freeze_waits_for_the_own_pause_line,
};

const PAUSE_STATES_THAT_CLOSE_THEMSELVES: [i32; 4] = [
    PAUSE_STATE_SYSTEM_MENU,
    PAUSE_STATE_PLAIN_PAUSE,
    PAUSE_STATE_EVENT_PAUSE,
    PAUSE_STATE_TAKING_A_SKIP,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreezeRelease {
    HostResumed,
    NoFreshStateFromTheHost,
    PartnerUnlinked,
    ACutscenePlaysHere,
    NotInPlay,
    ALoadIsAsked,
    Detached,
    PauseMachineIsElsewhere,
    TotalsDiffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchFreezeReadings {
    pub now_ms: u64,
    pub partner_is_linked: bool,
    pub watches: bool,
    pub host_stop: Option<HostWorldStop>,
    pub host_state_age_ms: Option<u64>,
    pub a_cutscene_plays_here: bool,
    pub event_pause_holds_the_clock: bool,
    pub in_play: bool,
    pub a_load_is_asked: bool,
    pub request: RequestGlance,
    pub own_pause_state: Option<i32>,
    pub bit_is_set: bool,
    pub clock_is_stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchFreezeStep {
    pub write_bit: Option<bool>,
    pub stop_clock: Option<bool>,
    pub note: bool,
    pub pause_sounds: Option<PauseSounds>,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NotFreezing {
    reason: &'static str,
    pause_state: Option<i32>,
    request: RequestGlance,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WatchFreeze {
    since_ms: Option<u64>,
    set_the_bit: bool,
    stopped_the_clock: bool,
    posted_pause_in: bool,
    waiting_logged: bool,
    own_total_ms: u64,
    synced: bool,
    last_tick_ms: Option<u64>,
    tick_interval_ms: u64,
    world_was_stopped: bool,
    seen_host_stop: Option<HostWorldStop>,
    seen_at_ms: u64,
    start_not_before_ms: Option<u64>,
    stay_until_ms: Option<u64>,
    restart_late_by_ms: Option<u64>,
    not_freezing_said: Option<NotFreezing>,
}

impl WatchFreeze {
    pub fn step(&mut self, readings: &WatchFreezeReadings) -> WatchFreezeStep {
        self.add_the_stopped_time(readings.now_ms);
        let mut logs = self.hear_the_host(readings);
        let release = self.release_of(readings);
        self.keep_in_sync(readings, release);
        let restart_late_by_ms = self.restart_late_by_ms.take();
        let mut step = match release {
            Some(release) => self.release(readings, release),
            None => self.hold(readings),
        };
        if release == Some(FreezeRelease::TotalsDiffer)
            && let Some(late) = restart_late_by_ms
        {
            self.start_not_before_ms = Some(readings.now_ms + late);
        }
        self.world_was_stopped = step.write_bit.unwrap_or(readings.bit_is_set);
        self.say_why_it_does_not_freeze(readings, release, &mut logs);
        logs.append(&mut step.logs);
        step.logs = logs;
        step
    }

    pub fn detach(&mut self) -> WatchFreezeStep {
        let mut step = WatchFreezeStep::default();
        if !self.holds_anything() {
            return step;
        }
        if self.set_the_bit {
            step.write_bit = Some(false);
        }
        if self.stopped_the_clock {
            step.stop_clock = Some(false);
        }
        if self.posted_pause_in {
            step.pause_sounds = Some(PauseSounds::Out);
        }
        step.logs.push(freeze_detached_line());
        *self = Self::default();
        step
    }

    pub fn holds_anything(&self) -> bool {
        self.since_ms.is_some()
            || self.set_the_bit
            || self.stopped_the_clock
            || self.posted_pause_in
    }

    pub fn is_frozen(&self) -> bool {
        self.since_ms.is_some()
    }

    fn add_the_stopped_time(&mut self, now_ms: u64) {
        let elapsed = self
            .last_tick_ms
            .map_or(0, |last_ms| now_ms.saturating_sub(last_ms));
        self.last_tick_ms = Some(now_ms);
        if elapsed > 0 {
            self.tick_interval_ms = elapsed;
        }
        if self.world_was_stopped {
            self.own_total_ms += elapsed;
        }
    }

    fn say_why_it_does_not_freeze(
        &mut self,
        readings: &WatchFreezeReadings,
        release: Option<FreezeRelease>,
        logs: &mut Vec<String>,
    ) {
        let host_is_stopped = readings.host_stop.is_some_and(|stop| stop.stopped);
        if !host_is_stopped || !readings.partner_is_linked || self.since_ms.is_some() {
            self.not_freezing_said = None;
            return;
        }
        let reason = match release {
            Some(release) => release.label(),
            None if self.start_not_before_ms.is_some() => return,
            None if readings.own_pause_state != Some(PAUSE_STATE_IDLE) => {
                "this copy's own pause is open"
            }
            None => "the event pause holds the clock",
        };
        let now = NotFreezing {
            reason,
            pause_state: readings.own_pause_state,
            request: readings.request,
        };
        if self.not_freezing_said != Some(now) {
            self.not_freezing_said = Some(now);
            logs.push(freeze_not_started_line(
                reason,
                readings.own_pause_state,
                &readings.request,
            ));
        }
    }

    fn host_total_now(&self, now_ms: u64) -> u64 {
        match self.seen_host_stop {
            Some(stop) if stop.stopped => stop.total_ms + now_ms.saturating_sub(self.seen_at_ms),
            Some(stop) => stop.total_ms,
            None => 0,
        }
    }

    fn hear_the_host(&mut self, readings: &WatchFreezeReadings) -> Vec<String> {
        let mut logs = Vec::new();
        if readings.host_stop == self.seen_host_stop {
            return logs;
        }
        let total_before = self.seen_host_stop.map(|seen| seen.total_ms);
        self.seen_host_stop = readings.host_stop;
        self.seen_at_ms = readings.now_ms;
        self.start_not_before_ms = None;
        self.stay_until_ms = None;
        self.restart_late_by_ms = None;
        let Some(stop) = readings.host_stop else {
            return logs;
        };
        if total_before.is_some_and(|before_ms| stop.total_ms < before_ms) {
            logs.push(freeze_rebased_line(stop.total_ms, self.own_total_ms));
            self.own_total_ms = stop.total_ms;
            return logs;
        }
        if !self.synced {
            return logs;
        }
        if stop.stopped {
            let too_much = self.own_total_ms.saturating_sub(stop.total_ms);
            let late = too_much.min(OWN_CORRECTION_AT_MOST_MS);
            if self.since_ms.is_none() && late > 0 {
                self.start_not_before_ms = Some(readings.now_ms + late);
                logs.push(freeze_starts_late_line(too_much, late));
            } else if self.since_ms.is_some() && late > self.tick_interval_ms / 2 {
                self.restart_late_by_ms = Some(late);
                logs.push(freeze_starts_late_line(too_much, late));
            }
        }
        if !stop.stopped && self.since_ms.is_some() {
            let lacks = stop.total_ms.saturating_sub(self.own_total_ms);
            let extra = lacks.min(OWN_CORRECTION_AT_MOST_MS);
            if extra > 0 {
                self.stay_until_ms = Some(readings.now_ms + extra);
                logs.push(freeze_lacks_line(lacks, extra));
            }
        }
        logs
    }

    fn keep_in_sync(&mut self, readings: &WatchFreezeReadings, release: Option<FreezeRelease>) {
        let own_menu_is_open = readings
            .own_pause_state
            .is_some_and(|state| PAUSE_STATES_THAT_CLOSE_THEMSELVES.contains(&state));
        if own_menu_is_open
            || !readings.watches
            || !matches!(
                release,
                None | Some(FreezeRelease::HostResumed | FreezeRelease::TotalsDiffer)
            )
            || readings.host_stop.is_none()
        {
            self.synced = false;
            return;
        }
        if !self.synced && readings.own_pause_state == Some(PAUSE_STATE_IDLE) {
            self.own_total_ms = self.host_total_now(readings.now_ms);
            self.synced = true;
        }
    }

    fn hold(&mut self, readings: &WatchFreezeReadings) -> WatchFreezeStep {
        let mut step = WatchFreezeStep {
            note: true,
            ..WatchFreezeStep::default()
        };
        if readings.own_pause_state != Some(PAUSE_STATE_IDLE) {
            if self.since_ms.is_some() && !self.waiting_logged {
                self.waiting_logged = true;
                step.logs.push(freeze_waits_for_the_own_pause_line());
            }
            return step;
        }
        if readings.event_pause_holds_the_clock {
            return step;
        }
        self.waiting_logged = false;
        if self.since_ms.is_none() {
            if self.start_not_before_ms.is_some_and(|not_before_ms| {
                self.is_before_nearest_tick(readings.now_ms, not_before_ms)
            }) {
                return step;
            }
            self.start_not_before_ms = None;
            self.since_ms = Some(readings.now_ms);
            step.logs.push(freeze_started_line());
            if !self.posted_pause_in {
                self.posted_pause_in = true;
                step.pause_sounds = Some(PauseSounds::In);
            }
        }
        if !readings.bit_is_set {
            step.write_bit = Some(true);
            self.set_the_bit = true;
        }
        if !readings.clock_is_stopped {
            step.stop_clock = Some(true);
            self.stopped_the_clock = true;
        }
        step
    }

    fn release(
        &mut self,
        readings: &WatchFreezeReadings,
        release: FreezeRelease,
    ) -> WatchFreezeStep {
        let mut step = WatchFreezeStep::default();
        self.start_not_before_ms = None;
        self.stay_until_ms = None;
        if !self.holds_anything() {
            return step;
        }
        let forced = matches!(
            release,
            FreezeRelease::ALoadIsAsked | FreezeRelease::Detached
        );
        let own_pause_finishes_itself = readings
            .own_pause_state
            .is_some_and(|state| PAUSE_STATES_THAT_CLOSE_THEMSELVES.contains(&state));
        let can_undo_now = !own_pause_finishes_itself || forced;
        let announce = self.since_ms.take();
        self.waiting_logged = false;
        if can_undo_now {
            self.undo(readings, &mut step);
        }
        if let Some(since_ms) = announce {
            step.logs.push(freeze_ended_line(
                release,
                readings.now_ms.saturating_sub(since_ms),
                can_undo_now,
            ));
        } else if can_undo_now && (step.write_bit.is_some() || step.stop_clock.is_some()) {
            step.logs.push(freeze_finished_after_the_own_pause_line());
        }
        step
    }

    fn undo(&mut self, readings: &WatchFreezeReadings, step: &mut WatchFreezeStep) {
        if self.set_the_bit && readings.bit_is_set {
            step.write_bit = Some(false);
        }
        self.set_the_bit = false;
        if self.stopped_the_clock
            && readings.clock_is_stopped
            && !readings.event_pause_holds_the_clock
        {
            step.stop_clock = Some(false);
        }
        self.stopped_the_clock = false;
        // A forced undo under the guest's own open menu keeps the pair owed: our Out would lift
        // the music and core pause under the menu, which posts its own Out on close.
        let own_pause_is_open = readings
            .own_pause_state
            .is_some_and(|state| PAUSE_STATES_THAT_CLOSE_THEMSELVES.contains(&state));
        if self.posted_pause_in && !own_pause_is_open {
            self.posted_pause_in = false;
            step.pause_sounds = Some(PauseSounds::Out);
        }
    }

    fn release_of(&self, readings: &WatchFreezeReadings) -> Option<FreezeRelease> {
        if !readings.partner_is_linked {
            return Some(FreezeRelease::PartnerUnlinked);
        }
        if readings.a_cutscene_plays_here {
            return Some(FreezeRelease::ACutscenePlaysHere);
        }
        if readings.a_load_is_asked {
            return Some(FreezeRelease::ALoadIsAsked);
        }
        if !readings.in_play {
            return Some(FreezeRelease::NotInPlay);
        }
        let state_is_known = readings.own_pause_state.is_some_and(|state| {
            state == PAUSE_STATE_IDLE || PAUSE_STATES_THAT_CLOSE_THEMSELVES.contains(&state)
        });
        if !state_is_known {
            return Some(FreezeRelease::PauseMachineIsElsewhere);
        }
        match (readings.host_stop, readings.host_state_age_ms) {
            (_, Some(age_ms)) if age_ms > HOST_STATE_COUNTS_AS_FRESH_FOR_MS => {
                Some(FreezeRelease::NoFreshStateFromTheHost)
            }
            (Some(stop), Some(_)) if stop.stopped && self.restart_late_by_ms.is_some() => {
                Some(FreezeRelease::TotalsDiffer)
            }
            (_, None) => Some(FreezeRelease::NoFreshStateFromTheHost),
            (Some(stop), Some(_)) if stop.stopped => None,
            _ if self.stays_frozen_for_what_it_lacks(readings.now_ms) => None,
            _ => Some(FreezeRelease::HostResumed),
        }
    }

    fn stays_frozen_for_what_it_lacks(&self, now_ms: u64) -> bool {
        self.since_ms.is_some()
            && self
                .stay_until_ms
                .is_some_and(|until_ms| self.is_before_nearest_tick(now_ms, until_ms))
    }

    fn is_before_nearest_tick(&self, now_ms: u64, target_ms: u64) -> bool {
        now_ms + self.tick_interval_ms / 2 < target_ms
    }
}

impl FreezeRelease {
    pub fn label(self) -> &'static str {
        match self {
            Self::HostResumed => "the partner resumed",
            Self::NoFreshStateFromTheHost => "no fresh state from the partner",
            Self::PartnerUnlinked => "the partner is not linked",
            Self::ACutscenePlaysHere => "a cutscene plays here, its pause rule takes over",
            Self::NotInPlay => "this copy is not in play",
            Self::ALoadIsAsked => "a load is asked for",
            Self::Detached => "the mod is detaching",
            Self::TotalsDiffer => {
                "this copy has stopped more than the partner, the freeze starts again late"
            }
            Self::PauseMachineIsElsewhere => "the pause machine is in a state outside the menus",
        }
    }
}
