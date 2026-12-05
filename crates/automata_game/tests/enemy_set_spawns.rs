use automata_game::story_steps::{
    ACTION_DONE_STATE_HASH, ENEMY_SET_SPAWN_DELAY_STATE_HASH, ENEMY_SET_SPAWN_START_WAITS_MS,
    ENEMY_SET_SPAWN_STATE_HASH, ENEMY_SET_WAIT_STATE_HASH, MOST_SET_SPAWN_STARTS_WAITING,
    SetSpawnFollow, SetSpawnStart, SetStateLook, StepSort, step_class_table,
};

const SET: u32 = 0x77;

fn look(state_hash: Option<u32>) -> [SetStateLook; 1] {
    [SetStateLook {
        id: SET,
        state_hash,
    }]
}

#[test]
fn the_enemy_set_area_class_is_in_the_table_as_an_area_class() {
    let row = step_class_table()
        .iter()
        .find(|row| row.name == "EnemySetArea")
        .expect("the table holds EnemySetArea");
    assert_eq!(row.sort, StepSort::Area);
}

#[test]
fn a_set_in_its_wait_is_moved_once() {
    let mut follow = SetSpawnFollow::default();
    follow.hear(0, &SetSpawnStart { action: SET });
    let step = follow.step(10, &look(Some(ENEMY_SET_WAIT_STATE_HASH)));
    assert_eq!(step.start, vec![SET]);
    assert!(
        follow
            .step(20, &look(Some(ENEMY_SET_WAIT_STATE_HASH)))
            .start
            .is_empty()
    );
}

#[test]
fn a_set_not_loaded_or_not_yet_waiting_is_waited_for() {
    let mut follow = SetSpawnFollow::default();
    follow.hear(0, &SetSpawnStart { action: SET });
    assert!(follow.step(10, &look(None)).start.is_empty());
    assert!(follow.step(20, &look(Some(0))).start.is_empty());
    assert_eq!(follow.ids_waiting(), vec![SET]);
    let step = follow.step(30, &look(Some(ENEMY_SET_WAIT_STATE_HASH)));
    assert_eq!(step.start, vec![SET]);
}

#[test]
fn a_set_that_already_spawns_or_is_over_needs_nothing() {
    for hash in [
        ENEMY_SET_SPAWN_DELAY_STATE_HASH,
        ENEMY_SET_SPAWN_STATE_HASH,
        ACTION_DONE_STATE_HASH,
    ] {
        let mut follow = SetSpawnFollow::default();
        follow.hear(0, &SetSpawnStart { action: SET });
        let step = follow.step(10, &look(Some(hash)));
        assert!(step.start.is_empty());
        assert_eq!(step.logs.len(), 1);
        assert!(follow.ids_waiting().is_empty());
    }
}

#[test]
fn a_set_that_never_waits_is_dropped_after_the_wait_limit() {
    let mut follow = SetSpawnFollow::default();
    follow.hear(5, &SetSpawnStart { action: SET });
    assert!(
        follow
            .step(ENEMY_SET_SPAWN_START_WAITS_MS + 4, &look(None))
            .logs
            .is_empty()
    );
    let dropped = follow.step(ENEMY_SET_SPAWN_START_WAITS_MS + 5, &look(None));
    assert_eq!(dropped.logs.len(), 1);
    assert!(follow.ids_waiting().is_empty());
}

#[test]
fn a_start_heard_twice_waits_once_and_the_list_is_capped() {
    let mut follow = SetSpawnFollow::default();
    follow.hear(0, &SetSpawnStart { action: SET });
    follow.hear(1, &SetSpawnStart { action: SET });
    assert_eq!(follow.ids_waiting(), vec![SET]);
    for action in 1..=(MOST_SET_SPAWN_STARTS_WAITING as u32 + 10) {
        follow.hear(2, &SetSpawnStart { action });
    }
    assert_eq!(follow.ids_waiting().len(), MOST_SET_SPAWN_STARTS_WAITING);
}
