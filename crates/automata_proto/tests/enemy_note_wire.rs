use automata_game::enemies::{EnemyNote, FallbackEnemy};
use automata_game::story_steps::SetSpawnStart;
use automata_proto::{MAX_MESSAGE_BYTES, Message, WireError, decode, encode};

fn fallback(serial: u32) -> FallbackEnemy {
    FallbackEnemy {
        object_id: 0x2_FFFF,
        serial,
        position: [-999_999.0, 999_999.0, 0.5],
        only_one: false,
    }
}

#[test]
fn a_spawn_start_survives_a_round_trip() {
    let message = Message::EnemyNote(EnemyNote::SpawnStart(SetSpawnStart { action: u32::MAX }));
    assert_eq!(decode(&encode(&message).expect("encodes")), Ok(message));
}

#[test]
fn a_full_note_of_fallback_enemies_fits_the_size_limit_and_survives_a_round_trip() {
    let message = Message::EnemyNote(EnemyNote::Fallbacks(
        (0..16).map(|serial| fallback(u32::MAX - serial)).collect(),
    ));
    let bytes = encode(&message).expect("encodes");
    assert!(bytes.len() <= MAX_MESSAGE_BYTES);
    assert_eq!(decode(&bytes), Ok(message));
}

#[test]
fn a_spawn_start_of_no_action_is_refused() {
    let message = Message::EnemyNote(EnemyNote::SpawnStart(SetSpawnStart { action: 0 }));
    assert!(matches!(
        message.validate(),
        Err(WireError::OutOfRange { .. })
    ));
}

#[test]
fn too_many_fallback_enemies_or_a_wild_place_is_refused() {
    let too_many = Message::EnemyNote(EnemyNote::Fallbacks((0..17).map(fallback).collect()));
    assert!(too_many.validate().is_err());
    let mut wild = fallback(0);
    wild.position[1] = f32::NAN;
    assert!(
        Message::EnemyNote(EnemyNote::Fallbacks(vec![wild]))
            .validate()
            .is_err()
    );
    let mut not_an_enemy = fallback(0);
    not_an_enemy.object_id = 0x1;
    assert!(
        Message::EnemyNote(EnemyNote::Fallbacks(vec![not_an_enemy]))
            .validate()
            .is_err()
    );
}
