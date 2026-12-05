use automata_game::partner::NotFree;
use automata_game::talk_follow::{
    GuestTalkPresses, HEARD_PRESS_GOES_STALE_AFTER_MS, HostTalkAdvances,
    MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP, TALK_TRIGGER_ADDRESS_BYTES_LEN,
    TALK_TRIGGER_FUNCTION_START, TalkFrame, TalkRole, TalkState, held_by_the_talk_only,
    mode_word_is_a_talk,
};

const FRAME_MS: u64 = 16;

fn presses_over_frames(
    presses: &mut GuestTalkPresses,
    first_ms: u64,
    frames: u64,
    talk_is_open: bool,
) -> u32 {
    let mut pressed = 0;
    let mut advance_seen = false;
    for frame in 0..frames {
        let step = presses.frame(first_ms + frame * FRAME_MS, talk_is_open, advance_seen);
        advance_seen = step.press_next_frame;
        pressed += u32::from(step.press_next_frame);
    }
    pressed
}

#[test]
fn the_host_counts_each_frame_that_held_an_advance_once() {
    let mut host = HostTalkAdvances::default();
    assert_eq!(host.frame(false), None);
    assert_eq!(host.frame(true), Some(1));
    assert_eq!(host.frame(false), None);
    assert_eq!(host.frame(true), Some(2));
    assert_eq!(host.frame(true), Some(3));
}

#[test]
fn three_host_advances_make_three_one_frame_presses_on_a_guest_with_a_talk_open() {
    let mut host = HostTalkAdvances::default();
    let mut guest = GuestTalkPresses::default();
    let mut told = Vec::new();
    for _ in 0..3 {
        told.extend(host.frame(true));
    }
    for count in told {
        guest.hear(count, 0);
    }
    assert_eq!(presses_over_frames(&mut guest, 0, 10, true), 3);
    assert_eq!(presses_over_frames(&mut guest, 200, 10, true), 0);
}

#[test]
fn a_press_is_one_frame_long_each() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(1, 0);
    guest.hear(2, 0);
    let first = guest.frame(0, true, false);
    let second = guest.frame(FRAME_MS, true, first.press_next_frame);
    assert!(first.press_next_frame && second.press_next_frame);
    let third = guest.frame(2 * FRAME_MS, true, second.press_next_frame);
    assert!(!third.press_next_frame);
}

#[test]
fn no_press_is_injected_without_a_talk_open() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(3, 0);
    assert_eq!(presses_over_frames(&mut guest, 0, 20, false), 0);
}

#[test]
fn a_press_waits_for_the_talk_and_then_is_made_once() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(1, 0);
    assert_eq!(presses_over_frames(&mut guest, 0, 10, false), 0);
    assert_eq!(presses_over_frames(&mut guest, 160, 10, true), 1);
}

#[test]
fn a_repeated_count_adds_nothing() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(1, 0);
    guest.hear(2, 0);
    guest.hear(2, 0);
    assert_eq!(presses_over_frames(&mut guest, 0, 10, true), 2);
    guest.hear(3, 400);
    assert_eq!(presses_over_frames(&mut guest, 400, 10, true), 1);
}

#[test]
fn a_press_that_finds_no_talk_for_too_long_is_dropped_with_a_line() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(1, 0);
    guest.hear(2, 0);
    let step = guest.frame(HEARD_PRESS_GOES_STALE_AFTER_MS + 1, true, false);
    assert!(!step.press_next_frame);
    assert_eq!(step.logs.len(), 1);
    assert!(step.logs[0].contains("2 advance(s)"));
    assert_eq!(
        presses_over_frames(&mut guest, HEARD_PRESS_GOES_STALE_AFTER_MS + 100, 10, true),
        0
    );
}

#[test]
fn the_guest_logs_its_own_advances_beside_the_hosts_count() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(1, 0);
    let injected = guest.frame(0, true, false);
    assert!(injected.press_next_frame);
    assert!(injected.logs[0].contains("1 injected of the host's 1"));
    let after = guest.frame(FRAME_MS, true, true);
    assert!(after.logs.is_empty());
    guest.hear(2, 2 * FRAME_MS);
    let second = guest.frame(3 * FRAME_MS, true, false);
    assert!(second.logs[0].contains("2 injected of the host's 2; this game saw 1 advances"));
}

#[test]
fn a_guest_that_joins_late_presses_once_for_the_first_message_not_for_the_running_total() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(41, 0);
    assert_eq!(presses_over_frames(&mut guest, 0, 20, true), 1);
    guest.hear(42, 400);
    assert_eq!(presses_over_frames(&mut guest, 400, 10, true), 1);
}

#[test]
fn a_host_whose_count_restarted_is_followed_from_its_first_advance() {
    let mut guest = GuestTalkPresses::default();
    for count in 1..=5 {
        guest.hear(count, 0);
    }
    assert_eq!(presses_over_frames(&mut guest, 0, 20, true), 5);
    guest.hear(1, 1_000);
    assert_eq!(presses_over_frames(&mut guest, 1_000, 10, true), 1);
    guest.hear(2, 1_200);
    assert_eq!(presses_over_frames(&mut guest, 1_200, 10, true), 1);
}

