use automata_game::event_follow::{EventId, EventProgress};
use automata_game::load_gate::StoryPlace;
use automata_game::prologue_probes::{
    ActionStart, EVENT_FRAME_LINE_EVERY_MS, EventFrameClock, EventTrace, OwnEventAction,
    action_start_is_always_logged, event_frame_line, flight_mode_line, guest_event_start_line,
    sound_name_hash, sound_post_line,
};

const CRASH_IN: EventId = EventId {
    kind: 0,
    id: 0x10,
    sub: 0,
};

fn progress_of(id: EventId, frame: i32) -> EventProgress {
    EventProgress {
        id,
        frame,
        last_frame: 1_100,
        paused: false,
    }
}

fn playing(id: EventId, frame: i32, now_ms: u64) -> EventTrace {
    let mut trace = EventTrace::new();
    trace.note(Some(progress_of(id, frame)), now_ms);
    trace
}

#[test]
fn an_action_start_line_names_the_id_the_class_the_place_the_clock_and_the_event() {
    let start = ActionStart {
        id: 0x25C2_19AD,
        class_name: "PhaseEventAction",
        event: Some(CRASH_IN),
        event_started_by_data_id_ms_ago: Some(216),
    };
    let place = StoryPlace::new(0x2E, "00_50_A_RobotM_Prologue_STG3");
    assert_eq!(
        start.line(&place, 9_000, &playing(CRASH_IN, 40, 8_990)),
        "probe: action start id 0x25C219AD class PhaseEventAction of event kind 0 id 0x10 sub 0, this copy started that event by its DataId 216 ms ago at 0x2E 00_50_A_RobotM_Prologue_STG3 t=9000 ms; event kind 0 id 0x10 sub 0 plays at frame 40 of 1100"
    );
}

#[test]
fn an_action_start_without_an_event_names_none() {
    let start = ActionStart {
        id: 7,
        class_name: "DelayAction",
        event: None,
        event_started_by_data_id_ms_ago: None,
    };
    let line = start.line(&StoryPlace::new(1, "00_10_A"), 5, &EventTrace::new());
    assert_eq!(
        line,
        "probe: action start id 0x00000007 class DelayAction at 0x1 00_10_A t=5 ms; no event plays"
    );
}

#[test]
fn action_starts_are_always_logged_while_an_event_plays_and_in_the_flight_and_tutorial_stages() {
    let anywhere = StoryPlace::new(1, "00_20_A_Hangar");
    assert!(action_start_is_always_logged(true, &anywhere));
    assert!(!action_start_is_always_logged(false, &anywhere));
    for name in [
        "00_50_A_RobotM_Prologue_STG3",
        "00_60_A_RobotM_Pro_Tutorial",
    ] {
        assert!(action_start_is_always_logged(
            false,
            &StoryPlace::new(1, name)
        ));
    }
}

#[test]
fn the_trace_counts_a_finished_event_for_the_window_and_not_longer() {
    let mut trace = playing(CRASH_IN, 1_099, 1_000);
    trace.note(None, 1_100);
    assert!(!trace.plays());
    assert!(trace.plays_or_played_within(4_000, 3_000));
    assert!(!trace.plays_or_played_within(4_001, 3_000));
    assert_eq!(
        trace.describe(1_600),
        "no event plays, event kind 0 id 0x10 sub 0 was seen 600 ms ago"
    );
}

#[test]
fn a_trace_that_never_saw_an_event_posts_nothing() {
    assert!(!EventTrace::new().plays_or_played_within(0, 3_000));
}

#[test]
fn the_sound_hash_is_the_lowercased_fnv_one_of_the_name() {
    assert_eq!(sound_name_hash(b""), 0x811C_9DC5);
    assert_eq!(sound_name_hash(b"a"), 0x050C_5D7E);
    assert_eq!(
        sound_name_hash(b"Core_Event_Pause_In"),
        sound_name_hash(b"core_event_pause_in")
    );
}

