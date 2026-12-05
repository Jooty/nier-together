use automata_game::signal_replay::SignalPost;
use automata_proto::{Message, WireError, decode, encode};
use kindred_wire::GameMessage;

const SIGNAL_POST_VARIANT_TAG: u8 = 51;

fn a_signal() -> Message {
    Message::SignalPost(SignalPost {
        sender: 0x1234,
        hash: 0x26B8_0D1F,
        value: -2,
    })
}

#[test]
fn the_signal_message_comes_after_every_existing_variant_and_round_trips() {
    let message = a_signal();
    let bytes = encode(&message).expect("encodes");
    assert_eq!(bytes[0], SIGNAL_POST_VARIANT_TAG);
    assert_eq!(message.kind_name(), "SignalPost");
    assert_eq!(decode(&bytes).expect("decodes"), message);
}

#[test]
fn the_signal_message_is_relayed_reliable_and_not_latest_wins() {
    let message = a_signal();
    assert!(message.is_relayed());
    assert!(!message.is_latest_wins());
    assert!(!GameMessage::forwarded_to_other_guests(&message));
    assert_eq!(GameMessage::ordered_tick(&message), None);
}

#[test]
fn a_signal_needs_a_sender() {
    let unsent = Message::SignalPost(SignalPost {
        sender: 0,
        hash: 1,
        value: 0,
    });
    assert_eq!(
        unsent.validate(),
        Err(WireError::OutOfRange {
            field: "signal_post",
        })
    );
    assert_eq!(a_signal().validate(), Ok(()));
}