#[test]
fn a_jump_in_the_count_larger_than_a_catch_up_presses_once() {
    let mut guest = GuestTalkPresses::default();
    guest.hear(10, 0);
    assert_eq!(presses_over_frames(&mut guest, 0, 20, true), 1);
    guest.hear(10 + MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP + 1, 400);
    assert_eq!(presses_over_frames(&mut guest, 400, 20, true), 1);
    guest.hear(
        10 + MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP + 1 + MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP,
        800,
    );
    assert_eq!(
        presses_over_frames(&mut guest, 800, 40, true),
        MOST_ADVANCES_ONE_MESSAGE_CAN_CATCH_UP
    );
}

const TALK_MODE: i32 = 4;
const MENU_MODE: i32 = 5;

fn frame_of<'a>(
    role: TalkRole,
    now_ms: u64,
    advance_seen: bool,
    told: &'a [u32],
    watching: bool,
    mode_word: i32,
) -> TalkFrame<'a> {
    TalkFrame {
        role,
        now_ms,
        advance_seen,
        told,
        watching,
        mode_word,
    }
}

fn guest_presses(told_per_frame: &[&[u32]], watching: bool, mode_word: i32) -> u32 {
    let mut state = TalkState::default();
    let mut pressed = 0;
    let mut press_in_flight = false;
    for (index, told) in told_per_frame.iter().enumerate() {
        let frame = frame_of(
            TalkRole::Guest,
            index as u64 * FRAME_MS,
            press_in_flight,
            told,
            watching,
            mode_word,
        );
        let result = state.frame(frame);
        press_in_flight = result.press_next_frame;
        pressed += u32::from(result.press_next_frame);
    }
    pressed
}

#[test]
fn a_watching_guest_with_a_talk_mode_word_presses_for_each_advance_heard() {
    let frames: [&[u32]; 6] = [&[1], &[], &[2], &[], &[3], &[]];
    assert_eq!(guest_presses(&frames, true, TALK_MODE), 3);
}

#[test]
fn a_guest_presses_nothing_when_it_does_not_watch_or_its_mode_word_is_not_a_talk() {
    let frames: [&[u32]; 4] = [&[1], &[2], &[], &[]];
    assert_eq!(guest_presses(&frames, false, TALK_MODE), 0);
    assert_eq!(guest_presses(&frames, true, 0), 0);
    assert_eq!(guest_presses(&frames, true, MENU_MODE), 0);
}

#[test]
fn a_host_with_a_partner_tells_each_advance_and_a_host_alone_tells_nothing() {
    let mut host = TalkState::default();
    let told = host.frame(frame_of(
        TalkRole::HostWithPartner,
        0,
        true,
        &[],
        false,
        TALK_MODE,
    ));
    assert_eq!(told.tell_advance, Some(1));
    assert!(!told.press_next_frame);
    let none = host.frame(frame_of(
        TalkRole::HostWithPartner,
        16,
        false,
        &[],
        false,
        TALK_MODE,
    ));
    assert_eq!(none.tell_advance, None);
    let mut solo = TalkState::default();
    let alone = solo.frame(frame_of(TalkRole::Other, 0, true, &[1], true, TALK_MODE));
    assert_eq!(alone, Default::default());
}

#[test]
fn only_the_talk_values_of_the_mode_word_count_as_a_talk() {
    assert!(mode_word_is_a_talk(4));
    assert!(mode_word_is_a_talk(2));
    assert!(!mode_word_is_a_talk(0));
    assert!(!mode_word_is_a_talk(5));
}

#[test]
fn a_hold_is_the_talk_only_when_the_mode_word_shows_a_talk_and_no_event_plays_here() {
    let talk = Some(NotFree::ControllerStoppingMode(4));
    assert!(held_by_the_talk_only(talk, false));
    assert!(!held_by_the_talk_only(talk, true));
    assert!(!held_by_the_talk_only(
        Some(NotFree::ControllerStoppingMode(5)),
        false
    ));
    assert!(!held_by_the_talk_only(
        Some(NotFree::SceneInputOffBit),
        false
    ));
    assert!(!held_by_the_talk_only(None, false));
}

#[test]
fn the_noted_function_start_is_the_verified_flag_test_with_no_second_argument() {
    assert_eq!(TALK_TRIGGER_ADDRESS_BYTES_LEN, 6);
    assert_eq!(
        TALK_TRIGGER_FUNCTION_START,
        [
            0x00, 0x02, 0x00, 0x00, // the rest of the first instruction's operand
            0x4C, 0x8B, 0xC1, // mov r8, rcx
            0x74, 0x0E, // je out
            0x8B, 0x41, 0x6C, // mov eax, [rcx+0x6C]
            0x85, 0x01, // test [rcx], eax
            0xB8, 0x00, 0x00, 0x00, 0x00, // mov eax, 0
            0x0F, 0x95, 0xC0, // setne al
            0xC3, // ret
        ]
    );
}
