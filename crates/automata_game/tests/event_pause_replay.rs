use crate::pause_sim::{
    DEFAULT_CLOCK_BASES_MS, GAVE_UP_LOG_TEXT, HOST_NINETY_SECONDS_AHEAD_CLOCK_BASES_MS, Press, Rng,
    Sim, SimConfig, last_close_ms, random_script,
};

const MOST_DRIFT_FRAMES_LEFT: f64 = 3.0;
const FLOAT_DUST_FRAMES: f64 = 0.001;
const SETTLE_AFTER_THE_LAST_PRESS_MS: u64 = 2_000;
const STEADY_AFTER_SETTLING_MS: u64 = 1_000;
const QUIET_STEADY_WINDOW_MS: u64 = 60_000;
const MOST_CLOCK_HOLD_MS: u64 = 1_500;
const PRESSES_PER_RUN: usize = 200;
const LATENCIES_MS: [[u64; 2]; 6] = [[0, 0], [30, 30], [80, 80], [150, 150], [20, 120], [150, 30]];
const TICKS_MS: [[u64; 2]; 3] = [[16, 16], [33, 33], [16, 33]];
const SEEDS_PER_CASE: u64 = 20;
const FRAMES_A_FLOORED_READING_MAY_OFF: f64 = 1.0;
const MS_PER_FRAME: f64 = 1000.0 / 60.0;
const JITTER_MS: u64 = 80;

fn press(from_ms: u64, to_ms: u64) -> Press {
    Press { from_ms, to_ms }
}

fn settle(sim: &mut Sim, last_close_ms: u64) {
    sim.run_to(last_close_ms + SETTLE_AFTER_THE_LAST_PRESS_MS);
}

#[test]
fn the_partners_clock_stops_within_a_latency_and_a_tick_of_the_open() {
    let mut config = SimConfig::new(vec![press(1_000, 1_600)], vec![]);
    config.latency_ms = [30, 30];
    let mut sim = Sim::new(config);
    sim.run_to(1_100);
    assert!(
        sim.copies[1].clock_paused,
        "the guest clock still runs 100 ms after the host's pause opened"
    );
}

#[test]
fn a_pause_shorter_than_the_old_debounce_still_moves_the_partner_in_step() {
    let mut sim = Sim::new(SimConfig::new(vec![press(1_000, 1_100)], vec![]));
    settle(&mut sim, 1_100);
    assert!(
        sim.drift_frames() <= MOST_DRIFT_FRAMES_LEFT + FLOAT_DUST_FRAMES,
        "drift {} frames",
        sim.drift_frames()
    );
    assert!(sim.copies[1].pause_sends == 0 && sim.copies[0].pause_sends == 2);
}

#[test]
fn a_gap_shorter_than_the_old_debounce_is_told_too() {
    let host = vec![press(1_000, 1_300), press(1_340, 1_800)];
    let mut sim = Sim::new(SimConfig::new(host, vec![]));
    settle(&mut sim, 1_800);
    assert_eq!(sim.copies[0].pause_sends, 4);
    assert!(sim.drift_frames() <= MOST_DRIFT_FRAMES_LEFT + FLOAT_DUST_FRAMES);
}

#[test]
fn a_clock_the_own_pause_found_stopped_by_the_partner_runs_again_after_both_close() {
    let mut sim = Sim::new(SimConfig::new(
        vec![press(1_000, 3_000)],
        vec![press(1_500, 4_000)],
    ));
    sim.run_to(5_000);
    assert!(
        !sim.copies[1].clock_paused,
        "the guest clock is left stopped"
    );
    assert!(!sim.copies[0].clock_paused);
}

