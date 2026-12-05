use automata_game::story_follow::{
    PENDING_UNEQUAL_TO_CURRENT_TOLERATED_AFTER_MS, PendingTolerance, RequestReadiness,
};
use automata_game::travel::JumpRole;
use automata_game::watch_pause::{
    FreezeRelease, HOST_STATE_COUNTS_AS_FRESH_FOR_MS, HOST_WORLD_STOP_SILENT_AFTER_MS,
    HostStopHeard, HostWorldStop, PausePost, PauseSounds, RequestGlance, WORLD_STOP_BIT,
    WatchFreeze, WatchFreezeReadings, WatchFreezeStep, WorldStopTold, detach_touches_the_game,
    host_world_is_stopped, pause_timer_probe_line, world_stop_goes_to_the_partner,
    world_stop_is_told,
};

fn stop(stopped: bool, total_ms: u64) -> HostWorldStop {
    HostWorldStop { stopped, total_ms }
}

fn readings(now_ms: u64, host_stopped: bool) -> WatchFreezeReadings {
    WatchFreezeReadings {
        now_ms,
        partner_is_linked: true,
        watches: true,
        host_stop: Some(stop(host_stopped, 0)),
        host_state_age_ms: Some(0),
        a_cutscene_plays_here: false,
        event_pause_holds_the_clock: false,
        in_play: true,
        a_load_is_asked: false,
        request: RequestGlance::default(),
        own_pause_state: Some(1),
        bit_is_set: false,
        clock_is_stopped: false,
    }
}

fn has_line(step: &WatchFreezeStep, text: &str) -> bool {
    step.logs.iter().any(|line| line.contains(text))
}

fn frozen_machine() -> WatchFreeze {
    let mut machine = WatchFreeze::default();
    machine.step(&readings(0, false));
    machine.step(&readings(100, true));
    machine
}

fn frozen_readings(now_ms: u64) -> WatchFreezeReadings {
    WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(now_ms, true)
    }
}

#[test]
fn the_hosts_stop_sets_the_bit_and_stops_the_clock_once_and_the_resume_undoes_only_that() {
    let mut machine = WatchFreeze::default();
    let idle = machine.step(&readings(0, false));
    assert_eq!(idle, WatchFreezeStep::default());
    let started = machine.step(&readings(100, true));
    assert_eq!(started.write_bit, Some(true));
    assert_eq!(started.stop_clock, Some(true));
    assert!(started.note);
    assert!(has_line(&started, "this copy's world stops with it"));
    let steady = machine.step(&frozen_readings(116));
    assert_eq!(steady.write_bit, None);
    assert_eq!(steady.stop_clock, None);
    assert!(steady.note && steady.logs.is_empty());
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(5_000, false)
    });
    assert_eq!(resumed.write_bit, Some(false));
    assert_eq!(resumed.stop_clock, Some(false));
    assert!(!resumed.note);
    assert!(has_line(
        &resumed,
        "the freeze ends after 4900 ms: the partner resumed"
    ));
    assert!(!machine.holds_anything());
}

#[test]
fn a_clock_that_was_already_stopped_is_not_ours_to_resume() {
    let mut machine = WatchFreeze::default();
    let started = machine.step(&WatchFreezeReadings {
        clock_is_stopped: true,
        ..readings(100, true)
    });
    assert_eq!(started.write_bit, Some(true));
    assert_eq!(started.stop_clock, None);
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(200, false)
    });
    assert_eq!(resumed.write_bit, Some(false));
    assert_eq!(resumed.stop_clock, None);
}

#[test]
fn a_bit_the_game_already_had_is_not_ours_to_clear() {
    let mut machine = WatchFreeze::default();
    let started = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        ..readings(100, true)
    });
    assert_eq!(started.write_bit, None);
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(200, false)
    });
    assert_eq!(resumed.write_bit, None);
    assert_eq!(resumed.stop_clock, Some(false));
}

