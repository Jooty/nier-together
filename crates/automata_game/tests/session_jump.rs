use automata_game::character::Character;
use automata_game::event_follow::{
    EVENT_SLOT_LOADED_STATE, EVENT_SLOT_PLAYING_STATE, EVENT_SLOT_USED_BIT, EventId, EventSlot,
};
use automata_game::session_jump::{
    SessionJumpAction, SessionJumpCharacters, SessionJumpMachine, SessionJumpOrder,
    SessionJumpOrigin, SessionJumpReadings, SessionJumpRefusal, SubPhaseAction,
    decide_session_jump, landing_company_line, record_of_start_index,
};
use automata_game::start::{ArrivalReadings, ChapterRecord, PlayReadings, StartCall};
use automata_game::story_follow::{
    NO_REQUESTED_PHASE_ID, PHASE_SYSTEM_IDLE_STATE, RequestReadiness, StoryRequest,
};
use automata_game::story_jump::{Landing, StoryJump, SubPhaseTarget, story_jump_by_id};
use automata_game::travel::JumpRole;

fn record(chapter: u8, group: u8, phase_id: i16, name: &str) -> ChapterRecord {
    ChapterRecord {
        chapter,
        group,
        route: 0,
        hero_mask: 1,
        phase_id,
        phase_name: name.to_owned(),
    }
}

fn table() -> Vec<ChapterRecord> {
    vec![
        record(0, 1, 0x100, "opening_Prologue"),
        record(1, 2, 0x200, "first_start"),
        record(2, 3, 0x300, "second_start"),
    ]
}

fn characters() -> SessionJumpCharacters {
    SessionJumpCharacters {
        hero: Character::TwoB,
        partner: Character::NineS,
        route_lead: Character::TwoB,
    }
}

fn readings() -> SessionJumpReadings {
    SessionJumpReadings {
        play: PlayReadings {
            scene_state: 1,
            phase_id: 0x200,
            scene_loaded: 1,
            player_present: true,
        },
        role: JumpRole::Host,
        not_free_reason: None,
        defeat_flow_active: false,
        hero_is_down: false,
        load_under_way: false,
        jump_under_way: false,
    }
}

fn arrival(scene_state: i32, phase_id: i32, held_by: Option<&str>) -> ArrivalReadings {
    ArrivalReadings {
        scene_state,
        phase_id,
        phase_name: "made_up".to_owned(),
        scene_loaded: 1,
        player_present: true,
        player_held_by: held_by.map(str::to_owned),
    }
}

fn begun_machine() -> SessionJumpMachine {
    let mut machine = SessionJumpMachine::default();
    let chosen = record_of_start_index(&table(), 0).expect("index 0 exists");
    machine.begin(&chosen, characters(), SessionJumpOrigin::ThisPlayer, None);
    machine
}

fn machine_accepted_at(now_ms: u64) -> SessionJumpMachine {
    let mut machine = begun_machine();
    assert!(matches!(
        machine.step(0, None).action,
        SessionJumpAction::RunPlan(_)
    ));
    assert!(matches!(
        machine.step(10, None).action,
        SessionJumpAction::TryPhaseStart(_)
    ));
    machine.phase_start_returned(now_ms, true);
    machine
}

#[test]
fn a_start_index_picks_the_record_the_launch_start_picks() {
    let chosen = record_of_start_index(&table(), 0).unwrap();
    assert_eq!(chosen.phase_id, 0x200);
    assert_eq!(record_of_start_index(&table(), 1).unwrap().phase_id, 0x300);
    assert_eq!(record_of_start_index(&table(), 2).unwrap().phase_id, 0x100);
    assert!(record_of_start_index(&table(), 99).is_err());
}

#[test]
fn a_jump_in_a_free_scene_is_allowed_for_a_solo_player_and_the_host() {
    for role in [JumpRole::Solo, JumpRole::Host] {
        let ready = SessionJumpReadings { role, ..readings() };
        assert_eq!(
            decide_session_jump(SessionJumpOrigin::ThisPlayer, &ready),
            Ok(())
        );
    }
}

