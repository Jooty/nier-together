use automata_game::story_jump::{
    Landing, OPEN_STORY_JUMPS, PressOutcome, menu_label, press_outcome, story_jump_by_id,
};

#[test]
fn the_open_jumps_are_listed_in_id_order_from_10_to_140_in_steps_of_10() {
    let ids: Vec<u32> = OPEN_STORY_JUMPS.iter().map(|jump| jump.id).collect();
    assert_eq!(ids, (1..=14).map(|n| n * 10).collect::<Vec<_>>());
}

#[test]
fn every_name_has_a_place_first_and_is_unique() {
    let mut names: Vec<&str> = OPEN_STORY_JUMPS.iter().map(|jump| jump.name).collect();
    assert!(names.iter().all(|name| name.contains(", ")));
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), OPEN_STORY_JUMPS.len());
}

#[test]
fn the_landing_of_each_row_is_the_one_the_list_names() {
    let landings: Vec<(u32, Option<usize>)> = OPEN_STORY_JUMPS
        .iter()
        .filter_map(|jump| match jump.landing {
            Landing::NewGame => Some((jump.id, None)),
            Landing::ChapterRecord(record) | Landing::SubPhaseAfterRecord { record, .. } => {
                Some((jump.id, Some(record)))
            }
            Landing::NotReady(_) => None,
        })
        .collect();
    assert_eq!(
        landings,
        [
            (10, None),
            (40, Some(2)),
            (50, Some(2)),
            (60, Some(2)),
            (70, Some(4)),
            (100, Some(5)),
            (120, Some(6)),
            (140, Some(8)),
        ]
    );
}

#[test]
fn the_rows_that_need_reverse_engineering_show_as_not_ready() {
    let not_ready: Vec<u32> = OPEN_STORY_JUMPS
        .iter()
        .filter(|jump| menu_label(jump).ends_with("(not ready)"))
        .map(|jump| jump.id)
        .collect();
    assert_eq!(not_ready, [20, 30, 80, 90, 110, 130]);
}

#[test]
fn a_not_ready_row_does_nothing_and_says_why() {
    let jump = story_jump_by_id(20).unwrap();
    let outcome = press_outcome(jump, Some(3));
    assert!(outcome.is_err_and(|text| text.starts_with("not ready: ")));
}

#[test]
fn a_chapter_row_asks_for_a_session_jump_to_its_start_index() {
    let outcome = press_outcome(story_jump_by_id(120).unwrap(), Some(41)).unwrap();
    assert_eq!(
        outcome,
        PressOutcome::SessionJump {
            start_index: 41,
            jump: *story_jump_by_id(120).unwrap()
        }
    );
}

#[test]
fn a_chapter_row_before_the_table_is_read_is_refused() {
    assert!(press_outcome(story_jump_by_id(120).unwrap(), None).is_err());
}

#[test]
fn the_first_row_is_the_new_game_and_needs_no_index() {
    let Ok(PressOutcome::Said(text)) = press_outcome(story_jump_by_id(10).unwrap(), None) else {
        panic!("the new game row only says how to start it");
    };
    assert!(text.contains("new_game"));
}

#[test]
fn an_unknown_id_is_not_a_jump() {
    assert!(story_jump_by_id(150).is_none());
}

#[test]
fn the_first_saw_lands_record_2_then_asks_for_the_boss_sub_phase() {
    let jump = story_jump_by_id(60).unwrap();
    let Landing::SubPhaseAfterRecord { record, sub_phase } = jump.landing else {
        panic!("{:?}", jump.landing);
    };
    assert_eq!(record, 2);
    assert_eq!(sub_phase.name, "00_70_A_RobotM_Pro_ArmBoss_1st");
    assert!(sub_phase.opening_event.is_some());
    assert_eq!(
        press_outcome(jump, Some(7)).unwrap(),
        PressOutcome::SessionJump {
            start_index: 7,
            jump: *jump
        }
    );
    assert!(press_outcome(jump, None).is_err());
}

#[test]
fn every_sub_phase_name_fits_the_games_name_buffer() {
    for jump in OPEN_STORY_JUMPS {
        if let Landing::SubPhaseAfterRecord { sub_phase, .. } = jump.landing {
            assert!(sub_phase.name.len() <= 31, "{}", sub_phase.name);
        }
    }
}
