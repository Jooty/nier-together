use crate::pause_sim::{Press, Rng};
use automata_game::watch_pause::{
    HostStopHeard, HostWorldStop, PAUSE_STATE_IDLE, RequestGlance, WatchFreeze,
    WatchFreezeReadings, WorldStopTold,
};

pub const OWN_CLOSE_ANIMATION_MS: u64 = 400;
pub const GUEST_TICK_PHASE_MS: u64 = 7;
pub const HOST_STATE_EVERY_TICKS: u64 = 1;
pub const KIND_SYSTEM_MENU: i32 = 2;
pub const KIND_PLAIN_PAUSE: i32 = 3;
pub const KIND_EVENT_PAUSE: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub at_ms: u64,
    pub stopped: bool,
}

#[derive(Debug, Clone, Copy)]
struct Delivery {
    at_ms: u64,
    stop: HostWorldStop,
    is_state: bool,
}

pub struct FreezeConfig {
    pub host_script: Vec<Press>,
    pub guest_script: Vec<Press>,
    pub latency_ms: u64,
    pub jitter_ms: u64,
    pub tick_ms: [u64; 2],
    pub clock_bases_ms: [u64; 2],
    pub seed: u64,
    pub own_menu_kind: Option<i32>,
    pub not_watching_between_ms: Vec<(u64, u64)>,
}