#[test]
fn the_bit_is_set_again_when_the_game_clears_it_and_the_clock_stopped_again_when_it_resumes_it() {
    let mut machine = frozen_machine();
    let again = machine.step(&WatchFreezeReadings {
        bit_is_set: false,
        clock_is_stopped: false,
        ..readings(200, true)
    });
    assert_eq!(again.write_bit, Some(true));
    assert_eq!(again.stop_clock, Some(true));
}

#[test]
fn every_exit_undoes_what_it_set() {
    let exits: [(&str, fn(&mut WatchFreezeReadings), FreezeRelease); 6] = [
        (
            "host resumed",
            |r| r.host_stop = Some(stop(false, 0)),
            FreezeRelease::HostResumed,
        ),
        (
            "state too old",
            |r| r.host_state_age_ms = Some(HOST_STATE_COUNTS_AS_FRESH_FOR_MS + 1),
            FreezeRelease::NoFreshStateFromTheHost,
        ),
        (
            "no state",
            |r| r.host_state_age_ms = None,
            FreezeRelease::NoFreshStateFromTheHost,
        ),
        (
            "partner unlinked",
            |r| r.partner_is_linked = false,
            FreezeRelease::PartnerUnlinked,
        ),
        (
            "cutscene",
            |r| r.a_cutscene_plays_here = true,
            FreezeRelease::ACutscenePlaysHere,
        ),
        (
            "not in play",
            |r| r.in_play = false,
            FreezeRelease::NotInPlay,
        ),
    ];
    for (name, change, release) in exits {
        let mut machine = frozen_machine();
        let mut exit = frozen_readings(300);
        change(&mut exit);
        let step = machine.step(&exit);
        assert_eq!(step.write_bit, Some(false), "{name}");
        assert_eq!(step.stop_clock, Some(false), "{name}");
        assert!(!step.note, "{name}");
        assert!(has_line(&step, release.label()), "{name}");
        assert!(!machine.holds_anything(), "{name}");
    }
}

#[test]
fn a_load_asked_for_clears_the_bit_even_while_the_own_pause_is_open() {
    let mut machine = frozen_machine();
    let step = machine.step(&WatchFreezeReadings {
        a_load_is_asked: true,
        own_pause_state: Some(3),
        ..frozen_readings(300)
    });
    assert_eq!(step.write_bit, Some(false));
    assert_eq!(step.stop_clock, Some(false));
    assert_eq!(step.pause_sounds, None);
}

#[test]
fn the_mod_detaching_clears_what_it_set_whatever_the_own_pause_does() {
    let mut machine = frozen_machine();
    let step = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..frozen_readings(300)
    });
    assert_eq!(step.write_bit, None);
    assert!(machine.holds_anything());
    let drained = machine.detach();
    assert_eq!(drained.write_bit, Some(false));
    assert_eq!(drained.stop_clock, Some(false));
    assert!(!machine.holds_anything());
}

#[test]
fn the_own_pause_open_leaves_the_bit_and_clock_to_the_game_and_the_close_finishes_the_release() {
    let mut machine = frozen_machine();
    let waiting = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..frozen_readings(200)
    });
    assert_eq!(waiting.write_bit, None);
    assert_eq!(waiting.stop_clock, None);
    assert!(has_line(&waiting, "own pause is open"));
    let host_resumes = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        host_stop: Some(stop(false, 0)),
        ..frozen_readings(300)
    });
    assert_eq!(host_resumes.write_bit, None);
    assert_eq!(host_resumes.stop_clock, None);
    assert!(has_line(
        &host_resumes,
        "undone when this copy's own pause closes"
    ));
    assert!(machine.holds_anything());
    let closed = machine.step(&WatchFreezeReadings {
        bit_is_set: false,
        clock_is_stopped: true,
        ..readings(500, false)
    });
    assert_eq!(closed.write_bit, None);
    assert_eq!(closed.stop_clock, Some(false));
    assert!(has_line(&closed, "own pause closed"));
    assert!(!machine.holds_anything());
}

