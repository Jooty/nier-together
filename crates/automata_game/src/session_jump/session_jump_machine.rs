use crate::character::Character;
use crate::event_follow::{EventId, EventSlot};
use crate::session_jump::SessionJumpOrigin;
use crate::start::{
    ARRIVAL_LIMIT_MS, ArrivalReadings, ChapterRecord, OPENING_MISSION_PHASE_ID,
    PHASE_START_RETRY_LIMIT_MS, POLL_LOG_INTERVAL_MS, PhaseStartCall, RUNNING_SCENE_STATE,
    StartPlan, build_plan, has_arrived,
};
use crate::story_follow::{RequestReadiness, StoryRequest};
use crate::story_jump::{Landing, StoryJump, SubPhaseTarget};

const OPENING_EVENT_WAIT_MS: u64 = 3_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionJumpCharacters {
    pub hero: Character,
    pub partner: Character,
    pub route_lead: Character,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum SessionJumpState {
    #[default]
    Idle,
    PlanReady(Box<StartPlan>),
    PhaseStarting {
        call: PhaseStartCall,
        since_ms: u64,
    },
    Arriving {
        phase_id: i32,
        phase_name: String,
        since_ms: u64,
        scene_left: bool,
    },
    SubPhase {
        target: SubPhaseTarget,
        since_ms: u64,
        asked: bool,
    },
    OpeningEventWatch {
        event: EventId,
        since_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionJumpAction {
    Nothing,
    RunPlan(Box<StartPlan>),
    TryPhaseStart(PhaseStartCall),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubPhaseAction {
    Nothing,
    Request(StoryRequest),
    PlayEvent(EventId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubPhaseStep {
    pub action: SubPhaseAction,
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionJumpStep {
    pub action: SessionJumpAction,
    pub logs: Vec<String>,
    pub landed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SessionJumpMachine {
    state: SessionJumpState,
    number: u32,
    then_sub_phase: Option<SubPhaseTarget>,
    last_poll_log_ms: Option<u64>,
}

impl SessionJumpMachine {
    pub fn is_active(&self) -> bool {
        self.state != SessionJumpState::Idle
    }

    pub fn wants_arrival_readings(&self) -> bool {
        matches!(self.state, SessionJumpState::Arriving { .. })
    }

    pub fn wants_sub_phase_readings(&self) -> bool {
        matches!(
            self.state,
            SessionJumpState::SubPhase { .. } | SessionJumpState::OpeningEventWatch { .. }
        )
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn begin(
        &mut self,
        record: &ChapterRecord,
        characters: SessionJumpCharacters,
        origin: SessionJumpOrigin,
        stop: Option<StoryJump>,
    ) -> Vec<String> {
        if self.is_active() {
            return vec![format!(
                "session jump: not begun, jump #{} is still under way",
                self.number
            )];
        }
        self.number += 1;
        let plan = build_plan(
            record,
            characters.hero,
            characters.partner,
            characters.route_lead,
        );
        // Only the host asks for the sub-phase: the guest follows it as the host's story move.
        self.then_sub_phase = stop
            .filter(|_| origin == SessionJumpOrigin::ThisPlayer)
            .and_then(|stop| match stop.landing {
                Landing::SubPhaseAfterRecord { sub_phase, .. } => Some(sub_phase),
                Landing::NewGame | Landing::ChapterRecord(_) | Landing::NotReady(_) => None,
            });
        let stop_text = stop.map_or_else(
            || "following the host's jump".to_owned(),
            |stop| format!("stop {} {}", stop.id, stop.name),
        );
        let line = format!(
            "session jump #{}: begins ({}), {stop_text}, phase {:#X} {}, chapter filter {}, hero {:?}, partner {:?}, route lead {:?}, then sub-phase {}; no restore point is made, a defeat restores the earlier one",
            self.number,
            origin.label(),
            plan.phase_start.phase_id,
            plan.phase_start.phase_name,
            plan.phase_start.chapter_filter,
            characters.hero,
            characters.partner,
            characters.route_lead,
            self.then_sub_phase.map_or("none", |target| target.name)
        );
        self.set_state(SessionJumpState::PlanReady(Box::new(plan)));
        vec![line]
    }

    pub fn step(&mut self, now_ms: u64, arrival: Option<&ArrivalReadings>) -> SessionJumpStep {
        let mut logs = Vec::new();
        let mut landed = false;
        let action = match self.state.clone() {
            SessionJumpState::Idle => SessionJumpAction::Nothing,
            SessionJumpState::PlanReady(plan) => {
                self.set_state(SessionJumpState::PhaseStarting {
                    call: plan.phase_start.clone(),
                    since_ms: now_ms,
                });
                SessionJumpAction::RunPlan(plan)
            }
            SessionJumpState::PhaseStarting { call, since_ms } => {
                if now_ms.saturating_sub(since_ms) > PHASE_START_RETRY_LIMIT_MS {
                    self.abandon(
                        "the phase start kept returning 0 for 20 s (the story host never became ready)",
                        &mut logs,
                    );
                    SessionJumpAction::Nothing
                } else {
                    SessionJumpAction::TryPhaseStart(call)
                }
            }
            SessionJumpState::Arriving {
                phase_id,
                phase_name,
                since_ms,
                scene_left,
            } => {
                if let Some(arrival) = arrival {
                    landed = self.step_arriving(
                        now_ms,
                        (phase_id, &phase_name, since_ms, scene_left),
                        arrival,
                        &mut logs,
                    );
                }
                SessionJumpAction::Nothing
            }
            SessionJumpState::SubPhase { .. } | SessionJumpState::OpeningEventWatch { .. } => {
                SessionJumpAction::Nothing
            }
        };
        SessionJumpStep {
            action,
            logs,
            landed,
        }
    }

    pub fn step_sub_phase(
        &mut self,
        now_ms: u64,
        readiness: &RequestReadiness,
        event_slots: Option<&[EventSlot]>,
    ) -> SubPhaseStep {
        let mut logs = Vec::new();
        let action = match self.state.clone() {
            SessionJumpState::SubPhase {
                target,
                since_ms,
                asked: false,
            } => {
                if readiness.can_take_a_request() {
                    logs.push(format!(
                        "session jump #{}: asking the game for sub-phase {}",
                        self.number, target.name
                    ));
                    self.set_state(SessionJumpState::SubPhase {
                        target,
                        since_ms: now_ms,
                        asked: true,
                    });
                    SubPhaseAction::Request(StoryRequest::SubPhase {
                        id: i32::from(OPENING_MISSION_PHASE_ID),
                        name: target.name.to_owned(),
                    })
                } else {
                    self.abandon_sub_phase_when_late(now_ms, since_ms, target, false, &mut logs);
                    SubPhaseAction::Nothing
                }
            }
            SessionJumpState::SubPhase {
                target,
                since_ms,
                asked: true,
            } => {
                if readiness.current_name.as_deref() == Some(target.name) {
                    logs.push(format!(
                        "session jump #{}: sub-phase {} is current",
                        self.number, target.name
                    ));
                    match target.opening_event {
                        Some(event) => self.set_state(SessionJumpState::OpeningEventWatch {
                            event,
                            since_ms: now_ms,
                        }),
                        None => self.set_state(SessionJumpState::Idle),
                    }
                } else {
                    self.abandon_sub_phase_when_late(now_ms, since_ms, target, true, &mut logs);
                }
                SubPhaseAction::Nothing
            }
            SessionJumpState::OpeningEventWatch { event, since_ms } => {
                match event_slots.map(|slots| {
                    slots.iter().any(|slot| {
                        slot.is_playing() && slot.id.kind == event.kind && slot.id.id == event.id
                    })
                }) {
                    Some(true) => {
                        logs.push(format!(
                            "session jump #{}: the story script started the opening event {}",
                            self.number, event.id
                        ));
                        self.set_state(SessionJumpState::Idle);
                        SubPhaseAction::Nothing
                    }
                    Some(false) if now_ms.saturating_sub(since_ms) >= OPENING_EVENT_WAIT_MS => {
                        logs.push(format!(
                        "session jump #{}: no opening event {} played in {OPENING_EVENT_WAIT_MS} ms, starting it",
                        self.number, event.id
                    ));
                        self.set_state(SessionJumpState::Idle);
                        SubPhaseAction::PlayEvent(event)
                    }
                    Some(false) | None => SubPhaseAction::Nothing,
                }
            }
            SessionJumpState::Idle
            | SessionJumpState::PlanReady(_)
            | SessionJumpState::PhaseStarting { .. }
            | SessionJumpState::Arriving { .. } => SubPhaseAction::Nothing,
        };
        SubPhaseStep { action, logs }
    }

    pub fn phase_start_returned(&mut self, now_ms: u64, returned_nonzero: bool) -> Vec<String> {
        let SessionJumpState::PhaseStarting { call, .. } = self.state.clone() else {
            return Vec::new();
        };
        if !returned_nonzero {
            return Vec::new();
        }
        let line = format!(
            "session jump #{}: phase start accepted for phase {:#X} {}",
            self.number, call.phase_id, call.phase_name
        );
        self.set_state(SessionJumpState::Arriving {
            phase_id: call.phase_id,
            phase_name: call.phase_name,
            since_ms: now_ms,
            scene_left: false,
        });
        vec![line]
    }

    pub fn call_failed(&mut self, reason: &str) -> Vec<String> {
        let mut logs = Vec::new();
        self.abandon(reason, &mut logs);
        logs
    }

    fn step_arriving(
        &mut self,
        now_ms: u64,
        target: (i32, &str, u64, bool),
        arrival: &ArrivalReadings,
        logs: &mut Vec<String>,
    ) -> bool {
        let (phase_id, phase_name, since_ms, was_left) = target;
        // A jump into the phase already running shows only as the scene leaving its running state.
        let scene_left =
            was_left || arrival.scene_state != RUNNING_SCENE_STATE || arrival.phase_id != phase_id;
        if scene_left != was_left {
            logs.push(format!(
                "session jump #{}: the scene is changing ({})",
                self.number,
                arrival.describe()
            ));
            self.set_state(SessionJumpState::Arriving {
                phase_id,
                phase_name: phase_name.to_owned(),
                since_ms,
                scene_left,
            });
        }
        if scene_left && has_arrived(arrival, phase_id) {
            if arrival.player_held_by.is_some() {
                self.poll_log(
                    now_ms,
                    format!(
                        "session jump #{}: reached phase {phase_id:#X}, waiting until the player is free: {}",
                        self.number,
                        arrival.describe()
                    ),
                    logs,
                );
                return false;
            }
            logs.push(format!(
                "session jump #{}: landed in phase {phase_id:#X} {phase_name}, the player is free",
                self.number
            ));
            match self.then_sub_phase.take() {
                Some(target) => self.set_state(SessionJumpState::SubPhase {
                    target,
                    since_ms: now_ms,
                    asked: false,
                }),
                None => self.set_state(SessionJumpState::Idle),
            }
            return true;
        }
        if now_ms.saturating_sub(since_ms) > ARRIVAL_LIMIT_MS {
            self.abandon(
                &format!(
                    "phase {phase_id:#X} was not reached after 300 s ({})",
                    arrival.describe()
                ),
                logs,
            );
            return false;
        }
        self.poll_log(
            now_ms,
            format!(
                "session jump #{}: waiting to land in phase {phase_id:#X}: {}",
                self.number,
                arrival.describe()
            ),
            logs,
        );
        false
    }

    fn abandon_sub_phase_when_late(
        &mut self,
        now_ms: u64,
        since_ms: u64,
        target: SubPhaseTarget,
        asked: bool,
        logs: &mut Vec<String>,
    ) {
        if now_ms.saturating_sub(since_ms) > PHASE_START_RETRY_LIMIT_MS {
            let waited_for = if asked { "the request" } else { "the landing" };
            self.abandon(
                &format!(
                    "sub-phase {} was not current {PHASE_START_RETRY_LIMIT_MS} ms after {waited_for}",
                    target.name
                ),
                logs,
            );
        }
    }

    fn abandon(&mut self, reason: &str, logs: &mut Vec<String>) {
        self.then_sub_phase = None;
        logs.push(format!(
            "session jump #{}: abandoned, {reason}",
            self.number
        ));
        self.set_state(SessionJumpState::Idle);
    }

    fn set_state(&mut self, state: SessionJumpState) {
        self.state = state;
        self.last_poll_log_ms = None;
    }

    fn poll_log(&mut self, now_ms: u64, line: String, logs: &mut Vec<String>) {
        let due = self
            .last_poll_log_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= POLL_LOG_INTERVAL_MS);
        if due {
            self.last_poll_log_ms = Some(now_ms);
            logs.push(line);
        }
    }
}
