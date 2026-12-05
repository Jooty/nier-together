use std::collections::VecDeque;

use crate::event_follow::{
    BUDGETS_THAT_MAY_FAIL_TO_SHRINK_THE_LEAD, CLOCK_AHEAD_FRAMES_BEFORE_HOLDING,
    CLOCK_AHEAD_FRAMES_WHERE_A_HOLD_ENDS, CLOCK_EDGE_FREE_MARGIN_MS, CLOCK_FRAMES_PER_SECOND,
    CLOCK_NOTE_TOO_OLD_TO_ACT_ON_MS, CLOCK_QUIET_BEFORE_DISARMING_MS, ClockOffset,
    EVENT_CLOCK_SEND_INTERVAL_MS, EventClockNote, EventId, EventSend, EventStep,
    FROZEN_PARTNER_FRAME_GIVE_UP_MS, MOST_CLOCK_HOLD_FRAMES, MOST_TICK_GAP_TRUSTED_MS,
    NOTES_A_LEAD_MUST_PERSIST_OVER, OWN_FRAME_STANDS_STILL_MS, OWN_STOPS_REMEMBERED_MS, PauseView,
    clock_correction_given_up_line, clock_hold_line, clock_hold_released_line,
};

#[derive(Debug, Clone, Copy)]
struct SpentBudget {
    lead: f64,
    started_ms: u64,
    done_ms: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ClockSync {
    event: Option<EventId>,
    next_seq: u32,
    last_sent_ms: Option<u64>,
    was_stopped: bool,
    last_heard: Option<(u64, u64)>,
    offset: ClockOffset,
    budget_ms: u64,
    budget_lead: f64,
    hold_started_ms: u64,
    own_stops: VecDeque<(u64, u64)>,
    last_edge_ms: Option<u64>,
    was_blocked: bool,
    last_step_ms: u64,
    blocked_last_tick: bool,
    correcting_last_tick: bool,
    given_up: bool,
    running_anchor: Option<(u64, i32)>,
    own_frame_anchor: Option<(u64, i32)>,
    own_frame_stands_still: bool,
    recent_leads: VecDeque<f64>,
    armed: bool,
    spent: Option<SpentBudget>,
    budgets_that_did_not_shrink_the_lead: u32,
}

impl ClockSync {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Runs one tick; true while this copy holds its clock to let the partner catch up.
    pub fn step(
        &mut self,
        view: &PauseView,
        partner_holds: bool,
        had_a_pause: bool,
        step: &mut EventStep,
    ) -> bool {
        let Some(event) = view.event else {
            self.reset();
            return false;
        };
        if self.event != Some(event) {
            self.reset();
            self.event = Some(event);
            self.was_stopped = view.own_clock_stopped;
            self.last_step_ms = view.now_ms;
        }
        let tick_gap_ms = view
            .now_ms
            .saturating_sub(self.last_step_ms)
            .min(MOST_TICK_GAP_TRUSTED_MS);
        self.last_step_ms = view.now_ms;
        let blocked = view.local_open || view.skipping || partner_holds;
        if blocked != self.was_blocked || !view.heard.is_empty() {
            self.last_edge_ms = Some(view.now_ms);
            self.armed = true;
        }
        self.was_blocked = blocked;
        self.watch_the_own_frame(view);
        if view.local_open && !partner_holds {
            self.own_stops.push_back((view.now_ms, tick_gap_ms));
        }
        while self
            .own_stops
            .front()
            .is_some_and(|&(at_ms, _)| view.now_ms.saturating_sub(at_ms) > OWN_STOPS_REMEMBERED_MS)
        {
            self.own_stops.pop_front();
        }
        self.spend(tick_gap_ms, blocked);
        for note in view.clocks_heard.iter().filter(|note| note.id == event) {
            self.hear(note, view, had_a_pause, step);
        }
        if view.skipping || !had_a_pause {
            self.budget_ms = 0;
        }
        let was_correcting = self.correcting_last_tick;
        if self.budget_ms > 0 && self.budget_ms <= tick_gap_ms / 2 {
            self.finish_the_budget(view);
        }
        let correcting = self.budget_ms > 0 && !blocked && !self.own_frame_stands_still;
        if correcting && !was_correcting {
            self.hold_started_ms = view.now_ms;
        }
        if was_correcting && self.budget_ms == 0 {
            step.logs.push(clock_hold_released_line());
        }
        self.correcting_last_tick = correcting;
        self.blocked_last_tick = blocked;
        if view.own_clock_stopped != self.was_stopped {
            self.send_now(event, view, step);
        }
        self.was_stopped = view.own_clock_stopped;
        self.send_if_due(event, view, step);
        correcting
    }