#[test]
fn a_cutscene_hand_over_never_leaves_a_running_clock_under_a_held_event_pause_or_a_stopped_one_with_no_holder()
 {
    for freeze_runs_first in [true, false] {
        let mut machine = frozen_machine();
        let mut clock_stopped = true;
        let mut bit = true;
        let mut event_holds = false;
        for tick in 0..2 {
            let mut run_freeze = |clock: &mut bool, bit: &mut bool, holds: bool| {
                let step = machine.step(&WatchFreezeReadings {
                    a_cutscene_plays_here: true,
                    event_pause_holds_the_clock: holds,
                    bit_is_set: *bit,
                    clock_is_stopped: *clock,
                    ..readings(300 + tick * 16, true)
                });
                if let Some(value) = step.write_bit {
                    *bit = value;
                }
                if let Some(value) = step.stop_clock {
                    *clock = value;
                }
            };
            let run_event_pause = |clock: &mut bool, holds: &mut bool| {
                if tick == 0 {
                    *holds = true;
                    *clock = true;
                }
            };
            if freeze_runs_first {
                run_freeze(&mut clock_stopped, &mut bit, event_holds);
                run_event_pause(&mut clock_stopped, &mut event_holds);
            } else {
                run_event_pause(&mut clock_stopped, &mut event_holds);
                run_freeze(&mut clock_stopped, &mut bit, event_holds);
            }
            assert!(
                !bit,
                "freeze first {freeze_runs_first} tick {tick}: bit left set"
            );
            assert!(
                !event_holds || clock_stopped,
                "freeze first {freeze_runs_first} tick {tick}: a running clock under a held event pause"
            );
        }
        assert!(
            clock_stopped,
            "freeze first {freeze_runs_first}: the event pause's hold was undone"
        );
        assert!(event_holds);
    }
}

#[test]
fn the_freeze_waits_while_the_event_pause_holds_the_clock_and_starts_when_it_lets_go() {
    let mut machine = WatchFreeze::default();
    let waiting = machine.step(&WatchFreezeReadings {
        event_pause_holds_the_clock: true,
        clock_is_stopped: true,
        ..readings(100, true)
    });
    assert_eq!(waiting.write_bit, None);
    assert_eq!(waiting.stop_clock, None);
    assert!(!machine.holds_anything());
    let started = machine.step(&readings(116, true));
    assert_eq!(started.write_bit, Some(true));
    assert_eq!(started.stop_clock, Some(true));
}

#[test]
fn the_event_pause_holding_after_the_release_keeps_the_clock_stopped() {
    let mut machine = frozen_machine();
    let step = machine.step(&WatchFreezeReadings {
        a_cutscene_plays_here: true,
        event_pause_holds_the_clock: true,
        ..frozen_readings(300)
    });
    assert_eq!(step.write_bit, Some(false));
    assert_eq!(step.stop_clock, None);
    assert!(!machine.holds_anything());
}

#[test]
fn the_hosts_world_is_stopped_only_with_the_bit_set_in_a_pause_state_that_holds_it() {
    let bit = Some(WORLD_STOP_BIT);
    assert!(host_world_is_stopped(bit, Some(2), Some(0)));
    assert!(host_world_is_stopped(bit, Some(3), Some(1)));
    assert!(host_world_is_stopped(bit, Some(6), Some(0)));
    assert!(host_world_is_stopped(bit, Some(4), Some(1)));
    assert!(host_world_is_stopped(
        Some(WORLD_STOP_BIT | 0x6000_0000),
        Some(4),
        Some(2)
    ));
    assert!(!host_world_is_stopped(bit, Some(4), Some(0)));
    assert!(!host_world_is_stopped(bit, Some(1), Some(0)));
    assert!(!host_world_is_stopped(bit, Some(8), Some(0)));
    assert!(!host_world_is_stopped(Some(0x6000_0000), Some(4), Some(1)));
    assert!(!host_world_is_stopped(None, Some(3), Some(1)));
    assert!(!host_world_is_stopped(bit, None, None));
}

