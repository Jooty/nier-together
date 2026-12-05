use automata_game::enemies::ENTITY_LAYOUT_LEN;
use automata_game::load_gate::StoryPlace;
use automata_game::story_steps::{
    ACTION_DONE_FLAG, ACTION_STARTED_FLAG, StepsMachine, StepsReadings, StoryStepsMode,
    TalkLeftNamed, TalkTargetEntry, entries_holding_the_handle, goal_action_is_running,
    goal_the_talk_belongs_to, talk_left_to_the_host_line,
};
use automata_game::travel::JumpRole;

const HANDLE: u32 = 0x1234_0007;

fn entry_bytes(handle: u32, entry_id: u32) -> Vec<u8> {
    let mut bytes = vec![0u8; ENTITY_LAYOUT_LEN];
    bytes[0x70..0x74].copy_from_slice(&handle.to_le_bytes());
    bytes[0x80..0x84].copy_from_slice(&entry_id.to_le_bytes());
    bytes
}

#[test]
fn a_goal_runs_between_its_start_and_its_done() {
    assert!(goal_action_is_running(ACTION_STARTED_FLAG));
    assert!(!goal_action_is_running(0));
    assert!(!goal_action_is_running(
        ACTION_STARTED_FLAG | ACTION_DONE_FLAG
    ));
}

#[test]
fn the_entries_of_a_handle_are_read_from_the_item_bytes() {
    let mut items = entry_bytes(0x55, 3);
    items.extend(entry_bytes(HANDLE, 9));
    items.extend(vec![0u8; ENTITY_LAYOUT_LEN / 2]);
    assert_eq!(
        entries_holding_the_handle(0x40, &items, HANDLE),
        vec![TalkTargetEntry {
            list_id: 0x40,
            entry_id: 9
        }]
    );
    assert!(entries_holding_the_handle(0x40, &items, 0x99).is_empty());
}

#[test]
fn a_talk_belongs_to_the_goal_that_points_at_its_person() {
    let entries = [TalkTargetEntry {
        list_id: 0x40,
        entry_id: 9,
    }];
    assert_eq!(goal_the_talk_belongs_to(&[4, 9], &entries), Some(9));
    assert_eq!(goal_the_talk_belongs_to(&[4, 5], &entries), None);
    assert_eq!(goal_the_talk_belongs_to(&[], &entries), None);
    assert_eq!(goal_the_talk_belongs_to(&[9], &[]), None);
}

#[test]
fn each_left_talk_is_named_once() {
    let mut named = TalkLeftNamed::default();
    assert!(named.is_new(9));
    assert!(!named.is_new(9));
    assert!(named.is_new(10));
    named.forget_all();
    assert!(named.is_new(9));
}

#[test]
fn the_line_names_the_goal_and_the_entries() {
    let line = talk_left_to_the_host_line(
        9,
        &[TalkTargetEntry {
            list_id: 0x40,
            entry_id: 9,
        }],
    );
    assert!(line.contains("layout entry 9"));
    assert!(line.contains("0x40/9"));
}

#[test]
fn only_a_guest_that_holds_guards_the_talks() {
    for (mode, role, guards) in [
        (StoryStepsMode::On, JumpRole::Guest, true),
        (StoryStepsMode::On, JumpRole::Host, false),
        (StoryStepsMode::Watch, JumpRole::Guest, false),
        (StoryStepsMode::On, JumpRole::Solo, false),
    ] {
        let mut machine = StepsMachine::new(mode);
        machine.step(&StepsReadings {
            role,
            partner_present: true,
            place: StoryPlace::new(0x100, "A"),
            partner_place: StoryPlace::new(0x100, "A"),
            ..StepsReadings::default()
        });
        assert_eq!(machine.guards_talks(), guards, "{mode:?} {role:?}");
    }
}