#[test]
fn only_the_host_asks_and_only_the_guest_follows() {
    let guest = SessionJumpReadings {
        role: JumpRole::Guest,
        ..readings()
    };
    assert_eq!(
        decide_session_jump(SessionJumpOrigin::ThisPlayer, &guest),
        Err(SessionJumpRefusal::OnlyTheHostAsks)
    );
    assert_eq!(
        decide_session_jump(SessionJumpOrigin::TheHostsOrder, &guest),
        Ok(())
    );
    assert_eq!(
        decide_session_jump(SessionJumpOrigin::TheHostsOrder, &readings()),
        Err(SessionJumpRefusal::OnlyTheGuestFollows)
    );
}

#[test]
fn every_unsafe_moment_refuses_the_jump_with_its_reason() {
    let cases = [
        (
            SessionJumpReadings {
                jump_under_way: true,
                ..readings()
            },
            SessionJumpRefusal::JumpUnderWay,
        ),
        (
            SessionJumpReadings {
                load_under_way: true,
                ..readings()
            },
            SessionJumpRefusal::LoadUnderWay,
        ),
        (
            SessionJumpReadings {
                play: PlayReadings {
                    scene_state: 3,
                    ..readings().play
                },
                ..readings()
            },
            SessionJumpRefusal::NotInPlay,
        ),
        (
            SessionJumpReadings {
                defeat_flow_active: true,
                ..readings()
            },
            SessionJumpRefusal::DefeatFlowActive,
        ),
        (
            SessionJumpReadings {
                hero_is_down: true,
                ..readings()
            },
            SessionJumpRefusal::HeroIsDown,
        ),
        (
            SessionJumpReadings {
                not_free_reason: Some("a cutscene".to_owned()),
                ..readings()
            },
            SessionJumpRefusal::PlayerNotFree("a cutscene".to_owned()),
        ),
    ];
    for (blocked, refusal) in cases {
        assert_eq!(
            decide_session_jump(SessionJumpOrigin::ThisPlayer, &blocked),
            Err(refusal)
        );
    }
}

#[test]
fn the_title_is_not_a_place_to_jump_from() {
    let at_title = SessionJumpReadings {
        play: PlayReadings {
            phase_id: 0xF00,
            ..readings().play
        },
        ..readings()
    };
    assert_eq!(
        decide_session_jump(SessionJumpOrigin::ThisPlayer, &at_title),
        Err(SessionJumpRefusal::NotInPlay)
    );
}

#[test]
fn an_idle_machine_does_nothing_and_a_begun_one_runs_the_plan_once_then_the_phase_start() {
    let mut machine = SessionJumpMachine::default();
    assert!(!machine.is_active());
    assert_eq!(machine.step(0, None).action, SessionJumpAction::Nothing);
    let mut machine = begun_machine();
    assert!(machine.is_active());
    let SessionJumpAction::RunPlan(plan) = machine.step(0, None).action else {
        panic!("the first step runs the plan");
    };
    assert!(
        plan.before_phase_start
            .contains(&StartCall::WriteHeroModelId(Character::TwoB.object_id()))
    );
    assert_eq!(plan.phase_start.phase_id, 0x200);
    for now_ms in [10, 20, 30] {
        let SessionJumpAction::TryPhaseStart(call) = machine.step(now_ms, None).action else {
            panic!("the phase start is retried every step");
        };
        assert_eq!(call.phase_id, 0x200);
    }
}

#[test]
fn the_phase_start_is_the_only_call_made_and_only_while_it_is_being_started() {
    let mut machine = machine_accepted_at(20);
    let waiting = arrival(1, 0x200, None);
    for now_ms in [30, 40] {
        let action = machine.step(now_ms, Some(&waiting)).action;
        assert_eq!(action, SessionJumpAction::Nothing);
    }
}