    fn watch_the_own_frame(&mut self, view: &PauseView) {
        let Some(frame) = view.own_frame.filter(|_| !view.own_clock_stopped) else {
            self.own_frame_anchor = None;
            self.own_frame_stands_still = false;
            return;
        };
        let (since_ms, _) = match self.own_frame_anchor {
            Some((since_ms, anchored)) if anchored == frame => (since_ms, anchored),
            _ => (view.now_ms, frame),
        };
        self.own_frame_anchor = Some((since_ms, frame));
        self.own_frame_stands_still =
            view.now_ms.saturating_sub(since_ms) >= OWN_FRAME_STANDS_STILL_MS;
    }

    fn spend(&mut self, tick_gap_ms: u64, blocked: bool) {
        if !self.correcting_last_tick || blocked || self.blocked_last_tick {
            return;
        }
        self.budget_ms = self.budget_ms.saturating_sub(tick_gap_ms);
    }

    fn finish_the_budget(&mut self, view: &PauseView) {
        self.budget_ms = 0;
        self.spent = Some(SpentBudget {
            lead: self.budget_lead,
            started_ms: self.hold_started_ms,
            done_ms: i64::try_from(view.now_ms).unwrap_or(i64::MAX),
        });
    }

    fn hear(
        &mut self,
        note: &EventClockNote,
        view: &PauseView,
        had_a_pause: bool,
        step: &mut EventStep,
    ) {
        self.offset.learn(view.now_ms, note);
        self.last_heard = Some((note.sent_ms, view.now_ms));
        let lead = self.lead_of(note, view);
        let ahead_and_correcting = had_a_pause
            && !view.skipping
            && !self.own_frame_stands_still
            && lead.is_some_and(|lead| lead > f64::from(CLOCK_AHEAD_FRAMES_BEFORE_HOLDING));
        if self.partner_frame_is_frozen(note, ahead_and_correcting) && !self.given_up {
            self.give_up(note.id, "the partner's frame does not advance", step);
        }
        let Some(lead) = lead.filter(|_| !self.given_up) else {
            return;
        };
        self.check_the_last_budget(note, lead, step);
        if self.given_up || !had_a_pause || view.skipping || self.own_frame_stands_still {
            return;
        }
        self.recent_leads.push_back(lead);
        if self.recent_leads.len() > NOTES_A_LEAD_MUST_PERSIST_OVER {
            self.recent_leads.pop_front();
        }
        let lead = if self.recent_leads.len() < NOTES_A_LEAD_MUST_PERSIST_OVER {
            return;
        } else {
            self.recent_leads.iter().copied().fold(f64::MAX, f64::min)
        };
        let holding = self.budget_ms > 0;
        let limit = if holding {
            CLOCK_AHEAD_FRAMES_WHERE_A_HOLD_ENDS
        } else {
            CLOCK_AHEAD_FRAMES_BEFORE_HOLDING
        };
        if !self.armed {
            return;
        }
        if lead.round() <= f64::from(limit) {
            self.budget_ms = 0;
            let quiet_since_the_last_edge = self.last_edge_ms.is_none_or(|edge_ms| {
                view.now_ms.saturating_sub(edge_ms) >= CLOCK_QUIET_BEFORE_DISARMING_MS
            });
            if quiet_since_the_last_edge && !holding {
                self.armed = false;
            }
            return;
        }
        let frames = lead.round().min(f64::from(MOST_CLOCK_HOLD_FRAMES));
        self.budget_ms = (frames * 1000.0 / CLOCK_FRAMES_PER_SECOND as f64) as u64;
        self.budget_lead = lead;
        if !holding {
            step.logs
                .push(clock_hold_line(note.id, lead.round() as i32, frames as i32));
        }
    }

