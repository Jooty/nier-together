use replicant_proto::{
    EnemyId, MAX_PING_COORDINATE_ABS, Message, WireError, WorldPingNote, decode, encode,
};

const WORLD_PING_TAG_FIRST_BYTE: u8 = 134;

fn a_ping(point: [f32; 3]) -> Message {
    Message::WorldPing(WorldPingNote {
        phase: 0x100,
        point,
        target: Some(EnemyId {
            group: 3,
            ordinal: 4,
        }),
    })
}

#[test]
fn the_world_ping_message_comes_after_every_older_variant() {
    let bytes = encode(&a_ping([1.0, 2.0, 3.0])).expect("encodes");
    assert_eq!(bytes[0], WORLD_PING_TAG_FIRST_BYTE);
    assert_eq!(a_ping([0.0; 3]).kind_name(), "WorldPing");
}

#[test]
fn a_world_ping_round_trips_with_and_without_a_target() {
    let followed = a_ping([1.5, -2.0, 3.25]);
    assert_eq!(
        decode(&encode(&followed).expect("encodes")).expect("decodes"),
        followed
    );
    let loose = Message::WorldPing(WorldPingNote {
        phase: 7,
        point: [0.0, 1.0, 2.0],
        target: None,
    });
    assert_eq!(
        decode(&encode(&loose).expect("encodes")).expect("decodes"),
        loose
    );
}

#[test]
fn a_world_ping_is_relayed_and_not_latest_wins() {
    let message = a_ping([1.0, 2.0, 3.0]);
    assert!(message.is_relayed());
    assert!(!message.is_latest_wins());
}

#[test]
fn a_world_ping_with_a_nan_far_coordinate_or_bad_target_is_refused() {
    let refused = Err(WireError::OutOfRange {
        field: "world_ping",
    });
    assert_eq!(a_ping([f32::NAN, 0.0, 0.0]).validate(), refused);
    assert_eq!(a_ping([0.0, f32::INFINITY, 0.0]).validate(), refused);
    assert_eq!(
        a_ping([0.0, 0.0, MAX_PING_COORDINATE_ABS * 2.0]).validate(),
        refused
    );
    assert_eq!(a_ping([10.0, 0.0, -300.0]).validate(), Ok(()));
    let bad_target = Message::WorldPing(WorldPingNote {
        phase: 1,
        point: [0.0; 3],
        target: Some(EnemyId {
            group: u16::MAX - 1,
            ordinal: 0,
        }),
    });
    assert!(bad_target.validate().is_err());
}
