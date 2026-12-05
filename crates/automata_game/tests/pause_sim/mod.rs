use automata_game::event_follow::{
    EventCall, EventClockNote, EventId, EventMachine, EventProgress, EventReadings, EventSend,
};
use automata_game::load_gate::StoryPlace;
use automata_game::travel::JumpRole;

pub const GAME_FRAMES_PER_SECOND: f64 = 60.0;
pub const MS_PER_GAME_FRAME: f64 = 1000.0 / GAME_FRAMES_PER_SECOND;
pub const CORRECTION_LOG_TEXT: &str = "to match the partner";
pub const GAVE_UP_LOG_TEXT: &str = "correction is given up";
const EVENT_LAST_FRAME: i32 = i32::MAX / 2;
const FRAMES_A_PRESS_CANNOT_BE_REOPENED_AFTER_CLOSING: u32 = 2;

pub const DEFAULT_CLOCK_BASES_MS: [u64; 2] = [1_000_000, 1_300_000];
pub const HOST_NINETY_SECONDS_AHEAD_CLOCK_BASES_MS: [u64; 2] = [1_090_000, 1_000_000];
const SKIP_STATE: i32 = 6;

pub fn the_event() -> EventId {
    EventId {
        kind: 0,
        id: 1,
        sub: -1,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Press {
    pub from_ms: u64,
    pub to_ms: u64,
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn between(&mut self, low: u64, high: u64) -> u64 {
        low + self.next() % (high - low + 1)
    }
}

pub fn random_script(rng: &mut Rng, presses: usize, start_ms: u64) -> Vec<Press> {
    let mut at_ms = start_ms;
    let mut script = Vec::new();
    for _ in 0..presses {
        at_ms += rng.between(20, 600);
        let to_ms = at_ms + rng.between(20, 600);
        script.push(Press {
            from_ms: at_ms,
            to_ms,
        });
        at_ms = to_ms;
    }
    script
}

pub fn last_close_ms(scripts: &[&[Press]]) -> u64 {
    scripts
        .iter()
        .filter_map(|script| script.last().map(|press| press.to_ms))
        .max()
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    Pause(EventId, bool),
    Clock(EventClockNote),
}

#[derive(Default)]
struct Link {
    in_flight: Vec<(u64, Wire)>,
    last_delivery_ms: u64,
}

pub struct GameCopy {
    pub frame: f64,
    pub clock_paused: bool,
    state: i32,
    step: i32,
    bit_0x800: bool,
    cooldown_frames: u32,
    next_game_frame_ms: f64,
    script: Vec<Press>,
    guard_fail_percent: u64,
    pub last_pause_open_ms: u64,
    machine: EventMachine,
    tick_offset_ms: u64,
    clock_base_ms: u64,
    skip: Option<Press>,
    frozen_from_ms: Option<u64>,
    stand_still: Option<Press>,
    frame_jump: Option<(u64, f64)>,
    pub calls: Vec<(u64, EventCall)>,
    pub correction_holds: Vec<u64>,
    pub hold_lines: Vec<(u64, String)>,
    pub clock_sends: usize,
    pub pause_sends: usize,
}

impl GameCopy {
    fn new(
        script: Vec<Press>,
        tick_offset_ms: u64,
        clock_base_ms: u64,
        start_frame: f64,
        guard_fail_percent: u64,
    ) -> Self {
        let mut machine = EventMachine::new(true).with_event_pause(true);
        machine.step(&base_readings(clock_base_ms));
        machine.on_play_request(the_event(), clock_base_ms + 10);
        machine.on_start(the_event(), clock_base_ms + 20);
        machine.step(&base_readings(clock_base_ms + 30));
        Self {
            frame: start_frame,
            clock_paused: false,
            state: 1,
            step: 0,
            bit_0x800: false,
            cooldown_frames: 0,
            next_game_frame_ms: 0.0,
            script,
            guard_fail_percent,
            last_pause_open_ms: 0,
            machine,
            tick_offset_ms,
            clock_base_ms,
            skip: None,
            frozen_from_ms: None,
            stand_still: None,
            frame_jump: None,
            calls: Vec::new(),
            correction_holds: Vec::new(),
            hold_lines: Vec::new(),
            clock_sends: 0,
            pause_sends: 0,
        }
    }

    pub fn pause_is_open(&self) -> bool {
        self.state == 4 && self.step >= 1
    }

    fn wants_open(&self, now_ms: u64) -> bool {
        self.script
            .iter()
            .any(|press| press.from_ms <= now_ms && now_ms < press.to_ms)
    }

    fn run_game_frame(&mut self, now_ms: u64, rng: &mut Rng) {
        if self.run_skip_frame(now_ms) {
            return;
        }
        let wants_open = self.wants_open(now_ms);
        self.cooldown_frames = self.cooldown_frames.saturating_sub(1);
        match (self.state, self.step) {
            (1, _) if wants_open && self.cooldown_frames == 0 => {
                self.state = 4;
                self.step = 0;
            }
            (4, 0) => {
                if rng.between(1, 100) <= self.guard_fail_percent {
                    self.state = 1;
                    self.cooldown_frames = FRAMES_A_PRESS_CANNOT_BE_REOPENED_AFTER_CLOSING;
                } else {
                    if self.clock_paused {
                        self.bit_0x800 = true;
                    } else {
                        self.clock_paused = true;
                    }
                    self.step = 1;
                }
            }
            (4, 1) if !wants_open => self.step = 2,
            (4, 2) => {
                if !self.bit_0x800 {
                    self.clock_paused = false;
                }
                self.bit_0x800 = false;
                self.state = 8;
                self.step = 0;
            }
            (8, _) => {
                self.state = 1;
                self.cooldown_frames = FRAMES_A_PRESS_CANNOT_BE_REOPENED_AFTER_CLOSING;
            }
            _ => {}
        }
    }

    fn run_skip_frame(&mut self, now_ms: u64) -> bool {
        let Some(skip) = self.skip else {
            return false;
        };
        if self.state == SKIP_STATE {
            if now_ms >= skip.to_ms {
                self.clock_paused = false;
                self.state = 1;
                self.skip = None;
            }
            return true;
        }
        if self.state == 1 && now_ms >= skip.from_ms {
            self.state = SKIP_STATE;
            self.clock_paused = true;
            return true;
        }
        false
    }

    pub fn skip_is_taking(&self) -> bool {
        self.state == SKIP_STATE
    }

    fn advance_one_ms(&mut self, now_ms: u64, rng: &mut Rng) {
        let frozen = self.frozen_from_ms.is_some_and(|from_ms| now_ms >= from_ms)
            || self
                .stand_still
                .is_some_and(|still| still.from_ms <= now_ms && now_ms < still.to_ms);
        if let Some((at_ms, frames)) = self.frame_jump
            && at_ms == now_ms
        {
            self.frame += frames;
        }
        if !self.clock_paused && !frozen {
            self.frame += GAME_FRAMES_PER_SECOND / 1000.0;
        }
        while self.next_game_frame_ms <= now_ms as f64 {
            self.next_game_frame_ms += MS_PER_GAME_FRAME;
            self.run_game_frame(now_ms, rng);
        }
        if self.pause_is_open() || self.state == 4 {
            self.last_pause_open_ms = now_ms;
        }
    }
}

fn base_readings(now_ms: u64) -> EventReadings {
    EventReadings {
        now_ms,
        role: JumpRole::Host,
        partner_present: true,
        local_in_play: true,
        partner_in_play: true,
        current_phase_id: 0x100,
        current_place: StoryPlace::new(0x100, "A"),
        partner_place: StoryPlace::new(0x100, "A"),
        partner_playing: None,
        slots: Vec::new(),
        event_flags_say_playing: true,
        started_heard: Vec::new(),
        ended_heard: Vec::new(),
        asks: Vec::new(),
        partner_report: None,
        local_unattended: None,
        skip_asks_heard: Vec::new(),
        local_event_pause_open: false,
        local_event_skip_taking: false,
        clocks_heard: Vec::new(),
        pauses_heard: Vec::new(),
        progress: None,
    }
}

#[derive(Debug, Clone)]
pub struct SimConfig {
    pub host_script: Vec<Press>,
    pub guest_script: Vec<Press>,
    pub latency_ms: [u64; 2],
    pub jitter_ms: u64,
    pub tick_ms: [u64; 2],
    pub clock_bases_ms: [u64; 2],
    pub guest_skip: Option<Press>,
    pub guest_frame_freezes_at_ms: Option<u64>,
    pub both_stand_still: Option<Press>,
    pub guest_frame_jump: Option<(u64, f64)>,
    pub guest_start_frame_offset: f64,
    pub guard_fail_percent: u64,
    pub seed: u64,
}

impl SimConfig {
    pub fn new(host_script: Vec<Press>, guest_script: Vec<Press>) -> Self {
        Self {
            host_script,
            guest_script,
            latency_ms: [30, 30],
            jitter_ms: 0,
            tick_ms: [16, 16],
            clock_bases_ms: DEFAULT_CLOCK_BASES_MS,
            guest_skip: None,
            guest_frame_freezes_at_ms: None,
            both_stand_still: None,
            guest_frame_jump: None,
            guest_start_frame_offset: 0.0,
            guard_fail_percent: 0,
            seed: 7,
        }
    }
}

pub struct Sim {
    pub now_ms: u64,
    pub copies: [GameCopy; 2],
    links: [Link; 2],
    unexplained_stop_ms: [u64; 2],
    config: SimConfig,
    rng: Rng,
}

impl Sim {
    pub fn new(config: SimConfig) -> Self {
        let mut host = GameCopy::new(
            config.host_script.clone(),
            0,
            config.clock_bases_ms[0],
            0.0,
            config.guard_fail_percent,
        );
        let mut guest = GameCopy::new(
            config.guest_script.clone(),
            config.tick_ms[1] / 2 + 1,
            config.clock_bases_ms[1],
            config.guest_start_frame_offset,
            config.guard_fail_percent,
        );
        guest.skip = config.guest_skip;
        guest.frozen_from_ms = config.guest_frame_freezes_at_ms;
        guest.frame_jump = config.guest_frame_jump;
        guest.stand_still = config.both_stand_still;
        host.stand_still = config.both_stand_still;
        Self {
            now_ms: 0,
            copies: [host, guest],
            links: [Link::default(), Link::default()],
            unexplained_stop_ms: [0, 0],
            rng: Rng::new(config.seed),
            config,
        }
    }

    pub fn run_to(&mut self, end_ms: u64) {
        while self.now_ms < end_ms {
            self.now_ms += 1;
            for index in 0..2 {
                let now_ms = self.now_ms;
                self.copies[index].advance_one_ms(now_ms, &mut self.rng);
            }
            for index in 0..2 {
                let offset = self.copies[index].tick_offset_ms;
                let tick_ms = self.config.tick_ms[index];
                if self.now_ms % tick_ms == offset % tick_ms {
                    self.tick(index);
                }
            }
            self.follow_unexplained_stops();
        }
    }

    pub fn drift_frames(&self) -> f64 {
        (self.copies[0].frame - self.copies[1].frame).abs()
    }

    pub fn a_clock_is_stuck(&self, longest_hold_ms: u64) -> bool {
        self.copies.iter().any(|copy| {
            copy.clock_paused
                && !self.any_pause_was_open_within(longest_hold_ms)
                && copy
                    .correction_holds
                    .last()
                    .is_none_or(|&at_ms| self.now_ms.saturating_sub(at_ms) > longest_hold_ms)
        })
    }

    pub fn any_pause_was_open_within(&self, window_ms: u64) -> bool {
        self.copies
            .iter()
            .any(|copy| self.now_ms.saturating_sub(copy.last_pause_open_ms) <= window_ms)
    }

    fn tick(&mut self, index: usize) {
        let now_ms = self.now_ms;
        let mut pauses_heard = Vec::new();
        let mut clocks_heard = Vec::new();
        let link = &mut self.links[index];
        link.in_flight.retain(|(at_ms, wire)| {
            if *at_ms > now_ms {
                return true;
            }
            match wire {
                Wire::Pause(id, paused) => pauses_heard.push((*id, *paused)),
                Wire::Clock(note) => clocks_heard.push(*note),
            }
            false
        });
        let copy = &mut self.copies[index];
        let readings = EventReadings {
            local_event_pause_open: copy.pause_is_open(),
            pauses_heard,
            clocks_heard,
            progress: Some(EventProgress {
                id: the_event(),
                frame: copy.frame as i32,
                last_frame: EVENT_LAST_FRAME,
                paused: copy.clock_paused,
            }),
            local_event_skip_taking: copy.skip_is_taking(),
            ..base_readings(copy.clock_base_ms + now_ms)
        };
        let step = copy.machine.step(&readings);
        for line in &step.logs {
            if line.contains(CORRECTION_LOG_TEXT) && line.contains("held") {
                copy.correction_holds.push(now_ms);
            }
            if line.contains("held event clock")
                || line.contains(CORRECTION_LOG_TEXT)
                || line.contains(GAVE_UP_LOG_TEXT)
            {
                copy.hold_lines.push((now_ms, line.clone()));
            }
        }
        let mut outgoing = Vec::new();
        for send in step.sends {
            match send {
                EventSend::Pause { id, paused } => {
                    copy.pause_sends += 1;
                    outgoing.push(Wire::Pause(id, paused));
                }
                EventSend::Clock(note) => {
                    copy.clock_sends += 1;
                    outgoing.push(Wire::Clock(note));
                }
                _ => {}
            }
        }
        for call in step.calls {
            copy.calls.push((now_ms, call));
            match call {
                EventCall::PauseClock => copy.clock_paused = true,
                EventCall::ResumeClock => copy.clock_paused = false,
                _ => {}
            }
        }
        for wire in outgoing {
            let delay =
                self.config.latency_ms[1 - index] + self.rng.between(0, self.config.jitter_ms);
            let other = &mut self.links[1 - index];
            let at_ms = (now_ms + delay).max(other.last_delivery_ms);
            other.last_delivery_ms = at_ms;
            other.in_flight.push((at_ms, wire));
        }
    }
}

impl Sim {
    pub fn longest_stop_no_pause_explains_ms(&self) -> u64 {
        self.unexplained_stop_ms.into_iter().max().unwrap_or(0)
    }

    fn follow_unexplained_stops(&mut self) {
        let slowest_latency_ms = self.config.latency_ms.into_iter().max().unwrap_or(0);
        let slowest_tick_ms = self.config.tick_ms.into_iter().max().unwrap_or(0);
        let window_ms = slowest_latency_ms + self.config.jitter_ms + 3 * slowest_tick_ms;
        let explained = self.any_pause_was_open_within(window_ms);
        for index in 0..2 {
            if self.copies[index].clock_paused && !explained {
                self.unexplained_stop_ms[index] += 1;
            } else {
                self.unexplained_stop_ms[index] = 0;
            }
        }
    }
}
