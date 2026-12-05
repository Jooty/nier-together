use crate::freeze_sim::{
    FreezeConfig, FreezeOutcome, KIND_EVENT_PAUSE, KIND_PLAIN_PAUSE, KIND_SYSTEM_MENU,
    first_time_the_guest_is_wrong_while_free, run_freeze, worst_edge_delay_for_ms,
    worst_edge_delay_ms,
};
use crate::pause_sim::{Press, Rng, random_script};

const PRESS_COUNTS: [usize; 2] = [200, 800];
const PRESSES_WITH_OWN_MENUS: usize = 200;
const LATENCIES_MS: [u64; 5] = [0, 30, 80, 150, 300];
const JITTERS_MS: [u64; 2] = [0, 80];
const TICKS_MS: [[u64; 2]; 3] = [[16, 16], [33, 33], [16, 33]];
const SEEDS_PER_CASE: u64 = 20;
const SEEDS_WITH_OWN_MENUS: u64 = 4;
const LOGGED_CLOSE_LATE_MS: u64 = 401;
const OWN_MENU_KINDS: [i32; 3] = [KIND_SYSTEM_MENU, KIND_PLAIN_PAUSE, KIND_EVENT_PAUSE];
const SETTLE_AFTER_THE_LAST_PRESS_MS: u64 = 3_000;

fn press(from_ms: u64, to_ms: u64) -> Press {
    Press { from_ms, to_ms }
}

fn bound_ms(config: &FreezeConfig) -> u64 {
    config.latency_ms + config.jitter_ms + config.tick_ms[0] + config.tick_ms[1]
}

fn late_start_allowance_ms(config: &FreezeConfig) -> u64 {
    config.jitter_ms + config.tick_ms[0] + 2 * config.tick_ms[1]
}

fn stop_bound_ms(config: &FreezeConfig) -> u64 {
    bound_ms(config) + late_start_allowance_ms(config)
}

fn assert_mirrored_within_the_bound(config: &FreezeConfig, outcome: &FreezeOutcome, label: &str) {
    let resume_bound = stop_bound_ms(config);
    let stop_bound = stop_bound_ms(config);
    let worst_resume = worst_edge_delay_for_ms(outcome, false);
    let worst_stop = worst_edge_delay_for_ms(outcome, true);
    assert!(
        worst_resume <= resume_bound,
        "{label}: worst guest resume came {worst_resume} ms after the host's, the bound is {resume_bound} ms"
    );
    assert!(
        worst_stop <= stop_bound,
        "{label}: worst guest stop came {worst_stop} ms after the host's, the bound is {stop_bound} ms"
    );
    assert_eq!(
        first_time_the_guest_is_wrong_while_free(outcome, stop_bound),
        None,
        "{label}: the guest's bit or clock is not the host's after {stop_bound} ms of steady host"
    );
}

fn spam_config(
    presses: usize,
    seed: u64,
    latency_ms: u64,
    jitter_ms: u64,
    tick_ms: [u64; 2],
) -> FreezeConfig {
    let mut rng = Rng::new(seed);
    let mut config = FreezeConfig::new(random_script(&mut rng, presses, 1_000));
    config.latency_ms = latency_ms;
    config.jitter_ms = jitter_ms;
    config.tick_ms = tick_ms;
    config.seed = seed;
    config
}

fn end_ms(config: &FreezeConfig) -> u64 {
    config
        .host_script
        .last()
        .map_or(0, |last| last.to_ms + SETTLE_AFTER_THE_LAST_PRESS_MS)
}

#[test]
fn the_logged_unpause_of_an_event_pause_menu_is_not_four_hundred_milliseconds_late() {
    let mut config = FreezeConfig::new(vec![press(1_000, 3_000)]);
    config.latency_ms = 30;
    let outcome = run_freeze(&config, 6_000);
    let worst = worst_edge_delay_ms(&outcome);
    assert!(
        worst < LOGGED_CLOSE_LATE_MS,
        "the guest's unpause came {worst} ms after the host's"
    );
    assert_mirrored_within_the_bound(&config, &outcome, "one pause");
}