impl FreezeConfig {
    pub fn new(host_script: Vec<Press>) -> Self {
        Self {
            host_script,
            guest_script: Vec::new(),
            latency_ms: 30,
            jitter_ms: 0,
            tick_ms: [16, 16],
            clock_bases_ms: [1_000_000, 1_300_000],
            seed: 11,
            own_menu_kind: None,
            not_watching_between_ms: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GuestGame {
    pub bit31: bool,
    pub clock_paused: bool,
    pub bit_0x800: bool,
    pub own_state: i32,
    own_closes_at_ms: Option<u64>,
}

impl GuestGame {
    fn new() -> Self {
        Self {
            bit31: false,
            clock_paused: false,
            bit_0x800: false,
            own_state: 1,
            own_closes_at_ms: None,
        }
    }

    pub fn own_menu_open(&self) -> bool {
        self.own_state != 1
    }

    fn open_own_menu(&mut self, kind: i32) {
        self.own_state = kind;
        self.own_closes_at_ms = None;
        self.bit31 = true;
        if kind == KIND_EVENT_PAUSE && self.clock_paused {
            self.bit_0x800 = true;
        } else {
            self.clock_paused = true;
        }
    }

    fn start_closing_the_own_menu(&mut self, now_ms: u64) {
        if self.own_menu_open() && self.own_closes_at_ms.is_none() {
            self.own_closes_at_ms = Some(now_ms + OWN_CLOSE_ANIMATION_MS);
        }
    }

    fn advance(&mut self, now_ms: u64) {
        let Some(closes_at) = self.own_closes_at_ms else {
            return;
        };
        if now_ms < closes_at {
            return;
        }
        self.bit31 = false;
        if !self.bit_0x800 {
            self.clock_paused = false;
        }
        self.bit_0x800 = false;
        self.own_state = 1;
        self.own_closes_at_ms = None;
    }
}

pub struct Readings {
    pub now_ms: u64,
    pub watches: bool,
    pub host_stop: Option<HostWorldStop>,
    pub host_state_age_ms: Option<u64>,
}

pub struct GuestRule {
    freeze: WatchFreeze,
}

impl GuestRule {
    fn new() -> Self {
        Self {
            freeze: WatchFreeze::default(),
        }
    }

    fn tick(&mut self, readings: &Readings, game: &mut GuestGame) -> bool {
        let step = self.freeze.step(&WatchFreezeReadings {
            now_ms: readings.now_ms,
            partner_is_linked: readings.watches,
            watches: readings.watches,
            host_stop: readings.host_stop,
            host_state_age_ms: readings.host_state_age_ms,
            a_cutscene_plays_here: false,
            event_pause_holds_the_clock: false,
            in_play: true,
            a_load_is_asked: false,
            request: RequestGlance::default(),
            own_pause_state: Some(if game.own_menu_open() {
                game.own_state
            } else {
                PAUSE_STATE_IDLE
            }),
            bit_is_set: game.bit31,
            clock_is_stopped: game.clock_paused,
        });
        if let Some(bit) = step.write_bit {
            game.bit31 = bit;
        }
        if let Some(stopped) = step.stop_clock {
            game.clock_paused = stopped;
        }
        self.freeze.is_frozen()
    }
}

pub struct FreezeOutcome {
    pub host_edges: Vec<Edge>,
    pub guest_edges: Vec<Edge>,
    pub host_stopped_ms: u64,
    pub guest_stopped_ms: u64,
    pub worst_settled_total_difference_ms: u64,
    pub guest: GuestGame,
    pub frozen_at_the_end: bool,
    pub host_stopped_by_ms: Vec<bool>,
    pub guest_bit_by_ms: Vec<bool>,
    pub guest_clock_by_ms: Vec<bool>,
    pub own_menu_by_ms: Vec<bool>,
}

fn host_stopped_at(script: &[Press], now_ms: u64) -> bool {
    script
        .iter()
        .any(|press| press.from_ms <= now_ms && now_ms < press.to_ms)
}

pub fn run_freeze(config: &FreezeConfig, run_until_ms: u64) -> FreezeOutcome {
    let mut rng = Rng::new(config.seed);
    let mut game = GuestGame::new();
    let mut rule = GuestRule::new();
    let mut link: Vec<Delivery> = Vec::new();
    let mut last_delivery_ms = 0;
    let mut host_sender = WorldStopTold::default();
    let mut guest_hears = HostStopHeard::default();
    let mut edges_waiting: Vec<HostWorldStop> = Vec::new();
    let mut host_state_heard_at_ms: Option<u64> = None;
    let mut host_running_since_ms: Option<u64> = None;
    let mut worst_settled_total_difference_ms: u64 = 0;
    let settle_ms = config.latency_ms + config.jitter_ms + config.tick_ms[0] + config.tick_ms[1];
    let mut host_edges = Vec::new();
    let mut guest_edges = Vec::new();
    let mut host_stopped_ms: u64 = 0;
    let mut guest_stopped_ms: u64 = 0;
    let mut host_world_stopped = false;
    let mut guest_was_stopped = false;
    let mut frozen = false;
    let mut host_stopped_by_ms = Vec::new();
    let mut guest_bit_by_ms = Vec::new();
    let mut guest_clock_by_ms = Vec::new();
    let mut own_menu_by_ms = Vec::new();
    let mut guest_press_open = vec![false; config.guest_script.len()];
    let mut guest_press_closed = vec![false; config.guest_script.len()];
    for now_ms in 0..run_until_ms {
        if now_ms > 0 && now_ms.is_multiple_of(config.tick_ms[0]) {
            let stopped = host_stopped_at(&config.host_script, now_ms);
            if stopped != host_world_stopped {
                host_edges.push(Edge {
                    at_ms: now_ms,
                    stopped,
                });
            }
            host_world_stopped = stopped;
            let jitter = rng.between(0, config.jitter_ms);
            let at_ms = (now_ms + config.latency_ms + jitter).max(last_delivery_ms);
            last_delivery_ms = at_ms;
            if let Some(told) = host_sender.step(true, stopped, now_ms + config.clock_bases_ms[0]) {
                link.push(Delivery {
                    at_ms,
                    stop: told,
                    is_state: false,
                });
            }
            if (now_ms / config.tick_ms[0]).is_multiple_of(HOST_STATE_EVERY_TICKS) {
                link.push(Delivery {
                    at_ms,
                    stop: HostWorldStop {
                        stopped,
                        total_ms: 0,
                    },
                    is_state: true,
                });
            }
        }
        let mut arrived = Vec::new();
        link.retain(|delivery| {
            let due = delivery.at_ms <= now_ms;
            if due {
                arrived.push(*delivery);
            }
            !due
        });
        for delivery in arrived {
            if delivery.is_state {
                host_state_heard_at_ms = Some(delivery.at_ms);
            } else {
                edges_waiting.push(delivery.stop);
            }
        }
        for (index, press) in config.guest_script.iter().enumerate() {
            if !guest_press_open[index] && now_ms >= press.from_ms && !game.own_menu_open() {
                guest_press_open[index] = true;
                let kind = config.own_menu_kind.unwrap_or(
                    [KIND_SYSTEM_MENU, KIND_PLAIN_PAUSE, KIND_EVENT_PAUSE]
                        [(rng.between(0, 2)) as usize],
                );
                game.open_own_menu(kind);
            }
            if guest_press_open[index] && !guest_press_closed[index] && now_ms >= press.to_ms {
                guest_press_closed[index] = true;
                game.start_closing_the_own_menu(now_ms);
            }
        }
        game.advance(now_ms);
        if now_ms >= GUEST_TICK_PHASE_MS
            && (now_ms - GUEST_TICK_PHASE_MS).is_multiple_of(config.tick_ms[1])
        {
            let watches = !config
                .not_watching_between_ms
                .iter()
                .any(|(from_ms, to_ms)| *from_ms <= now_ms && now_ms < *to_ms);
            let readings = Readings {
                now_ms: now_ms + config.clock_bases_ms[1],
                watches,
                host_stop: guest_hears.step(watches, &std::mem::take(&mut edges_waiting)),
                host_state_age_ms: host_state_heard_at_ms.map(|arrived_ms| now_ms - arrived_ms),
            };
            frozen = rule.tick(&readings, &mut game);
        }
        host_stopped_by_ms.push(host_world_stopped);
        guest_bit_by_ms.push(game.bit31);
        guest_clock_by_ms.push(game.clock_paused);
        own_menu_by_ms.push(game.own_menu_open());
        if host_world_stopped {
            host_stopped_ms += 1;
        }
        if game.bit31 {
            guest_stopped_ms += 1;
        }
        if host_world_stopped {
            host_running_since_ms = None;
        } else if host_running_since_ms.is_none() {
            host_running_since_ms = Some(now_ms);
        }
        if let Some(since_ms) = host_running_since_ms
            && now_ms - since_ms >= settle_ms
            && !game.own_menu_open()
        {
            worst_settled_total_difference_ms =
                worst_settled_total_difference_ms.max(host_stopped_ms.abs_diff(guest_stopped_ms));
        }
        if game.bit31 != guest_was_stopped {
            guest_edges.push(Edge {
                at_ms: now_ms,
                stopped: game.bit31,
            });
            guest_was_stopped = game.bit31;
        }
    }
    FreezeOutcome {
        host_edges,
        guest_edges,
        host_stopped_ms,
        guest_stopped_ms,
        worst_settled_total_difference_ms,
        guest: game,
        frozen_at_the_end: frozen,
        host_stopped_by_ms,
        guest_bit_by_ms,
        guest_clock_by_ms,
        own_menu_by_ms,
    }
}

pub fn worst_edge_delay_for_ms(outcome: &FreezeOutcome, stopped: bool) -> u64 {
    let host_ends_stopped = outcome.host_edges.last().is_some_and(|edge| edge.stopped);
    if host_ends_stopped != outcome.guest.bit31 {
        return u64::MAX;
    }
    outcome
        .guest_edges
        .iter()
        .filter(|guest| guest.stopped == stopped)
        .map(|guest| {
            outcome
                .host_edges
                .iter()
                .filter(|host| host.stopped == guest.stopped && host.at_ms <= guest.at_ms)
                .map(|host| guest.at_ms - host.at_ms)
                .min()
                .unwrap_or(u64::MAX)
        })
        .max()
        .unwrap_or(0)
}

pub fn worst_edge_delay_ms(outcome: &FreezeOutcome) -> u64 {
    let host_ends_stopped = outcome.host_edges.last().is_some_and(|edge| edge.stopped);
    if host_ends_stopped != outcome.guest.bit31 {
        return u64::MAX;
    }
    outcome
        .guest_edges
        .iter()
        .map(|guest| {
            outcome
                .host_edges
                .iter()
                .filter(|host| host.stopped == guest.stopped && host.at_ms <= guest.at_ms)
                .map(|host| guest.at_ms - host.at_ms)
                .min()
                .unwrap_or(u64::MAX)
        })
        .max()
        .unwrap_or(0)
}

pub fn first_time_the_guest_is_wrong_while_free(
    outcome: &FreezeOutcome,
    window_ms: u64,
) -> Option<u64> {
    let window = window_ms as usize;
    (window..outcome.host_stopped_by_ms.len()).find_map(|at| {
        let span = at - window..=at;
        let host = outcome.host_stopped_by_ms[at];
        let steady = outcome.host_stopped_by_ms[span.clone()]
            .iter()
            .all(|stopped| *stopped == host)
            && outcome.own_menu_by_ms[span].iter().all(|open| !open);
        (steady && (outcome.guest_bit_by_ms[at] != host || outcome.guest_clock_by_ms[at] != host))
            .then_some(at as u64)
    })
}
