use automata_game::signal_replay::{
    MOST_SIGNAL_SENDERS_LEARNED, ObservedPost, SIGNAL_KEY_BYTES, SIGNAL_STATE_READ_BYTES,
    SignalPost, SignalRelay,
};
use automata_game::story_steps::ACTION_DONE_STATE_HASH;

const SCENE_OBJECT: u64 = 0x1234_5678_9ABC;
const NAME_POINTER: u64 = 0xDEAD_BEEF;

fn key_of(sender: u32) -> [u8; SIGNAL_KEY_BYTES] {
    let mut key = [0_u8; SIGNAL_KEY_BYTES];
    key[..8].copy_from_slice(&SCENE_OBJECT.to_le_bytes());
    key[8..12].copy_from_slice(&sender.to_le_bytes());
    key
}

fn state_of(hash: u32, name: u64, value: i32) -> [u8; SIGNAL_STATE_READ_BYTES] {
    let mut state = [0_u8; SIGNAL_STATE_READ_BYTES];
    state[..4].copy_from_slice(&hash.to_le_bytes());
    state[8..16].copy_from_slice(&name.to_le_bytes());
    state[0x10..0x14].copy_from_slice(&value.to_le_bytes());
    state
}

fn post(sender: u32, hash: u32, name: u64, value: i32) -> ObservedPost {
    ObservedPost::from_bytes(key_of(sender), &state_of(hash, name, value), false)
}

#[test]
fn a_post_is_read_from_the_keys_and_states_bytes() {
    let observed = post(0x42, 0x77, NAME_POINTER, -3);
    assert_eq!(observed.sender(), 0x42);
    assert_eq!(observed.hash, 0x77);
    assert_eq!(observed.name, NAME_POINTER);
    assert_eq!(observed.value, -3);
    assert_eq!(
        observed.as_signal(),
        SignalPost {
            sender: 0x42,
            hash: 0x77,
            value: -3
        }
    );
}

#[test]
fn only_a_story_sorted_senders_free_standing_signal_is_told() {
    let signal = post(0x42, 0x77, NAME_POINTER, 0);
    assert!(signal.is_told_by_the_host(true));
    assert!(!signal.is_told_by_the_host(false));

    let echo = ObservedPost::from_bytes(key_of(0x42), &state_of(0x77, 0, 0), true);
    assert!(!echo.is_told_by_the_host(true));

    assert!(!post(0x42, ACTION_DONE_STATE_HASH, 0, 0).is_told_by_the_host(true));
    assert!(!post(0, 0x77, 0, 0).is_told_by_the_host(true));
}

#[test]
fn a_told_signal_replays_through_the_key_and_name_this_copy_learned() {
    let mut relay = SignalRelay::default();
    let told = SignalPost {
        sender: 0x42,
        hash: 0x77,
        value: 5,
    };
    assert_eq!(relay.replay_of(&told), None);

    relay.learn(&post(0x42, 0x10, 0, 0));
    let without_name = relay.replay_of(&told).expect("the sender is known");
    assert_eq!(without_name.key, key_of(0x42));
    assert_eq!(without_name.name, 0);

    relay.learn(&post(0x99, 0x77, NAME_POINTER, 0));
    let replay = relay.replay_of(&told).expect("the sender is known");
    assert_eq!(replay.name, NAME_POINTER);
    let state = replay.state_bytes();
    assert_eq!(state[..4], 0x77_u32.to_le_bytes());
    assert_eq!(state[8..16], NAME_POINTER.to_le_bytes());
    assert_eq!(state[0x10..0x14], 5_i32.to_le_bytes());
    assert!(state[0x14..].iter().all(|byte| *byte == 0));
}

#[test]
fn a_forgotten_sender_is_not_replayed_until_it_posts_again() {
    let mut relay = SignalRelay::default();
    let told = SignalPost {
        sender: 7,
        hash: 1,
        value: 0,
    };
    relay.learn(&post(7, 1, 0, 0));
    assert!(relay.knows_sender(7));
    relay.forget_sender(7);
    assert_eq!(relay.replay_of(&told), None);
    relay.learn(&post(7, 1, 0, 0));
    relay.forget_every_sender();
    assert!(!relay.knows_sender(7));
}

#[test]
fn the_learned_senders_are_capped_and_the_oldest_goes_first() {
    let mut relay = SignalRelay::default();
    for sender in 1..=u32::try_from(MOST_SIGNAL_SENDERS_LEARNED).expect("fits") + 1 {
        relay.learn(&post(sender, 1, 0, 0));
    }
    assert!(!relay.knows_sender(1));
    assert!(relay.knows_sender(2));
}

#[test]
fn each_sender_and_hash_pair_is_logged_once_until_the_place_changes() {
    let mut relay = SignalRelay::default();
    assert!(relay.is_new_for_the_log(1, 2));
    assert!(!relay.is_new_for_the_log(1, 2));
    assert!(relay.is_new_for_the_log(1, 3));
    relay.forget_every_sender();
    assert!(relay.is_new_for_the_log(1, 2));
}
