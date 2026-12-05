use automata_game::partner::{
    POD_PROGRAM_STEP_FUNCTION_START, PodSkillWatch, PodSkillWatchEvent, code_starts_with,
    is_a_pod_skill_state, pod_program_button_is_held,
};

const PLAIN_STATE: i32 = 0x1;
const SKILL_STATE: i32 = 0xA6;

#[test]
fn a_held_button_starts_one_watch_and_nothing_more_while_it_stays_held() {
    let mut watch = PodSkillWatch::new();
    assert_eq!(
        watch.observe(0, true, PLAIN_STATE),
        Some(PodSkillWatchEvent::PressReached)
    );
    assert_eq!(watch.observe(16, true, PLAIN_STATE), None);
}

#[test]
fn an_idle_button_starts_no_watch() {
    let mut watch = PodSkillWatch::new();
    assert_eq!(watch.observe(0, false, PLAIN_STATE), None);
    assert_eq!(watch.observe(500, false, SKILL_STATE), None);
}

#[test]
fn a_skill_state_inside_the_second_is_reported_with_the_wait() {
    let mut watch = PodSkillWatch::new();
    watch.observe(100, true, PLAIN_STATE);
    assert_eq!(
        watch.observe(250, true, SKILL_STATE),
        Some(PodSkillWatchEvent::EnteredSkillState {
            state: SKILL_STATE,
            after_ms: 150
        })
    );
}

#[test]
fn no_skill_state_for_a_second_is_reported_once() {
    let mut watch = PodSkillWatch::new();
    watch.observe(0, true, PLAIN_STATE);
    assert_eq!(watch.observe(999, true, PLAIN_STATE), None);
    assert_eq!(
        watch.observe(1_000, true, PLAIN_STATE),
        Some(PodSkillWatchEvent::StayedOutOfSkillStates { state: PLAIN_STATE })
    );
    assert_eq!(watch.observe(1_016, true, PLAIN_STATE), None);
}

#[test]
fn a_new_press_is_watched_only_after_the_button_was_let_go() {
    let mut watch = PodSkillWatch::new();
    watch.observe(0, true, PLAIN_STATE);
    watch.observe(1_000, true, PLAIN_STATE);
    assert_eq!(watch.observe(1_100, true, PLAIN_STATE), None);
    assert_eq!(watch.observe(1_200, false, PLAIN_STATE), None);
    assert_eq!(
        watch.observe(1_300, true, PLAIN_STATE),
        Some(PodSkillWatchEvent::PressReached)
    );
}

#[test]
fn only_states_a6_to_ab_are_skill_states() {
    assert!(!is_a_pod_skill_state(0xA5));
    assert!(is_a_pod_skill_state(0xA6));
    assert!(is_a_pod_skill_state(0xAB));
    assert!(!is_a_pod_skill_state(0xAC));
}

#[test]
fn the_pod_program_button_is_bit_0x10_of_the_held_word() {
    assert!(pod_program_button_is_held(0x10));
    assert!(pod_program_button_is_held(0x31));
    assert!(!pod_program_button_is_held(0x2F));
}

#[test]
fn the_noted_step_start_is_told_from_a_hooked_one() {
    assert!(code_starts_with(
        &POD_PROGRAM_STEP_FUNCTION_START,
        &POD_PROGRAM_STEP_FUNCTION_START
    ));
    let mut hooked = POD_PROGRAM_STEP_FUNCTION_START;
    hooked[0] = 0xE9;
    assert!(!code_starts_with(&hooked, &POD_PROGRAM_STEP_FUNCTION_START));
}