#[test]
fn the_host_tells_each_edge_with_its_total_and_the_current_value_to_a_new_partner() {
    let mut told = WorldStopTold::default();
    assert_eq!(told.step(false, false, 0), None);
    assert_eq!(told.step(true, false, 100), Some(stop(false, 0)));
    assert_eq!(told.step(true, false, 116), None);
    assert_eq!(told.step(true, true, 200), Some(stop(true, 0)));
    assert_eq!(told.step(true, true, 250), None);
    assert_eq!(told.step(true, false, 700), Some(stop(false, 500)));
    assert_eq!(told.step(false, false, 716), None);
    assert_eq!(told.step(true, false, 732), Some(stop(false, 500)));
    assert_eq!(told.step(true, true, 800), Some(stop(true, 500)));
    assert_eq!(told.step(false, true, 900), None);
    assert_eq!(told.step(true, true, 1_000), Some(stop(true, 700)));
}

#[test]
fn either_player_tells_while_a_partner_is_linked_whether_or_not_one_watches() {
    assert!(world_stop_goes_to_the_partner(JumpRole::Host, true));
    assert!(!world_stop_goes_to_the_partner(JumpRole::Host, false));
    assert!(world_stop_goes_to_the_partner(JumpRole::Guest, true));
    assert!(!world_stop_goes_to_the_partner(JumpRole::Guest, false));
    assert!(!world_stop_goes_to_the_partner(JumpRole::Solo, true));
}

#[test]
fn a_stop_is_told_only_outside_a_mirrored_cutscene_where_the_event_pause_is_shared() {
    assert!(world_stop_is_told(true, false));
    assert!(!world_stop_is_told(true, true));
    assert!(!world_stop_is_told(false, false));
    assert!(!world_stop_is_told(false, true));
}

#[test]
fn a_partner_that_plays_and_does_not_watch_still_freezes_this_copy_with_no_total_correction() {
    let mut machine = WatchFreeze::default();
    let playing = |now_ms, stopped, total_ms| WatchFreezeReadings {
        watches: false,
        host_stop: Some(stop(stopped, total_ms)),
        ..readings(now_ms, stopped)
    };
    machine.step(&playing(0, false, 0));
    let started = machine.step(&playing(100, true, 9_000));
    assert_eq!(started.write_bit, Some(true));
    assert_eq!(started.stop_clock, Some(true));
    assert!(!has_line(&started, "late"));
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..playing(400, false, 9_300)
    });
    assert_eq!(resumed.write_bit, Some(false));
    assert_eq!(resumed.stop_clock, Some(false));
    assert!(has_line(&resumed, "the partner resumed"));
    assert!(!machine.holds_anything());
}

#[test]
fn the_guest_keeps_the_newest_value_through_a_role_flicker_and_uses_it_only_while_it_watches() {
    let mut heard = HostStopHeard::default();
    assert_eq!(heard.step(false, &[stop(true, 100)]), None);
    assert_eq!(heard.step(false, &[]), None);
    assert_eq!(heard.step(true, &[]), Some(stop(true, 100)));
    assert_eq!(
        heard.step(false, &[stop(false, 400), stop(true, 400)]),
        None
    );
    assert_eq!(heard.step(true, &[]), Some(stop(true, 400)));
}

#[test]
fn a_started_machine_stays_released_while_a_load_is_asked_every_tick() {
    let mut machine = WatchFreeze::default();
    machine.step(&readings(0, false));
    for tick in 0..20 {
        let step = machine.step(&WatchFreezeReadings {
            a_load_is_asked: true,
            ..readings(100 + tick * 16, true)
        });
        assert_eq!(step.write_bit, None, "tick {tick}");
        assert_eq!(step.stop_clock, None, "tick {tick}");
        assert!(!machine.holds_anything());
    }
}

fn idle_phase_system() -> RequestReadiness {
    RequestReadiness {
        scene_state: 1,
        phase_system_state: 2,
        requested_phase_id: -1,
        pending_phase_id: 0x100,
        current_phase_id: 0x100,
        pending_name: Some("A".to_owned()),
        current_name: Some("A".to_owned()),
    }
}

fn pending_after_waiting(readiness: &RequestReadiness, now_ms: u64) -> bool {
    PendingTolerance::default().a_load_is_pending(readiness, now_ms, &mut Vec::new())
}