#[test]
fn a_phase_start_that_keeps_returning_zero_for_twenty_seconds_is_abandoned() {
    let mut machine = begun_machine();
    machine.step(0, None);
    assert!(matches!(
        machine.step(10, None).action,
        SessionJumpAction::TryPhaseStart(_)
    ));
    machine.phase_start_returned(15, false);
    let step = machine.step(20_011, None);
    assert_eq!(step.action, SessionJumpAction::Nothing);
    assert!(step.logs.iter().any(|line| line.contains("abandoned")));
    assert!(!machine.is_active());
}

#[test]
fn an_accepted_phase_start_waits_for_arrival_readings() {
    let mut machine = machine_accepted_at(20);
    assert!(machine.wants_arrival_readings());
    let step = machine.step(30, None);
    assert!(!step.landed);
    assert!(machine.is_active());
}

#[test]
fn landing_needs_the_scene_to_have_changed_even_into_the_phase_already_running() {
    let mut machine = machine_accepted_at(20);
    let before_the_change = arrival(1, 0x200, None);
    assert!(!machine.step(30, Some(&before_the_change)).landed);
    let loading = arrival(3, 0x200, Some("not in play"));
    assert!(!machine.step(40, Some(&loading)).landed);
    let step = machine.step(50, Some(&before_the_change));
    assert!(step.landed);
    assert!(step.logs.iter().any(|line| line.contains("landed")));
    assert!(!machine.is_active());
}

#[test]
fn a_new_phase_lands_once_the_player_is_free_however_long_a_cutscene_runs() {
    let mut machine = machine_accepted_at(20);
    machine.step(25, Some(&arrival(3, 0x200, Some("not in play"))));
    assert!(
        !machine
            .step(30, Some(&arrival(1, 0x200, Some("a cutscene"))))
            .landed
    );
    assert!(machine.is_active());
    let step = machine.step(1_000_000, Some(&arrival(1, 0x200, Some("a cutscene"))));
    assert!(!step.landed);
    assert!(machine.is_active());
    assert!(
        machine
            .step(1_000_010, Some(&arrival(1, 0x200, None)))
            .landed
    );
}

#[test]
fn an_arrival_that_never_comes_is_abandoned_after_five_minutes() {
    let mut machine = machine_accepted_at(20);
    let step = machine.step(300_021, Some(&arrival(3, 0x777, Some("not in play"))));
    assert!(step.logs.iter().any(|line| line.contains("abandoned")));
    assert!(!machine.is_active());
}

#[test]
fn a_second_jump_runs_after_the_first_landed_and_is_numbered() {
    let mut machine = machine_accepted_at(20);
    machine.step(30, Some(&arrival(3, 0x200, Some("not in play"))));
    assert!(machine.step(40, Some(&arrival(1, 0x200, None))).landed);
    let chosen = record_of_start_index(&table(), 1).unwrap();
    let logs = machine.begin(
        &chosen,
        characters(),
        SessionJumpOrigin::TheHostsOrder,
        None,
    );
    assert_eq!(machine.number(), 2);
    assert!(logs[0].contains("#2"));
    assert!(logs[0].contains("the host's order"));
}

#[test]
fn a_jump_cannot_begin_while_another_is_under_way() {
    let mut machine = begun_machine();
    let chosen = record_of_start_index(&table(), 1).unwrap();
    let logs = machine.begin(&chosen, characters(), SessionJumpOrigin::ThisPlayer, None);
    assert!(logs[0].contains("still under way"));
    assert_eq!(machine.number(), 1);
}

#[test]
fn a_failed_call_abandons_the_jump_with_its_reason() {
    let mut machine = begun_machine();
    let logs = machine.call_failed("a memory write failed");
    assert!(logs[0].contains("a memory write failed"));
    assert!(!machine.is_active());
}

#[test]
fn the_begin_line_says_no_restore_point_is_made() {
    let mut machine = SessionJumpMachine::default();
    let chosen = record_of_start_index(&table(), 0).unwrap();
    let logs = machine.begin(&chosen, characters(), SessionJumpOrigin::ThisPlayer, None);
    assert!(logs[0].contains("session jump #1"));
    assert!(logs[0].contains("no restore point"));
}

