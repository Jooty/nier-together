use std::panic;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::CURRENT_PHASE_ID_VALUE;
use automata_game::event_follow::{
    EventAsk, EventCall, EventClockNote, EventId, EventProgress, EventReadings, EventSend,
    EventStep, event_pause_is_open, event_skip_is_being_taken, told_line,
};
use automata_game::guest_watches::WatchRole;
use automata_game::partner::BODY_STATE_OFFSET;
use automata_game::prologue_probes::{EventFrameClock, event_frame_line, guest_event_start_line};
use automata_game::travel::JumpRole;
use automata_proto::Message;
use kindred_hook::build_gate::VerifiedBuild;
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::event_follow_driver::attendance_reading::local_attendance;
use crate::event_follow_driver::shared_machine::{start_machine, with_machine};
use crate::event_follow_driver::skip_prompt_shown::set_skip_prompt;
use crate::game_calls::GameCalls;
use crate::game_hooks::{
    area_scene_hold_is_hooked, install_event_mirror, note_event_progress,
    note_event_started_by_data_id, run_event_call_as_ours, story_gate_is_armed,
};
use crate::guest_watches_driver::watch_role_now;
use crate::net::{
    current_session_mode, handle, local_in_play, local_story_place, partner_playing_event_of,
    partner_report_of, set_local_playing_event, set_local_unattended,
};
use crate::start_driver::{LinkReading, link_reading};
use crate::start_setting::GameSettings;

const PHASE_ID_NOT_READ: i32 = -99;

static CONTEXT: OnceLock<EventContext> = OnceLock::new();
static FRAME_CLOCK: Mutex<EventFrameClock> = Mutex::new(EventFrameClock::new());

const NO_CLOCK_SENDER_YET: u16 = 0;

static CLOCK_SENDER_SLOT_PLUS_ONE: AtomicU16 = AtomicU16::new(NO_CLOCK_SENDER_YET);

#[derive(Debug, Clone, Copy)]
struct EventContext {
    calls: GameCalls,
    skip_vote: bool,
}

#[derive(Debug, Default)]
struct HeardFromThePartner {
    started: Vec<EventId>,
    ended: Vec<(EventId, bool)>,
    asks: Vec<EventAsk>,
    skip_asks: Vec<EventId>,
    pauses: Vec<(EventId, bool)>,
    clocks: Vec<EventClockNote>,
}

pub fn install(build: VerifiedBuild, settings: &GameSettings) {
    if !settings.events_together {
        log_line("event: events_together is off, events are not mirrored");
        return;
    }
    let Some(variant) = automata_game::build::variant_of_image_size(build.size_of_image()) else {
        return;
    };
    let calls = GameCalls::new(build, variant);
    if !install_event_mirror(calls) {
        log_line("event: the event mirror is not fully hooked, events are not mirrored");
        return;
    }
    start_machine(
        settings.events_started_for_the_partner,
        settings.skip_vote,
        settings.event_pause_together,
    );
    let _ = CONTEXT.set(EventContext {
        calls,
        skip_vote: settings.skip_vote,
    });
    log_line(if settings.events_started_for_the_partner {
        "event: events together is on, the host's story events reach the guest and the guest's wait for the host's; events are started for the partner by their DataId"
    } else {
        "event: events together is on, the host's story events reach the guest and the guest's wait for the host's; starts for the partner by DataId are off"
    });
    log_line(if settings.event_pause_together {
        "event: event pause together is on, either player's event pause stops the cutscene clock on both copies"
    } else {
        "event: event pause together is off, an event pause stays this copy's own"
    });
    log_line(if settings.skip_vote {
        "event: skip vote is on, a cutscene skip runs once both players asked; an unattended copy counts as asking"
    } else {
        "event: skip vote is off, either player's skip skips for both"
    });
}

pub fn tick() {
    let Some(context) = CONTEXT.get() else {
        return;
    };
    let _ = panic::catch_unwind(|| context.step_the_machine());
}

impl EventContext {
    fn step_the_machine(&self) {
        let armed = story_gate_is_armed();
        let link = link_reading();
        if !(armed && link.partner_present) {
            CLOCK_SENDER_SLOT_PLUS_ONE.store(NO_CLOCK_SENDER_YET, Ordering::Relaxed);
        }
        let heard = hear_the_partner(armed);
        let partner_playing =
            handle().and_then(|net| net.update(|shared| partner_playing_event_of(shared)));
        let partner_report =
            handle().and_then(|net| net.update(|shared| partner_report_of(shared)));
        let local_unattended = self
            .skip_vote
            .then(|| local_attendance(&self.calls))
            .flatten();
        set_local_unattended(local_unattended.is_some());
        let pause_state = self.calls.pause_state();
        let slots = self.calls.event_slots();
        let progress = self.calls.event_progress(&slots);
        self.log_the_probes(&link, progress.as_ref(), pause_state);
        let readings = EventReadings {
            now_ms: net_clock_ms(),
            role: link.role,
            partner_present: armed && link.partner_present,
            local_in_play: local_in_play(),
            partner_in_play: link.partner.in_play,
            current_phase_id: self
                .calls
                .read_i32(CURRENT_PHASE_ID_VALUE)
                .unwrap_or(PHASE_ID_NOT_READ),
            current_place: local_story_place(),
            partner_place: link.partner_place,
            partner_playing,
            slots,
            event_flags_say_playing: self.calls.event_flags_say_playing(),
            started_heard: heard.started,
            ended_heard: heard.ended,
            asks: heard.asks,
            partner_report,
            local_unattended,
            skip_asks_heard: heard.skip_asks,
            local_event_pause_open: event_pause_is_open(pause_state, self.calls.pause_step()),
            local_event_skip_taking: event_skip_is_being_taken(pause_state),
            clocks_heard: heard.clocks,
            pauses_heard: heard.pauses,
            progress,
        };
        let watches = watch_role_now() == WatchRole::Watches;
        let free_roam_area_starts_held =
            (!current_session_mode().story_rules_apply()).then(area_scene_hold_is_hooked);
        let Some(step) = with_machine(|machine| {
            machine.set_this_copy_watches(watches);
            machine.set_free_roam_area_starts_held(free_roam_area_starts_held);
            machine.step(&readings)
        }) else {
            return;
        };
        set_local_playing_event(step.playing_mirrored_event);
        set_skip_prompt(step.skip_prompt);
        self.act_on(step);
    }