    fn lead_of(&self, note: &EventClockNote, view: &PauseView) -> Option<f64> {
        let own_frame = view.own_frame?;
        let partner_ahead_ms = self.offset.partner_ahead_ms()?;
        let now = i64::try_from(view.now_ms).ok()?;
        let sent_here_ms = i64::try_from(note.sent_ms).ok()? - partner_ahead_ms;
        let age_ms = now - sent_here_ms;
        if age_ms > CLOCK_NOTE_TOO_OLD_TO_ACT_ON_MS || note.paused {
            return None;
        }
        let partner_frame_now =
            f64::from(note.frame) + age_ms.max(0) as f64 * CLOCK_FRAMES_PER_SECOND as f64 / 1000.0;
        let round_trip_ms = u64::try_from(self.offset.round_trip_ms()?).ok()?;
        let not_yet_mirrored_ms: u64 = self
            .own_stops
            .iter()
            .filter(|&&(at_ms, _)| view.now_ms.saturating_sub(at_ms) < round_trip_ms)
            .map(|&(_, gap_ms)| gap_ms)
            .sum();
        let not_yet_mirrored_frames =
            not_yet_mirrored_ms as f64 * CLOCK_FRAMES_PER_SECOND as f64 / 1000.0;
        Some(f64::from(own_frame) + not_yet_mirrored_frames - partner_frame_now)
    }

    fn check_the_last_budget(&mut self, note: &EventClockNote, lead: f64, step: &mut EventStep) {
        let Some(spent) = self.spent else {
            return;
        };
        let Some(partner_ahead_ms) = self.offset.partner_ahead_ms() else {
            return;
        };
        let sent_here_ms = i64::try_from(note.sent_ms).unwrap_or(i64::MAX) - partner_ahead_ms;
        if sent_here_ms <= spent.done_ms {
            return;
        }
        self.spent = None;
        let round_trip_ms = self.offset.round_trip_ms().unwrap_or(0);
        let an_edge_came_since = self.last_edge_ms.is_some_and(|edge_ms| {
            i64::try_from(edge_ms).is_ok_and(|edge| {
                edge + round_trip_ms + CLOCK_EDGE_FREE_MARGIN_MS
                    > i64::try_from(spent.started_ms).unwrap_or(i64::MAX)
            })
        });
        if an_edge_came_since {
            return;
        }
        let did_not_shrink =
            lead > f64::from(CLOCK_AHEAD_FRAMES_BEFORE_HOLDING) && lead >= spent.lead - 1.0;
        if did_not_shrink {
            self.budgets_that_did_not_shrink_the_lead += 1;
        } else {
            self.budgets_that_did_not_shrink_the_lead = 0;
        }
        if self.budgets_that_did_not_shrink_the_lead >= BUDGETS_THAT_MAY_FAIL_TO_SHRINK_THE_LEAD {
            self.give_up(
                note.id,
                "three holds in a row did not shrink the lead",
                step,
            );
        }
    }

    fn partner_frame_is_frozen(&mut self, note: &EventClockNote, counts: bool) -> bool {
        if note.paused || !counts {
            self.running_anchor = None;
            return false;
        }
        match self.running_anchor {
            Some((since_ms, frame)) if frame == note.frame => {
                note.sent_ms.saturating_sub(since_ms) >= FROZEN_PARTNER_FRAME_GIVE_UP_MS
            }
            _ => {
                self.running_anchor = Some((note.sent_ms, note.frame));
                false
            }
        }
    }

    fn give_up(&mut self, id: EventId, why: &str, step: &mut EventStep) {
        self.given_up = true;
        self.budget_ms = 0;
        step.logs.push(clock_correction_given_up_line(id, why));
    }

    fn send_if_due(&mut self, event: EventId, view: &PauseView, step: &mut EventStep) {
        let due = self
            .last_sent_ms
            .is_none_or(|sent| view.now_ms.saturating_sub(sent) >= EVENT_CLOCK_SEND_INTERVAL_MS);
        if due {
            self.send_now(event, view, step);
        }
    }

    fn send_now(&mut self, event: EventId, view: &PauseView, step: &mut EventStep) {
        let Some(frame) = view.own_frame else {
            return;
        };
        if self.last_sent_ms == Some(view.now_ms) {
            return;
        }
        self.next_seq += 1;
        self.last_sent_ms = Some(view.now_ms);
        let (echo_sent_ms, echo_held_ms) =
            self.last_heard.map_or((0, 0), |(sent_ms, heard_at_ms)| {
                (sent_ms, view.now_ms.saturating_sub(heard_at_ms))
            });
        step.sends.push(EventSend::Clock(EventClockNote {
            id: event,
            seq: self.next_seq,
            sent_ms: view.now_ms,
            frame,
            paused: view.own_clock_stopped,
            echo_sent_ms,
            echo_held_ms,
        }));
    }
}
