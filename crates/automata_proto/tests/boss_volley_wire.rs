use automata_game::enemies::EnemyId;
use automata_proto::{Message, decode, encode};
use kindred_wire::GameMessage;

const BOSS_VOLLEY_VARIANT_TAG: u8 = 54;
const FIRST_BOSS_LAYOUT: u32 = 0x0F5D_BB7A;
const FIRST_BOSS_ENTRY: u32 = 0x0999_05DE;
const VOLLEYS_PER_SECOND_IN_A_BURST: usize = 4;
const MOST_BYTES_PER_SECOND_FOR_ONE_BOSS: usize = 48;

fn a_volley_of_the_first_boss() -> Message {
    Message::BossVolley {
        id: EnemyId::Placed {
            layout: FIRST_BOSS_LAYOUT,
            entry: FIRST_BOSS_ENTRY,
        },
    }
}

#[test]
fn the_boss_volley_message_comes_after_the_talk_advance() {
    let bytes = encode(&a_volley_of_the_first_boss()).expect("encodes");
    assert_eq!(bytes[0], BOSS_VOLLEY_VARIANT_TAG);
    assert_eq!(a_volley_of_the_first_boss().kind_name(), "BossVolley");
}

#[test]
fn the_boss_volley_message_round_trips() {
    for id in [
        EnemyId::Placed {
            layout: FIRST_BOSS_LAYOUT,
            entry: FIRST_BOSS_ENTRY,
        },
        EnemyId::Generated {
            generator: 7,
            serial: u32::MAX,
        },
    ] {
        let message = Message::BossVolley { id };
        let bytes = encode(&message).expect("encodes");
        assert_eq!(decode(&bytes).expect("decodes"), message);
    }
}

#[test]
fn the_boss_volley_message_is_relayed_reliable_and_not_latest_wins() {
    let message = a_volley_of_the_first_boss();
    assert!(message.is_relayed());
    assert!(!message.is_latest_wins());
    assert!(!GameMessage::forwarded_to_other_guests(&message));
    assert_eq!(message.validate(), Ok(()));
}

#[test]
fn one_boss_in_a_burst_costs_under_fifty_bytes_a_second() {
    let bytes = encode(&a_volley_of_the_first_boss()).expect("encodes");
    assert!(bytes.len() * VOLLEYS_PER_SECOND_IN_A_BURST <= MOST_BYTES_PER_SECOND_FOR_ONE_BOSS);
}