#[test]
fn a_load_is_pending_from_the_request_until_the_game_has_taken_it() {
    assert!(!pending_after_waiting(&idle_phase_system(), 0));
    let full_request = RequestReadiness {
        requested_phase_id: 0x200,
        ..idle_phase_system()
    };
    assert!(pending_after_waiting(&full_request, 0));
    let phase_system_busy = RequestReadiness {
        phase_system_state: 5,
        ..idle_phase_system()
    };
    assert!(pending_after_waiting(&phase_system_busy, 0));
    let scene_not_running = RequestReadiness {
        scene_state: 2,
        ..idle_phase_system()
    };
    assert!(pending_after_waiting(&scene_not_running, 0));
    let other_sub_phase = RequestReadiness {
        pending_name: Some("B".to_owned()),
        ..idle_phase_system()
    };
    assert!(pending_after_waiting(&other_sub_phase, 0));
}

#[test]
fn a_pending_unequal_to_current_with_an_idle_phase_system_is_a_load_only_for_the_tolerated_time() {
    let unequal_kinds = [
        RequestReadiness {
            pending_phase_id: 0x200,
            ..idle_phase_system()
        },
        RequestReadiness {
            pending_name: Some("B".to_owned()),
            ..idle_phase_system()
        },
        RequestReadiness {
            pending_name: None,
            current_name: None,
            ..idle_phase_system()
        },
    ];
    for unequal in &unequal_kinds {
        let mut tolerance = PendingTolerance::default();
        let mut logs = Vec::new();
        assert!(tolerance.a_load_is_pending(unequal, 10_000, &mut logs));
        let last_waiting_ms = 10_000 + PENDING_UNEQUAL_TO_CURRENT_TOLERATED_AFTER_MS - 1;
        assert!(tolerance.a_load_is_pending(unequal, last_waiting_ms, &mut logs));
        assert!(logs.is_empty());
        let tolerated_ms = last_waiting_ms + 1;
        assert!(!tolerance.a_load_is_pending(unequal, tolerated_ms, &mut logs));
        assert_eq!(logs.len(), 1);
        assert!(!tolerance.a_load_is_pending(unequal, tolerated_ms + 500, &mut logs));
        assert_eq!(logs.len(), 1);
        let busy = RequestReadiness {
            phase_system_state: 5,
            ..idle_phase_system()
        };
        assert!(tolerance.a_load_is_pending(&busy, tolerated_ms + 600, &mut logs));
        assert!(tolerance.a_load_is_pending(unequal, tolerated_ms + 700, &mut logs));
    }
}

const MENU_STATES: [i32; 4] = [2, 3, 4, 6];

#[test]
fn a_freeze_never_starts_outside_the_idle_pause_state() {
    for state in 0..=9 {
        let mut machine = WatchFreeze::default();
        machine.step(&readings(0, false));
        let step = machine.step(&WatchFreezeReadings {
            own_pause_state: Some(state),
            ..readings(100, true)
        });
        let starts = state == 1;
        assert_eq!(step.write_bit.is_some(), starts, "state {state}");
        assert_eq!(step.stop_clock.is_some(), starts, "state {state}");
        assert_eq!(machine.holds_anything(), starts, "state {state}");
    }
}

#[test]
fn a_pause_state_that_is_not_a_menu_releases_at_once_and_a_menu_finishes_after_its_close() {
    for state in (0..=9).filter(|state| *state != 1).chain([-1, 10, 99]) {
        let mut machine = frozen_machine();
        let step = machine.step(&WatchFreezeReadings {
            own_pause_state: Some(state),
            ..frozen_readings(300)
        });
        let is_menu = MENU_STATES.contains(&state);
        assert_eq!(step.write_bit.is_none(), is_menu, "state {state}");
        assert_eq!(step.stop_clock.is_none(), is_menu, "state {state}");
        assert_eq!(machine.holds_anything(), is_menu, "state {state}");
    }
    let mut machine = frozen_machine();
    let step = machine.step(&WatchFreezeReadings {
        own_pause_state: None,
        ..frozen_readings(300)
    });
    assert_eq!(step.write_bit, Some(false));
    assert!(!machine.holds_anything());
}