#[test]
fn a_second_host_pause_inside_the_guests_close_still_stops_and_resumes_the_guest() {
    let config = FreezeConfig::new(vec![press(1_000, 1_800), press(1_900, 2_700)]);
    let outcome = run_freeze(&config, 6_000);
    assert_mirrored_within_the_bound(&config, &outcome, "pause inside the close");
    assert!(!outcome.guest.bit31 && !outcome.guest.clock_paused);
}

#[test]
fn two_hundred_and_eight_hundred_random_host_pauses_are_mirrored_and_their_totals_stay_together() {
    for presses in PRESS_COUNTS {
        let mut worst_delay = 0;
        let mut worst_beyond_the_latency = 0;
        let mut worst_total_difference = 0;
        for latency_ms in LATENCIES_MS {
            for jitter_ms in JITTERS_MS {
                for tick_ms in TICKS_MS {
                    for seed in 1..=SEEDS_PER_CASE {
                        let config = spam_config(presses, seed, latency_ms, jitter_ms, tick_ms);
                        let outcome = run_freeze(&config, end_ms(&config));
                        let label = format!(
                            "{presses} presses, latency {latency_ms} jitter {jitter_ms} ticks {tick_ms:?} seed {seed}"
                        );
                        assert_mirrored_within_the_bound(&config, &outcome, &label);
                        let allowed = jitter_ms + tick_ms[0] + tick_ms[1];
                        let settled = outcome.worst_settled_total_difference_ms;
                        let at_the_end = outcome.host_stopped_ms.abs_diff(outcome.guest_stopped_ms);
                        assert!(
                            settled <= allowed && at_the_end <= allowed,
                            "{label}: stopped totals differ by {settled} ms while settled and {at_the_end} ms at the end, allowed {allowed}"
                        );
                        assert!(
                            !outcome.guest.bit31
                                && !outcome.guest.clock_paused
                                && !outcome.frozen_at_the_end,
                            "{label}: bit or clock left set"
                        );
                        let delay = worst_edge_delay_ms(&outcome);
                        worst_delay = worst_delay.max(delay);
                        worst_beyond_the_latency = worst_beyond_the_latency
                            .max(delay.saturating_sub(latency_ms + jitter_ms));
                        worst_total_difference =
                            worst_total_difference.max(settled).max(at_the_end);
                    }
                }
            }
        }
        println!(
            "{presses} presses: worst edge delay {worst_delay} ms ({worst_beyond_the_latency} ms beyond latency and jitter), worst stopped total difference {worst_total_difference} ms"
        );
    }
}

#[test]
fn a_role_flicker_over_the_hosts_edges_loses_neither_the_stop_nor_the_resume() {
    let mut config = FreezeConfig::new(vec![press(1_000, 2_000)]);
    config.not_watching_between_ms = vec![(900, 1_200), (1_900, 2_100)];
    let outcome = run_freeze(&config, 6_000);
    assert!(
        outcome.guest_bit_by_ms[1_700] && outcome.guest_clock_by_ms[1_700],
        "the stop heard during the flicker is lost"
    );
    assert_clean_at_the_end(&outcome, "role flicker");
    assert!(!outcome.guest_bit_by_ms[3_000]);
}

fn assert_clean_at_the_end(outcome: &FreezeOutcome, label: &str) {
    assert!(
        !outcome.guest.bit31 && !outcome.guest.clock_paused && !outcome.frozen_at_the_end,
        "{label}: bit {} clock {} frozen {} left set at the end",
        outcome.guest.bit31,
        outcome.guest.clock_paused,
        outcome.frozen_at_the_end
    );
}

#[test]
fn an_own_menu_of_any_kind_inside_the_hosts_pause_hands_the_world_back_and_forth_cleanly() {
    for kind in OWN_MENU_KINDS {
        let mut config = FreezeConfig::new(vec![press(1_000, 5_000)]);
        config.guest_script = vec![press(1_500, 2_500)];
        config.own_menu_kind = Some(kind);
        let outcome = run_freeze(&config, 9_000);
        let label = format!("own menu kind {kind} inside the host pause");
        assert_clean_at_the_end(&outcome, &label);
        assert_eq!(
            first_time_the_guest_is_wrong_while_free(&outcome, bound_ms(&config)),
            None,
            "{label}"
        );
        assert!(
            outcome.guest_bit_by_ms[4_900] && outcome.guest_clock_by_ms[4_900],
            "{label}"
        );
    }
}