#[test]
fn the_clock_stops_again_the_tick_the_own_pause_closes_during_the_partners_hold() {
    let mut sim = Sim::new(SimConfig::new(
        vec![press(1_000, 3_000)],
        vec![press(500, 1_700)],
    ));
    sim.run_to(1_700);
    let frame_at_the_close = sim.copies[1].frame;
    sim.run_to(2_900);
    let ran = sim.copies[1].frame - frame_at_the_close;
    assert!(
        ran <= 3.0,
        "the guest clock ran {ran} frames after its own close"
    );
}

#[test]
fn both_pressing_within_one_latency_ends_in_step() {
    let mut config = SimConfig::new(
        vec![press(1_000, 1_800), press(2_300, 2_900)],
        vec![press(1_140, 1_400), press(2_350, 3_100)],
    );
    config.latency_ms = [150, 150];
    config.jitter_ms = JITTER_MS;
    let mut sim = Sim::new(config);
    settle(&mut sim, 3_100);
    assert!(
        sim.drift_frames() <= MOST_DRIFT_FRAMES_LEFT + FLOAT_DUST_FRAMES,
        "drift {} frames",
        sim.drift_frames()
    );
}

#[test]
fn an_event_with_no_pause_gets_no_hold_and_no_clock_note() {
    let mut config = SimConfig::new(vec![], vec![]);
    config.guest_start_frame_offset = 40.0;
    let mut sim = Sim::new(config);
    sim.run_to(10_000);
    for copy in &sim.copies {
        assert!(copy.calls.is_empty());
        assert!(copy.correction_holds.is_empty());
        assert!(copy.clock_sends > 0);
        assert_eq!(copy.pause_sends, 0);
    }
}

#[test]
fn a_pause_that_fails_its_guards_tells_nothing() {
    let mut config = SimConfig::new(vec![press(1_000, 1_030), press(2_000, 2_020)], vec![]);
    config.guard_fail_percent = 100;
    let mut sim = Sim::new(config);
    sim.run_to(4_000);
    assert_eq!(sim.copies[0].pause_sends, 0);
    assert!(!sim.copies[0].clock_paused);
}

#[derive(Clone, Copy, Debug)]
enum Presser {
    HostAlone,
    GuestAlone,
    Both,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    presser: Presser,
    latency_ms: [u64; 2],
    tick_ms: [u64; 2],
    presses: usize,
    seed: u64,
}

impl Case {
    fn estimate_error_frames(&self) -> f64 {
        let asymmetry_ms = self.latency_ms[0].abs_diff(self.latency_ms[1]) as f64;
        let tick_error_ms = (self.tick_ms[0] + self.tick_ms[1]) as f64 / 4.0;
        FRAMES_A_FLOORED_READING_MAY_OFF + (asymmetry_ms / 2.0 + tick_error_ms) / MS_PER_FRAME
    }

    fn drift_allowed_frames(&self) -> f64 {
        MOST_DRIFT_FRAMES_LEFT + FLOAT_DUST_FRAMES + self.estimate_error_frames()
    }
}

struct CaseResult {
    drift_after_settling: f64,
    worst_drift_while_steady: f64,
    worst_drift_while_pressing: f64,
    drift_pressing_p99: f64,
    holds_in_the_steady_window: usize,
    clock_stuck: bool,
}

fn config_of(case: &Case, host: Vec<Press>, guest: Vec<Press>) -> SimConfig {
    let mut config = SimConfig::new(host, guest);
    config.latency_ms = case.latency_ms;
    config.jitter_ms = if case.latency_ms == [0, 0] {
        0
    } else {
        JITTER_MS
    };
    config.tick_ms = case.tick_ms;
    config.seed = case.seed;
    config.guard_fail_percent = 5;
    config.clock_bases_ms = if case.seed.is_multiple_of(2) {
        DEFAULT_CLOCK_BASES_MS
    } else {
        HOST_NINETY_SECONDS_AHEAD_CLOCK_BASES_MS
    };
    config
}