fn exits() -> Vec<(&'static str, fn(&mut WatchFreezeReadings))> {
    vec![
        ("host resumed", |r| r.host_stop = Some(stop(false, 0))),
        ("state too old", |r| {
            r.host_state_age_ms = Some(HOST_STATE_COUNTS_AS_FRESH_FOR_MS + 1)
        }),
        ("no state", |r| r.host_state_age_ms = None),
        ("partner unlinked", |r| r.partner_is_linked = false),
        ("cutscene", |r| r.a_cutscene_plays_here = true),
        ("not in play", |r| r.in_play = false),
        ("load asked", |r| r.a_load_is_asked = true),
    ]
}

#[test]
fn every_exit_in_every_pause_state_leaves_no_bit_or_clock_that_is_ours() {
    for state in 0..=9 {
        for (name, change) in exits() {
            let mut machine = frozen_machine();
            let (mut bit, mut clock) = (true, true);
            let mut exit = WatchFreezeReadings {
                own_pause_state: Some(state),
                ..frozen_readings(300)
            };
            change(&mut exit);
            let step = machine.step(&exit);
            if let Some(set) = step.write_bit {
                bit = set;
            }
            if let Some(stopped) = step.stop_clock {
                clock = stopped;
            }
            let label = format!("{name} in state {state}");
            let loads_force = name == "load asked";
            if MENU_STATES.contains(&state) && !loads_force {
                assert!(machine.holds_anything(), "{label}");
                bit = false;
                let after_the_close = machine.step(&WatchFreezeReadings {
                    bit_is_set: false,
                    clock_is_stopped: clock,
                    own_pause_state: Some(1),
                    ..exit
                });
                if let Some(stopped) = after_the_close.stop_clock {
                    clock = stopped;
                }
                if let Some(set) = after_the_close.write_bit {
                    bit = set;
                }
            }
            let pair_owed_under_the_menu = loads_force && MENU_STATES.contains(&state);
            assert!(
                pair_owed_under_the_menu || !machine.holds_anything(),
                "{label}"
            );
            assert!(!bit && !clock, "{label}: bit {bit} clock {clock}");
        }
    }
}

#[test]
fn detaching_needs_no_readings_and_does_nothing_when_nothing_is_held() {
    let mut machine = WatchFreeze::default();
    assert_eq!(machine.detach(), WatchFreezeStep::default());
    let mut held = frozen_machine();
    let step = held.detach();
    assert_eq!(step.write_bit, Some(false));
    assert_eq!(step.stop_clock, Some(false));
    assert!(!held.holds_anything());
}

#[test]
fn a_process_exit_touches_nothing_of_the_game_and_an_unload_releases_what_is_held() {
    assert!(!detach_touches_the_game(true));
    assert!(detach_touches_the_game(false));
}

fn blocked_by_a_load(now_ms: u64, request: RequestGlance) -> WatchFreezeReadings {
    WatchFreezeReadings {
        a_load_is_asked: true,
        request,
        ..readings(now_ms, true)
    }
}

#[test]
fn a_freeze_that_does_not_start_says_why_once_per_host_stop_and_again_when_the_reason_changes() {
    let mut machine = WatchFreeze::default();
    machine.step(&readings(0, false));
    let asked = RequestGlance {
        requested_phase_id: 0x200,
        ..RequestGlance::default()
    };
    let first = machine.step(&blocked_by_a_load(100, asked));
    assert!(has_line(&first, "does not freeze: a load is asked for"));
    assert!(has_line(&first, "requested phase 512"));
    let same = machine.step(&blocked_by_a_load(116, asked));
    assert!(same.logs.is_empty());
    let other_readiness = RequestGlance {
        phase_system_state: 5,
        ..asked
    };
    let changed = machine.step(&blocked_by_a_load(132, other_readiness));
    assert!(has_line(&changed, "does not freeze: a load is asked for"));
    let own_pause = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..readings(148, true)
    });
    assert!(has_line(&own_pause, "own pause is open"));
    assert!(has_line(&own_pause, "pause state Some(3)"));
    let elsewhere = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(5),
        ..readings(164, true)
    });
    assert!(has_line(&elsewhere, "outside the menus"));
    let resumed = machine.step(&readings(200, false));
    assert!(!has_line(&resumed, "does not freeze"));
    let again = machine.step(&blocked_by_a_load(300, asked));
    assert!(has_line(&again, "does not freeze: a load is asked for"));
}