    fn act_on(&self, step: EventStep) {
        for line in &step.logs {
            log_line(line);
        }
        if let Some(net) = handle() {
            for send in step.sends {
                let message = match send {
                    EventSend::Started(id) => {
                        log_line(&told_line(id, None));
                        Message::EventStarted { id }
                    }
                    EventSend::Ended { id, skipped } => {
                        log_line(&told_line(id, Some(skipped)));
                        Message::EventEnded { id, skipped }
                    }
                    EventSend::Ask(ask) => Message::EventAsk(ask),
                    EventSend::SkipAsk(id) => Message::SkipAsk { id },
                    EventSend::Pause { id, paused } => Message::EventPause { id, paused },
                    EventSend::Clock(note) => Message::EventClock(note),
                };
                net.send_relayed(message);
            }
        }
        for call in step.calls {
            run_event_call_as_ours(|| self.make(call));
        }
    }

    fn make(&self, call: EventCall) {
        match call {
            EventCall::ReleaseHeldPlay(id) => self.release_held_play(id),
            EventCall::Load(id) => self.calls.load_event(id),
            EventCall::Play(id) => {
                self.log_a_guest_start(id);
                self.calls.play_event(id);
            }
            EventCall::Release(id) => self.calls.release_event(id),
            EventCall::PauseClock => self.calls.set_event_clock_paused(true),
            EventCall::ResumeClock => self.calls.set_event_clock_paused(false),
            EventCall::Skip => {
                if !self.calls.skip_playing_events() {
                    log_line("event: a skip was due but no event plays here, nothing skipped");
                }
            }
        }
    }

    fn log_the_probes(
        &self,
        link: &LinkReading,
        progress: Option<&EventProgress>,
        pause_word: Option<i32>,
    ) {
        let now_ms = net_clock_ms();
        note_event_progress(progress.copied(), now_ms);
        let frame_line_due = link.role == JumpRole::Guest
            && FRAME_CLOCK
                .lock()
                .is_ok_and(|mut clock| clock.due(now_ms, progress));
        if let Some(progress) = progress.filter(|_| frame_line_due) {
            let hero = self.calls.current_hero();
            let hero_state = (hero != 0)
                .then(|| {
                    self.calls
                        .read_i32_at(self.calls.body_field(hero, BODY_STATE_OFFSET))
                        .ok()
                })
                .flatten();
            log_line(&event_frame_line(progress, pause_word, hero_state, now_ms));
        }
    }

    fn log_a_guest_start(&self, id: EventId) {
        if link_reading().role == JumpRole::Guest {
            let now_ms = net_clock_ms();
            let own_action = note_event_started_by_data_id(id, now_ms);
            log_line(&guest_event_start_line(id, own_action, now_ms));
        }
    }

    fn release_held_play(&self, id: EventId) {
        // A slot the script let go of is not brought back: the call would load the event anew.
        if self.calls.event_slots().iter().any(|slot| slot.id == id) {
            self.calls.play_event(id);
        } else {
            log_line(&format!(
                "event: {} was released but its slot is gone, nothing is played",
                id.describe()
            ));
        }
    }
}

fn is_the_one_clock_sender(slot: u8) -> bool {
    let wanted = u16::from(slot) + 1;
    match CLOCK_SENDER_SLOT_PLUS_ONE.compare_exchange(
        NO_CLOCK_SENDER_YET,
        wanted,
        Ordering::Relaxed,
        Ordering::Relaxed,
    ) {
        Ok(_) => true,
        Err(current) => current == wanted,
    }
}

fn hear_the_partner(armed: bool) -> HeardFromThePartner {
    let Some(net) = handle() else {
        return HeardFromThePartner::default();
    };
    let messages = net.take_relayed_from(|message| {
        matches!(
            message,
            Message::EventStarted { .. }
                | Message::EventEnded { .. }
                | Message::EventAsk(_)
                | Message::SkipAsk { .. }
                | Message::EventPause { .. }
                | Message::EventClock(_)
        )
    });
    let mut heard = HeardFromThePartner::default();
    if !armed {
        for (_, message) in &messages {
            if let Message::EventPause { id, paused } = message {
                log_line(&format!(
                    "event: the partner's event pause ({paused}) for {} was heard while the story gate is not armed and is dropped, no pause is held here",
                    id.describe()
                ));
            }
        }
        return heard;
    }
    for (from, message) in messages {
        match message {
            Message::EventStarted { id } => heard.started.push(id),
            Message::EventEnded { id, skipped } => heard.ended.push((id, skipped)),
            Message::EventAsk(ask) => heard.asks.push(ask),
            Message::SkipAsk { id } => heard.skip_asks.push(id),
            Message::EventPause { id, paused } => heard.pauses.push((id, paused)),
            Message::EventClock(note) if is_the_one_clock_sender(from) => heard.clocks.push(note),
            _ => {}
        }
    }
    heard
}