#[test]
fn an_order_names_a_start_index_inside_the_table_only() {
    assert!(SessionJumpOrder::of_start_index(41).is_some());
    assert!(SessionJumpOrder::of_start_index(1024).is_none());
    assert!(SessionJumpOrder::of_start_index(70_000).is_none());
}

#[test]
fn the_landing_line_says_why_no_partner_body_is_made_when_the_partner_watches() {
    let watched = landing_company_line(1, true, true, false);
    assert!(watched.contains("by the watching rule"), "{watched}");
    let plain = landing_company_line(2, true, false, false);
    assert!(plain.contains("not here yet"), "{plain}");
    assert!(plain.starts_with("session jump #2"));
    let present = landing_company_line(3, true, true, true);
    assert!(present.ends_with("present"), "{present}");
    assert!(landing_company_line(4, false, false, false).contains("not linked"));
}

fn readiness(idle: bool, current: &str) -> RequestReadiness {
    RequestReadiness {
        scene_state: 1,
        phase_system_state: if idle { PHASE_SYSTEM_IDLE_STATE } else { 5 },
        requested_phase_id: NO_REQUESTED_PHASE_ID,
        pending_phase_id: 0x100,
        current_phase_id: 0x100,
        pending_name: Some(current.to_owned()),
        current_name: Some(current.to_owned()),
    }
}

fn opening_slot(id: EventId, playing: bool) -> EventSlot {
    EventSlot {
        flags: EVENT_SLOT_USED_BIT,
        id,
        state: if playing {
            EVENT_SLOT_PLAYING_STATE
        } else {
            EVENT_SLOT_LOADED_STATE
        },
    }
}

fn saw_stop() -> StoryJump {
    *story_jump_by_id(60).unwrap()
}

fn saw_target() -> SubPhaseTarget {
    match saw_stop().landing {
        Landing::SubPhaseAfterRecord { sub_phase, .. } => sub_phase,
        other => panic!("{other:?}"),
    }
}

fn landed_machine(origin: SessionJumpOrigin, stop: Option<StoryJump>) -> SessionJumpMachine {
    let mut machine = SessionJumpMachine::default();
    let chosen = record_of_start_index(&table(), 0).unwrap();
    machine.begin(&chosen, characters(), origin, stop);
    machine.step(0, None);
    machine.step(10, None);
    machine.phase_start_returned(20, true);
    machine.step(25, Some(&arrival(3, 0x200, Some("not in play"))));
    assert!(machine.step(30, Some(&arrival(1, 0x200, None))).landed);
    machine
}

fn machine_at_the_boss() -> SessionJumpMachine {
    let mut machine = landed_machine(SessionJumpOrigin::ThisPlayer, Some(saw_stop()));
    let name = saw_target().name;
    machine.step_sub_phase(40, &readiness(true, "00_55_EV"), None);
    machine.step_sub_phase(50, &readiness(true, name), None);
    machine
}

#[test]
fn the_host_asks_for_the_sub_phase_once_after_landing_and_only_when_the_game_can_take_it() {
    let mut machine = landed_machine(SessionJumpOrigin::ThisPlayer, Some(saw_stop()));
    assert!(machine.is_active());
    assert!(machine.wants_sub_phase_readings());
    let busy = machine.step_sub_phase(40, &readiness(false, "00_55_EV"), None);
    assert_eq!(busy.action, SubPhaseAction::Nothing);
    let asked = machine.step_sub_phase(50, &readiness(true, "00_55_EV"), None);
    assert_eq!(
        asked.action,
        SubPhaseAction::Request(StoryRequest::SubPhase {
            id: 0x100,
            name: saw_target().name.to_owned()
        })
    );
    let again = machine.step_sub_phase(60, &readiness(true, "00_55_EV"), None);
    assert_eq!(again.action, SubPhaseAction::Nothing);
}