#[test]
fn a_freeze_that_runs_or_a_host_that_runs_says_nothing_of_not_freezing() {
    let mut machine = WatchFreeze::default();
    let idle = machine.step(&readings(0, false));
    assert!(idle.logs.is_empty());
    let started = machine.step(&readings(100, true));
    assert!(!has_line(&started, "does not freeze"));
    let steady = machine.step(&frozen_readings(116));
    assert!(steady.logs.is_empty());
    let unlinked = machine.step(&WatchFreezeReadings {
        partner_is_linked: false,
        ..frozen_readings(132)
    });
    assert!(!has_line(&unlinked, "does not freeze"));
}

#[test]
fn a_host_total_lower_than_the_one_seen_before_rebases_the_guest_with_no_late_start() {
    let mut machine = WatchFreeze::default();
    machine.step(&readings(0, false));
    machine.step(&readings(100, true));
    for now_ms in (200..=5_100).step_by(100) {
        machine.step(&frozen_readings(now_ms));
    }
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        host_stop: Some(stop(false, 5_000)),
        ..readings(5_200, false)
    });
    assert!(has_line(&resumed, "the partner resumed"));
    machine.step(&WatchFreezeReadings {
        host_stop: Some(stop(false, 5_000)),
        ..readings(5_300, false)
    });
    let restarted = machine.step(&WatchFreezeReadings {
        host_stop: Some(stop(true, 0)),
        ..readings(6_000, true)
    });
    assert_eq!(restarted.write_bit, Some(true));
    assert_eq!(restarted.stop_clock, Some(true));
    assert!(!has_line(&restarted, "late"));
    assert!(has_line(&restarted, "restarted"));
}

#[test]
fn the_first_world_stop_heard_while_watching_is_logged_once() {
    let mut heard = HostStopHeard::default();
    assert_eq!(heard.hearing_line(false, 0, &[stop(true, 5)]), None);
    assert_eq!(heard.hearing_line(true, 100, &[]), None);
    let line = heard.hearing_line(true, 200, &[stop(true, 300)]);
    assert!(line.is_some_and(|line| line.contains("first world stop") && line.contains("300 ms")));
    assert_eq!(heard.hearing_line(true, 300, &[stop(false, 400)]), None);
    assert_eq!(
        heard.hearing_line(true, 100 + HOST_WORLD_STOP_SILENT_AFTER_MS, &[]),
        None
    );
}

#[test]
fn watching_with_no_world_stop_heard_for_five_seconds_is_logged_once() {
    let mut heard = HostStopHeard::default();
    assert_eq!(heard.hearing_line(true, 1_000, &[]), None);
    assert_eq!(
        heard.hearing_line(true, 1_000 + HOST_WORLD_STOP_SILENT_AFTER_MS - 1, &[]),
        None
    );
    let line = heard.hearing_line(true, 1_000 + HOST_WORLD_STOP_SILENT_AFTER_MS, &[]);
    assert!(line.is_some_and(|line| line.contains("no world stop")));
    assert_eq!(
        heard.hearing_line(true, 1_000 + 2 * HOST_WORLD_STOP_SILENT_AFTER_MS, &[]),
        None
    );
}

#[test]
fn a_freeze_we_start_posts_one_pause_in_and_one_pause_out_and_the_posts_follow_the_games_order() {
    let mut machine = WatchFreeze::default();
    assert_eq!(machine.step(&readings(0, false)).pause_sounds, None);
    let started = machine.step(&readings(100, true));
    assert_eq!(started.pause_sounds, Some(PauseSounds::In));
    for now_ms in [116, 132, 148] {
        assert_eq!(machine.step(&frozen_readings(now_ms)).pause_sounds, None);
    }
    let resumed = machine.step(&WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(5_000, false)
    });
    assert_eq!(resumed.pause_sounds, Some(PauseSounds::Out));
    assert_eq!(machine.step(&readings(5_016, false)).pause_sounds, None);
    assert_eq!(
        PauseSounds::In.posts().map(|post| format!("{post:?}")),
        [
            format!("{:?}", PausePost::BgmMacro(c"BGM_EvPause_In")),
            format!("{:?}", PausePost::ByName(c"core_event_pause_in")),
        ]
    );
    assert_eq!(
        PauseSounds::Out.posts(),
        [
            PausePost::ByName(c"core_event_pause_out"),
            PausePost::BgmMacro(c"BGM_EvPause_Out"),
        ]
    );
}