fn scripts_of(case: &Case) -> (Vec<Press>, Vec<Press>) {
    let mut rng = Rng::new(case.seed);
    let script = |rng: &mut Rng| random_script(rng, case.presses, 1_000);
    match case.presser {
        Presser::HostAlone => (script(&mut rng), vec![]),
        Presser::GuestAlone => (vec![], script(&mut rng)),
        Presser::Both => (script(&mut rng), script(&mut rng)),
    }
}

fn run_case(case: Case, steady_window_ms: u64) -> CaseResult {
    let (host, guest) = scripts_of(&case);
    let last_ms = last_close_ms(&[&host, &guest]);
    let mut sim = Sim::new(config_of(&case, host, guest));
    let longest_correction_ms = MOST_CLOCK_HOLD_MS + 2 * case.tick_ms[0].max(case.tick_ms[1]);
    let settled_ms = last_ms + SETTLE_AFTER_THE_LAST_PRESS_MS;
    let mut worst_drift_while_pressing = 0.0f64;
    let mut drifts_while_pressing = Vec::new();
    for at_ms in 1..=settled_ms {
        sim.run_to(at_ms);
        worst_drift_while_pressing = worst_drift_while_pressing.max(sim.drift_frames());
        drifts_while_pressing.push(sim.drift_frames());
        assert!(
            sim.longest_stop_no_pause_explains_ms() <= longest_correction_ms,
            "{case:?}: a clock stopped with no pause open until {at_ms} ms"
        );
    }
    let drift_after_settling = sim.drift_frames();
    let mut worst_drift_while_steady = drift_after_settling;
    for at_ms in settled_ms..=settled_ms + STEADY_AFTER_SETTLING_MS + steady_window_ms {
        sim.run_to(at_ms);
        worst_drift_while_steady = worst_drift_while_steady.max(sim.drift_frames());
    }
    let clock_stuck = sim.a_clock_is_stuck(MOST_CLOCK_HOLD_MS);
    let holds_in_the_steady_window = sim
        .copies
        .iter()
        .map(|copy| {
            copy.correction_holds
                .iter()
                .filter(|&&at_ms| at_ms > settled_ms + STEADY_AFTER_SETTLING_MS)
                .count()
        })
        .sum();
    drifts_while_pressing.sort_by(f64::total_cmp);
    let drift_pressing_p99 = drifts_while_pressing[drifts_while_pressing.len() * 99 / 100];
    CaseResult {
        drift_pressing_p99,
        drift_after_settling,
        worst_drift_while_steady,
        worst_drift_while_pressing,
        holds_in_the_steady_window,
        clock_stuck,
    }
}