#[test]
fn a_sound_post_line_names_the_name_the_hash_and_the_event() {
    let line = sound_post_line("a", 700, &playing(CRASH_IN, 3, 690));
    assert_eq!(
        line,
        "probe: sound post by name \"a\" hash 0x050C5D7E t=700 ms; event kind 0 id 0x10 sub 0 plays at frame 3 of 1100"
    );
}

#[test]
fn a_flight_mode_line_names_the_mode_the_caller_the_state_and_the_clock() {
    assert_eq!(
        flight_mode_line("robot", Some(0x4F_1234), Some(0x8D), 77),
        "probe: flight unit mode set to robot by the code at rva 0x4F1234, hero state 0x8D, t=77 ms"
    );
    assert_eq!(
        flight_mode_line("fighter", None, None, 78),
        "probe: flight unit mode set to fighter by the code at rva unknown, hero state unread, t=78 ms"
    );
}

#[test]
fn the_guest_start_line_says_whether_its_own_action_stepped() {
    assert_eq!(
        guest_event_start_line(CRASH_IN, OwnEventAction::NotSteppedYet, 5),
        "probe: this copy starts event kind 0 id 0x10 sub 0 by its DataId at t=5 ms; this copy's own script action for it has not stepped yet"
    );
    assert!(
        guest_event_start_line(CRASH_IN, OwnEventAction::SteppedMsAgo(40), 5)
            .ends_with("first stepped 40 ms ago")
    );
}

#[test]
fn an_event_frame_line_carries_the_frame_the_pause_word_and_the_hero_state() {
    assert_eq!(
        event_frame_line(&progress_of(CRASH_IN, 250), Some(4), Some(2), 9),
        "probe: event kind 0 id 0x10 sub 0 at frame 250 of 1100, event paused no, pause word 0x4, hero state 0x2, t=9 ms"
    );
}

#[test]
fn frame_lines_come_every_250_ms_and_only_inside_the_crash_in_events() {
    let mut clock = EventFrameClock::new();
    let inside = progress_of(CRASH_IN, 1);
    assert!(clock.due(1_000, Some(&inside)));
    assert!(!clock.due(1_000 + EVENT_FRAME_LINE_EVERY_MS - 1, Some(&inside)));
    assert!(clock.due(1_000 + EVENT_FRAME_LINE_EVERY_MS, Some(&inside)));
    let chained = progress_of(
        EventId {
            id: 0x11,
            ..CRASH_IN
        },
        1,
    );
    assert!(!clock.due(1_400, Some(&chained)));
    assert!(clock.due(1_500, Some(&chained)));
    let elsewhere = progress_of(
        EventId {
            id: 0x30,
            ..CRASH_IN
        },
        1,
    );
    assert!(!clock.due(5_000, Some(&elsewhere)));
    assert!(!clock.due(5_000, None));
}

#[test]
fn sound_posts_are_always_logged_in_the_crash_in_and_in_the_last_frames_of_any_event() {
    let crash_in = EventId {
        kind: 0,
        id: 0x10,
        sub: 0,
    };
    assert!(playing(crash_in, 5, 0).sound_posts_are_always_logged());
    let other = EventId {
        kind: 0,
        id: 0x77,
        sub: 0,
    };
    let last = 1_100;
    assert!(!playing(other, 0, 0).sound_posts_are_always_logged());
    assert!(playing(other, last, 0).sound_posts_are_always_logged());
    assert!(!EventTrace::new().sound_posts_are_always_logged());
}

#[test]
fn the_trace_names_the_playing_event_only_while_it_plays() {
    let id = EventId {
        kind: 0,
        id: 0x10,
        sub: 0,
    };
    let mut trace = playing(id, 3, 0);
    assert_eq!(trace.playing_id(), Some(id));
    trace.note(None, 10);
    assert_eq!(trace.playing_id(), None);
}