#[test]
fn a_freeze_we_did_not_start_posts_no_pause_sounds() {
    let mut machine = WatchFreeze::default();
    machine.step(&readings(0, false));
    for now_ms in [100, 116, 132] {
        let step = machine.step(&WatchFreezeReadings {
            own_pause_state: Some(3),
            ..readings(now_ms, true)
        });
        assert_eq!(step.pause_sounds, None);
    }
    let resumed = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..readings(5_000, false)
    });
    assert_eq!(resumed.pause_sounds, None);
    let held_by_the_event_pause = WatchFreeze::default().step(&WatchFreezeReadings {
        event_pause_holds_the_clock: true,
        ..readings(0, true)
    });
    assert_eq!(held_by_the_event_pause.pause_sounds, None);
}

#[test]
fn a_freeze_cut_short_by_a_disconnect_or_a_detach_still_posts_the_out_pair_once() {
    let mut disconnected = frozen_machine();
    let cut = disconnected.step(&WatchFreezeReadings {
        partner_is_linked: false,
        ..frozen_readings(200)
    });
    assert_eq!(cut.pause_sounds, Some(PauseSounds::Out));
    let after = disconnected.step(&WatchFreezeReadings {
        partner_is_linked: false,
        ..readings(216, true)
    });
    assert_eq!(after.pause_sounds, None);

    let mut detached = frozen_machine();
    assert_eq!(detached.detach().pause_sounds, Some(PauseSounds::Out));
    assert_eq!(detached.detach().pause_sounds, None);
}

#[test]
fn a_release_that_waits_for_the_own_pause_posts_the_out_pair_when_it_undoes_and_not_before() {
    let mut machine = frozen_machine();
    let waiting = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..frozen_readings(200)
    });
    assert_eq!(waiting.pause_sounds, None);
    let still_waiting = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        ..readings(216, false)
    });
    assert_eq!(still_waiting.pause_sounds, None);
    let closed = machine.step(&frozen_readings_resumed(600));
    assert_eq!(closed.pause_sounds, Some(PauseSounds::Out));
    assert_eq!(machine.step(&readings(616, false)).pause_sounds, None);
}

#[test]
fn a_load_asked_under_the_own_open_menu_keeps_the_out_pair_owed_until_the_menu_closes() {
    let mut machine = frozen_machine();
    let forced = machine.step(&WatchFreezeReadings {
        own_pause_state: Some(3),
        a_load_is_asked: true,
        ..frozen_readings(200)
    });
    assert_eq!(forced.pause_sounds, None);
    let closed = machine.step(&WatchFreezeReadings {
        a_load_is_asked: true,
        ..frozen_readings_resumed(600)
    });
    assert_eq!(closed.pause_sounds, Some(PauseSounds::Out));
    assert_eq!(machine.step(&readings(616, false)).pause_sounds, None);
}

#[test]
fn the_pause_probe_line_names_the_edge_and_the_scales_or_that_they_are_not_mapped() {
    let mapped = pause_timer_probe_line("the freeze starts", Some([1.5, 0.25]));
    assert!(mapped.contains("the freeze starts"));
    assert!(mapped.contains("+0xA4 (group 3, the story delay timers) 1.5"));
    assert!(mapped.contains("+0xB0 0.25"));
    assert!(pause_timer_probe_line("the freeze ends", None).contains("not mapped"));
}

fn frozen_readings_resumed(now_ms: u64) -> WatchFreezeReadings {
    WatchFreezeReadings {
        bit_is_set: true,
        clock_is_stopped: true,
        ..readings(now_ms, false)
    }
}
