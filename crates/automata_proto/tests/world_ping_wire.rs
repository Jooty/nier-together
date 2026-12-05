use automata_game::enemies::EnemyId;
use automata_game::pings::PingNote;
use automata_proto::{Message, WireError, decode, encode};
use kindred_wire::GameMessage;

const WORLD_PING_VARIANT_TAG: u8 = 46;

fn a_ping(point: [f32; 3]) -> Message {
    Message::WorldPing(PingNote {
        phase_id: 0x100,
        point,
        target: Some(EnemyId::Placed {
            layout: 0x11,
            entry: 0x22,
        }),
    })
}

#[test]
fn the_world_ping_message_comes_after_every_existing_variant() {
    let bytes = encode(&a_ping([1.0, 2.0, 3.0])).expect("encodes");
    assert_eq!(bytes[0], WORLD_PING_VARIANT_TAG);
    assert_eq!(a_ping([0.0; 3]).kind_name(), "WorldPing");
}

#[test]
fn a_world_ping_round_trips_with_and_without_a_target() {
    let followed = a_ping([1.5, -2.0, 3.25]);
    assert_eq!(
        decode(&encode(&followed).expect("encodes")).expect("decodes"),
        followed
    );
    let loose = Message::WorldPing(PingNote {
        phase_id: 7,
        point: [0.0, 1.0, 2.0],
        target: None,
    });
    assert_eq!(
        decode(&encode(&loose).expect("encodes")).expect("decodes"),
        loose
    );
}

#[test]
fn a_world_ping_is_relayed_and_reaches_the_other_guests() {
    let message = a_ping([1.0, 2.0, 3.0]);
    assert!(message.is_relayed());
    assert!(!message.is_latest_wins());
    assert!(GameMessage::forwarded_to_other_guests(&message));
}

#[test]
fn a_world_ping_with_a_nan_or_far_coordinate_is_refused() {
    let refused = Err(WireError::OutOfRange {
        field: "world_ping",
    });
    assert_eq!(a_ping([f32::NAN, 0.0, 0.0]).validate(), refused);
    assert_eq!(a_ping([0.0, f32::INFINITY, 0.0]).validate(), refused);
    assert_eq!(a_ping([0.0, 0.0, 1.0e9]).validate(), refused);
    assert_eq!(a_ping([10.0, 0.0, -300.0]).validate(), Ok(()));
}
