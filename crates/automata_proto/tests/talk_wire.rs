use automata_proto::{Message, decode, encode};
use kindred_wire::GameMessage;

const TALK_ADVANCE_VARIANT_TAG: u8 = 53;

fn a_talk_advance() -> Message {
    Message::TalkAdvance { count: 3 }
}

#[test]
fn the_talk_advance_message_comes_after_every_existing_variant() {
    let bytes = encode(&a_talk_advance()).expect("encodes");
    assert_eq!(bytes[0], TALK_ADVANCE_VARIANT_TAG);
    assert_eq!(a_talk_advance().kind_name(), "TalkAdvance");
}

#[test]
fn the_talk_advance_message_round_trips() {
    for count in [0, 1, u32::MAX] {
        let message = Message::TalkAdvance { count };
        let bytes = encode(&message).expect("encodes");
        assert_eq!(decode(&bytes).expect("decodes"), message);
    }
}

#[test]
fn the_talk_advance_message_is_relayed_reliable_and_not_latest_wins() {
    let message = a_talk_advance();
    assert!(message.is_relayed());
    assert!(!message.is_latest_wins());
    assert!(!GameMessage::forwarded_to_other_guests(&message));
    assert_eq!(message.validate(), Ok(()));
}