#[test]
fn the_replay_matrix_ends_in_step_with_no_stuck_clock_and_no_alternating_correction() {
    let mut worst_settled = 0.0f64;
    let mut worst_pressing = 0.0f64;
    let mut cases = 0;
    let mut holds_in_quiet_minutes = 0;
    let mut worst_per_latency = [[0.0f64; 2]; LATENCIES_MS.len()];
    let mut failures = Vec::new();
    for presser in [Presser::HostAlone, Presser::GuestAlone, Presser::Both] {
        for latency_ms in LATENCIES_MS {
            for tick_ms in TICKS_MS {
                for seed in 1..=SEEDS_PER_CASE {
                    let case = Case {
                        presser,
                        latency_ms,
                        tick_ms,
                        presses: PRESSES_PER_RUN,
                        seed,
                    };
                    let result = run_case(case, QUIET_STEADY_WINDOW_MS);
                    cases += 1;
                    worst_settled = worst_settled.max(result.worst_drift_while_steady);
                    worst_pressing = worst_pressing.max(result.worst_drift_while_pressing);
                    holds_in_quiet_minutes += result.holds_in_the_steady_window;
                    let pair = LATENCIES_MS.iter().position(|pair| *pair == latency_ms);
                    let worst = &mut worst_per_latency[pair.unwrap_or_default()];
                    worst[0] = worst[0].max(result.worst_drift_while_pressing);
                    worst[1] = worst[1].max(result.worst_drift_while_steady);
                    let allowed = case.drift_allowed_frames();
                    if result.drift_after_settling > allowed
                        || result.worst_drift_while_steady > allowed
                        || result.holds_in_the_steady_window > 0
                        || result.clock_stuck
                    {
                        failures.push((result.drift_after_settling.max(result.worst_drift_while_steady), format!(
                            "{case:?}: drift {:.2} then {:.2} (allowed {allowed:.2}), {} holds in the quiet minute, stuck {}",
                            result.drift_after_settling,
                            result.worst_drift_while_steady,
                            result.holds_in_the_steady_window,
                            result.clock_stuck
                        )));
                    }
                }
            }
        }
    }
    for (latency_ms, worst) in LATENCIES_MS.iter().zip(worst_per_latency) {
        eprintln!(
            "latency {latency_ms:?}: worst drift while pressing {:.2}, after settling {:.2}",
            worst[0], worst[1]
        );
    }
    eprintln!("{holds_in_quiet_minutes} holds in the quiet minutes of {cases} cases");
    eprintln!(
        "{cases} cases: worst drift after settling {worst_settled:.2}, worst while pressing {worst_pressing:.2} frames, {} failing",
        failures.len()
    );
    failures.sort_by(|a, b| b.0.total_cmp(&a.0));
    for failure in failures.iter().take(12) {
        eprintln!("{}", failure.1);
    }
    assert!(
        failures.is_empty(),
        "{} of {cases} cases fail",
        failures.len()
    );
}

#[test]
fn drift_during_spam_does_not_grow_with_four_times_the_presses() {
    let mut worst = [0.0f64; 2];
    let mut p99_sum = [0.0f64; 2];
    let mut runs = 0.0;
    for presser in [Presser::HostAlone, Presser::Both] {
        for latency_ms in [[30, 30], [150, 150], [20, 120]] {
            for seed in 1..=SEEDS_PER_CASE {
                let case = |presses| Case {
                    presser,
                    latency_ms,
                    tick_ms: [16, 33],
                    presses,
                    seed,
                };
                for (index, presses) in [PRESSES_PER_RUN, 4 * PRESSES_PER_RUN]
                    .into_iter()
                    .enumerate()
                {
                    let result = run_case(case(presses), STEADY_AFTER_SETTLING_MS);
                    worst[index] = worst[index].max(result.worst_drift_while_pressing);
                    p99_sum[index] += result.drift_pressing_p99;
                }
                runs += 1.0;
            }
        }
    }
    let (short_p99, long_p99) = (p99_sum[0] / runs, p99_sum[1] / runs);
    eprintln!(
        "drift while pressing, over {runs} runs: worst {:.1} with 200 presses and {:.1} with 800; mean 99th percentile {short_p99:.1} and {long_p99:.1}",
        worst[0], worst[1]
    );
    assert!(
        long_p99 <= short_p99 + FLOAT_DUST_FRAMES + 1.0,
        "the mean 99th percentile drift grows from {short_p99:.1} to {long_p99:.1}"
    );
}

#[test]
fn a_partner_whose_frame_stops_advancing_is_given_up_on_and_this_copy_runs_on() {
    let mut config = SimConfig::new(vec![press(1_000, 1_300), press(2_000, 2_300)], vec![]);
    config.guest_frame_freezes_at_ms = Some(3_000);
    let mut sim = Sim::new(config);
    sim.run_to(12_000);
    let host = &sim.copies[0];
    let gave_up = host
        .hold_lines
        .iter()
        .filter(|(_, line)| line.contains(GAVE_UP_LOG_TEXT))
        .count();
    assert_eq!(gave_up, 1, "{:?}", host.hold_lines);
    assert!(!host.clock_paused);
    let held_after_giving_up = host
        .correction_holds
        .iter()
        .filter(|&&at_ms| at_ms > 5_000)
        .count();
    assert_eq!(held_after_giving_up, 0);
}