#[test]
fn the_guest_lands_the_record_and_never_asks_for_the_sub_phase() {
    let machine = landed_machine(SessionJumpOrigin::TheHostsOrder, Some(saw_stop()));
    assert!(!machine.is_active());
    assert!(!machine.wants_sub_phase_readings());
}

#[test]
fn a_jump_without_a_sub_phase_is_idle_at_landing() {
    let machine = landed_machine(SessionJumpOrigin::ThisPlayer, None);
    assert!(!machine.is_active());
}

#[test]
fn the_begin_line_names_the_stop_or_says_the_guest_follows_the_host() {
    let mut machine = SessionJumpMachine::default();
    let chosen = record_of_start_index(&table(), 0).unwrap();
    let host = machine.begin(
        &chosen,
        characters(),
        SessionJumpOrigin::ThisPlayer,
        Some(saw_stop()),
    );
    assert!(
        host[0].contains("stop 60 Factory, first saw"),
        "{}",
        host[0]
    );
    let mut guest_machine = SessionJumpMachine::default();
    let guest = guest_machine.begin(
        &chosen,
        characters(),
        SessionJumpOrigin::TheHostsOrder,
        None,
    );
    assert!(
        guest[0].contains("following the host's jump"),
        "{}",
        guest[0]
    );
}

#[test]
fn the_boss_start_plays_its_opening_event_only_when_the_story_script_did_not() {
    let event = saw_target().opening_event.unwrap();
    let not_playing = [opening_slot(event, false)];
    let mut machine = machine_at_the_boss();
    let early = machine.step_sub_phase(
        2_000,
        &readiness(true, saw_target().name),
        Some(&not_playing),
    );
    assert_eq!(early.action, SubPhaseAction::Nothing);
    let late = machine.step_sub_phase(
        3_050,
        &readiness(true, saw_target().name),
        Some(&not_playing),
    );
    assert_eq!(late.action, SubPhaseAction::PlayEvent(event));
    assert!(!machine.is_active());
    let after = machine.step_sub_phase(
        3_100,
        &readiness(true, saw_target().name),
        Some(&not_playing),
    );
    assert_eq!(after.action, SubPhaseAction::Nothing);

    let playing_with_other_sub = [opening_slot(EventId { sub: 7, ..event }, true)];
    let mut machine = machine_at_the_boss();
    let played = machine.step_sub_phase(
        3_100,
        &readiness(true, saw_target().name),
        Some(&playing_with_other_sub),
    );
    assert_eq!(played.action, SubPhaseAction::Nothing);
    assert!(!machine.is_active());
}

#[test]
fn a_failed_slot_read_never_starts_the_opening_event() {
    let mut machine = machine_at_the_boss();
    let step = machine.step_sub_phase(9_000, &readiness(true, saw_target().name), None);
    assert_eq!(step.action, SubPhaseAction::Nothing);
    assert!(machine.is_active());
}

#[test]
fn a_sub_phase_the_game_never_asked_for_is_abandoned_after_the_limit_from_the_landing() {
    let mut machine = landed_machine(SessionJumpOrigin::ThisPlayer, Some(saw_stop()));
    let step = machine.step_sub_phase(20_031, &readiness(false, "00_55_EV"), None);
    let line = step.logs.join("\n");
    assert!(line.contains("abandoned"), "{line}");
    assert!(line.contains("20000 ms after the landing"), "{line}");
    assert!(!machine.is_active());
}

#[test]
fn a_sub_phase_the_game_never_makes_current_is_abandoned_after_the_limit_from_the_request() {
    let mut machine = landed_machine(SessionJumpOrigin::ThisPlayer, Some(saw_stop()));
    machine.step_sub_phase(40, &readiness(true, "00_55_EV"), None);
    let step = machine.step_sub_phase(20_041, &readiness(true, "00_55_EV"), None);
    let line = step.logs.join("\n");
    assert!(line.contains("abandoned"), "{line}");
    assert!(line.contains("20000 ms after the request"), "{line}");
    assert!(!machine.is_active());
}