#[test]
fn an_own_menu_that_outlasts_the_hosts_pause_leaves_no_clock_stopped() {
    for kind in OWN_MENU_KINDS {
        let mut config = FreezeConfig::new(vec![press(1_000, 4_000)]);
        config.guest_script = vec![press(1_500, 5_200)];
        config.own_menu_kind = Some(kind);
        let outcome = run_freeze(&config, 9_000);
        let label = format!("own menu kind {kind} outlasting the host pause");
        assert_clean_at_the_end(&outcome, &label);
        assert!(!outcome.guest_clock_by_ms[8_000], "{label}");
    }
}

#[test]
fn an_own_menu_that_opened_first_and_closes_inside_the_hosts_pause_is_frozen_again() {
    for kind in OWN_MENU_KINDS {
        let mut config = FreezeConfig::new(vec![press(1_000, 4_000)]);
        config.guest_script = vec![press(500, 1_500)];
        config.own_menu_kind = Some(kind);
        let outcome = run_freeze(&config, 9_000);
        let label = format!("own menu kind {kind} opened before the host pause");
        assert_clean_at_the_end(&outcome, &label);
        assert!(
            outcome.guest_bit_by_ms[3_900] && outcome.guest_clock_by_ms[3_900],
            "{label}"
        );
        assert_eq!(
            first_time_the_guest_is_wrong_while_free(&outcome, bound_ms(&config)),
            None,
            "{label}"
        );
    }
}

#[test]
fn spam_on_both_sides_with_own_menus_leaves_nothing_set() {
    for latency_ms in LATENCIES_MS {
        for tick_ms in TICKS_MS {
            for seed in 1..=SEEDS_WITH_OWN_MENUS {
                let mut config = spam_config(PRESSES_WITH_OWN_MENUS, seed, latency_ms, 40, tick_ms);
                let mut rng = Rng::new(seed + 1_000);
                config.guest_script = random_script(&mut rng, 60, 1_000);
                let outcome = run_freeze(&config, end_ms(&config) + 5_000);
                let label = format!(
                    "spam with own menus, latency {latency_ms} ticks {tick_ms:?} seed {seed}"
                );
                assert_clean_at_the_end(&outcome, &label);
                assert_eq!(
                    first_time_the_guest_is_wrong_while_free(&outcome, stop_bound_ms(&config)),
                    None,
                    "{label}"
                );
            }
        }
    }
}

const ISOLATED_PRESS_LENGTHS_MS: [u64; 3] = [200, 1_000, 10_000];
const STEADY_LINK_LATENCIES_MS: [u64; 3] = [0, 30, 80];
const ISOLATED_PRESS_STARTS_AT_MS: u64 = 2_000;

#[test]
fn one_isolated_pause_on_a_steady_link_stops_and_resumes_the_guest_within_the_latency_and_two_ticks()
 {
    for length_ms in ISOLATED_PRESS_LENGTHS_MS {
        for latency_ms in STEADY_LINK_LATENCIES_MS {
            let mut config = FreezeConfig::new(vec![press(
                ISOLATED_PRESS_STARTS_AT_MS,
                ISOLATED_PRESS_STARTS_AT_MS + length_ms,
            )]);
            config.latency_ms = latency_ms;
            config.jitter_ms = 0;
            config.tick_ms = [16, 16];
            let outcome = run_freeze(
                &config,
                ISOLATED_PRESS_STARTS_AT_MS + length_ms + SETTLE_AFTER_THE_LAST_PRESS_MS,
            );
            let bound_ms = latency_ms + 2 * 16;
            let label = format!("press {length_ms} ms, latency {latency_ms} ms");
            assert_eq!(
                outcome.guest_edges.len(),
                2,
                "{label}: a correction moved or split an edge"
            );
            let worst_stop = worst_edge_delay_for_ms(&outcome, true);
            let worst_resume = worst_edge_delay_for_ms(&outcome, false);
            assert!(
                worst_stop <= bound_ms,
                "{label}: stop came {worst_stop} ms late, the bound is {bound_ms} ms"
            );
            assert!(
                worst_resume <= bound_ms,
                "{label}: resume came {worst_resume} ms late, the bound is {bound_ms} ms"
            );
        }
    }
}