#[test]
fn a_skip_during_a_correction_hold_ends_the_hold_and_nothing_stays_stopped() {
    let mut worst_hold_during_skip = 0;
    for seed in 1..=SEEDS_PER_CASE {
        let case = Case {
            presser: Presser::HostAlone,
            latency_ms: [80, 80],
            tick_ms: [16, 16],
            presses: 12,
            seed,
        };
        let (host, _) = scripts_of(&case);
        let mut config = config_of(&case, host, vec![]);
        let skip_from_ms = 1_000 + seed * 40;
        let skip = Press {
            from_ms: skip_from_ms,
            to_ms: skip_from_ms + 700,
        };
        config.guest_skip = Some(skip);
        let mut sim = Sim::new(config);
        sim.run_to(skip.to_ms + 4_000);
        let guest = &sim.copies[1];
        worst_hold_during_skip = worst_hold_during_skip.max(
            guest
                .correction_holds
                .iter()
                .filter(|&&at_ms| skip.from_ms + 100 <= at_ms && at_ms <= skip.to_ms)
                .count(),
        );
        assert!(
            !sim.a_clock_is_stuck(MOST_CLOCK_HOLD_MS),
            "seed {seed}: a clock is left stopped after the skip"
        );
    }
    assert_eq!(worst_hold_during_skip, 0);
}

fn stand_still_config(host: Vec<Press>, guest_offset: f64) -> SimConfig {
    let mut config = SimConfig::new(host, vec![]);
    config.latency_ms = [60, 60];
    config.guest_start_frame_offset = guest_offset;
    config.both_stand_still = Some(press(1_400, 4_400));
    config
}

#[test]
fn a_stand_still_before_any_pause_does_not_stop_the_repair_that_follows() {
    let mut config = stand_still_config(vec![press(5_000, 5_300)], 40.0);
    config.both_stand_still = Some(press(0, 3_000));
    let mut sim = Sim::new(config);
    sim.run_to(5_300 + SETTLE_AFTER_THE_LAST_PRESS_MS + STEADY_AFTER_SETTLING_MS);
    let gave_up = sim.copies.iter().any(|copy| {
        copy.hold_lines
            .iter()
            .any(|(_, line)| line.contains(GAVE_UP_LOG_TEXT))
    });
    assert!(!gave_up, "{:?}", sim.copies[1].hold_lines);
    assert!(
        sim.drift_frames() <= MOST_DRIFT_FRAMES_LEFT + 1.0,
        "drift {} frames after a stand-still and a pause",
        sim.drift_frames()
    );
}

#[test]
fn a_stand_still_both_copies_share_after_a_pause_holds_nothing_and_the_later_repair_works() {
    let mut config = stand_still_config(vec![press(1_000, 1_300), press(7_000, 7_300)], 0.0);
    config.guest_frame_jump = Some((5_500, 30.0));
    let mut sim = Sim::new(config);
    sim.run_to(7_300 + SETTLE_AFTER_THE_LAST_PRESS_MS + STEADY_AFTER_SETTLING_MS);
    let held_during = sim
        .copies
        .iter()
        .flat_map(|copy| copy.correction_holds.iter())
        .filter(|&&at_ms| (1_500..=4_400).contains(&at_ms))
        .count();
    assert_eq!(held_during, 0, "{:?}", sim.copies[1].hold_lines);
    let gave_up = sim.copies.iter().any(|copy| {
        copy.hold_lines
            .iter()
            .any(|(_, line)| line.contains(GAVE_UP_LOG_TEXT))
    });
    assert!(!gave_up, "{:?}", sim.copies[1].hold_lines);
    assert!(
        sim.drift_frames() <= MOST_DRIFT_FRAMES_LEFT + 1.0,
        "drift {} frames after the stand-still and the jump",
        sim.drift_frames()
    );
}
