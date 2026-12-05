use std::thread;
use std::time::{Duration, Instant};

use automata_game::character::Character;
use automata_game::enemies::{
    EnemyId, EnemySpawn, GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH,
    GENERATOR_SLOT_STATE_ENEMY_MADE, GeneratorPhase, GeneratorRepair, GeneratorSlot,
    GeneratorSpawnsAsk, GeneratorState, GuestGenerators, HostSpawns, ObservedSpawn, RepairGate,
    host_answers_a_spawns_ask_line,
};
use automata_game::exe::ExeVariant;
use automata_hook::net::{AutomataNet, MessageRoute, route_of};
use automata_proto::{Member, Message, PROTOCOL_VERSION, Welcome};
use kindred_hook::net::{LinkPeer, NetState, NetThread};
use kindred_net::{LoopbackNetwork, Transport};

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const HOST_SLOT: u8 = 0;
const GUEST_SLOT: u8 = 1;
const A_GENERATOR: u32 = 0x9A15_C277;
const A_SMALL_ENEMY: u32 = 0x2_0000;
const A_FACING: [f32; 4] = [0.0, 1.5, 0.0, 1.0];
const SETTLED_MS: u64 = GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH;

fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + WAIT_LIMIT;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    false
}

fn welcome(slot: u8, host_name: &str) -> Message {
    Message::Welcome(Welcome {
        version: PROTOCOL_VERSION,
        slot,
        host_name: host_name.to_owned(),
        rules: kindred_wire::SessionRules {
            mode: automata_game::mode::STORY_MODE,
            max_players: 2,
            map: 0,
        },
    })
}

fn member(slot: u8, name: &str) -> Message {
    Message::Member(Member {
        slot,
        name: name.to_owned(),
    })
}

fn host_and_guest() -> (NetThread<AutomataNet>, NetThread<AutomataNet>) {
    let network = LoopbackNetwork::new();
    let host_transport = network.endpoint();
    let mut guest_transport = network.endpoint();
    let host_peer = host_transport.local_peer();
    let guest_peer = guest_transport.local_peer();
    let guest_invite = guest_transport
        .host()
        .expect("the guest's end hosts the link");
    let host = NetThread::spawn(
        AutomataNet::new(Character::TwoB, ExeVariant::Main),
        host_transport,
        LinkPeer {
            invite: Some(guest_invite),
            peer: guest_peer,
            port: 1,
        },
    )
    .expect("the host starts");
    let guest = NetThread::spawn(
        AutomataNet::new(Character::NineS, ExeVariant::Main),
        guest_transport,
        LinkPeer {
            invite: None,
            peer: host_peer,
            port: 2,
        },
    )
    .expect("the guest starts");
    assert!(wait_until(|| {
        host.view().state == NetState::LauncherLinked
            && guest.view().state == NetState::LauncherLinked
    }));
    host.send_to_launcher(welcome(HOST_SLOT, "Mira"));
    host.send_to_launcher(member(GUEST_SLOT, "Odo"));
    guest.send_to_launcher(welcome(GUEST_SLOT, "Mira"));
    guest.send_to_launcher(member(HOST_SLOT, "Mira"));
    assert!(wait_until(|| {
        host.view().state == NetState::Connected
            && guest.view().state == NetState::Connected
            && host.view().partner().is_some()
            && guest.view().partner().is_some()
    }));
    (host, guest)
}

fn taken_one(net: &NetThread<AutomataNet>, wanted: fn(&Message) -> bool) -> Vec<Message> {
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken.extend(net.take_relayed(wanted));
        !taken.is_empty()
    }));
    taken
}

fn place_of(serial: u32) -> [f32; 4] {
    [100.0 + serial as f32 * 3.0, -3.25, 44.0, 1.0]
}

fn id(serial: u32) -> EnemyId {
    EnemyId::Generated {
        generator: A_GENERATOR,
        serial,
    }
}

fn spawn(serial: u32) -> EnemySpawn {
    EnemySpawn {
        generator: A_GENERATOR,
        serial,
        set_index: 2,
        object_id: A_SMALL_ENEMY,
        level: Some(14),
        uses_the_second_set_values: false,
        object_read_variant: 0,
        set_values: [0, 0, 0, 0],
        position: place_of(serial),
        rotation: A_FACING,
    }
}

fn guest_with_made(serials: &[u32]) -> GuestGenerators {
    let mut guest = GuestGenerators::default();
    for serial in serials {
        guest.hear_spawn(spawn(*serial));
        guest.note_added(id(*serial));
    }
    let slots: Vec<GeneratorSlot> = serials
        .iter()
        .map(|serial| GeneratorSlot {
            state: GENERATOR_SLOT_STATE_ENEMY_MADE,
            set_index: 2,
            handle: 0x100 + serial,
            position: place_of(*serial),
            rotation: A_FACING,
        })
        .collect();
    guest.note_slots(A_GENERATOR, &slots);
    guest
}

fn host_with_living(made: u32, gone: &[u32]) -> HostSpawns {
    let mut host = HostSpawns::default();
    for serial in 1..=made {
        host.note(ObservedSpawn {
            generator: A_GENERATOR,
            set_index: 2,
            object_id: A_SMALL_ENEMY,
            level: Some(14),
            uses_the_second_set_values: false,
            object_read_variant: 0,
            set_values: [0, 0, 0, 0],
            handle: 0x100 + serial,
            position: place_of(serial),
            rotation: A_FACING,
        });
    }
    for serial in gone {
        host.note_gone(id(*serial));
    }
    host
}

fn running(spawned: u32) -> GeneratorState {
    GeneratorState {
        generator: A_GENERATOR,
        phase: GeneratorPhase::Spawning,
        spawned,
        counts: None,
    }
}

fn plain_play() -> RepairGate {
    RepairGate {
        here_in_play: true,
        here_paused_or_frozen: false,
        here_in_an_event: false,
        host_in_play: true,
        host_paused: false,
        host_in_an_event: false,
    }
}

fn alive_set_heard_by_the_guest(
    host_net: &NetThread<AutomataNet>,
    guest_net: &NetThread<AutomataNet>,
    host: &mut HostSpawns,
    repair: &mut GeneratorRepair,
) {
    for set in host.alive_sets_to_tell(&[running(5)]) {
        host_net.send_relayed(Message::GeneratorAliveSet(set));
    }
    for message in taken_one(guest_net, |message| {
        matches!(message, Message::GeneratorAliveSet(_))
    }) {
        if let Message::GeneratorAliveSet(set) = message {
            repair.hear_alive_set(0, set);
        }
    }
}

#[test]
fn the_repair_messages_wait_in_the_inbox_for_the_game_thread() {
    let set = Message::GeneratorAliveSet(automata_game::enemies::GeneratorAliveSet {
        state: running(5),
        alive: vec![1],
    });
    let ask = Message::GeneratorSpawnsAsk(GeneratorSpawnsAsk {
        generator: A_GENERATOR,
        serials: vec![1],
    });
    assert_eq!(route_of(&set), MessageRoute::Inbox);
    assert_eq!(route_of(&ask), MessageRoute::Inbox);
}

#[test]
fn a_guest_at_five_alive_and_a_host_at_three_end_at_three_after_one_repair() {
    let (host_net, guest_net) = host_and_guest();
    let mut host = host_with_living(5, &[4, 5]);
    let mut guest = guest_with_made(&[1, 2, 3, 4, 5]);
    let mut repair = GeneratorRepair::default();
    alive_set_heard_by_the_guest(&host_net, &guest_net, &mut host, &mut repair);
    assert!(repair.repairs_due(0, &guest, plain_play()).is_empty());
    let steps = repair.repairs_due(SETTLED_MS, &guest, plain_play());
    assert_eq!(steps.len(), 1);
    println!("{}", steps[0].line);
    guest.take_away_extras(&steps[0].extras);
    assert_eq!(steps[0].ask, None);
    assert_eq!(guest.book_of(A_GENERATOR).alive.len(), 3);
    assert_eq!(host.living().len(), 3);
    assert!(
        repair
            .repairs_due(10 * SETTLED_MS, &guest, plain_play())
            .is_empty()
    );
}

#[test]
fn a_spawn_missing_on_the_guest_is_asked_for_and_arrives() {
    let (host_net, guest_net) = host_and_guest();
    let mut host = host_with_living(3, &[]);
    let mut guest = guest_with_made(&[1, 2]);
    let mut repair = GeneratorRepair::default();
    alive_set_heard_by_the_guest(&host_net, &guest_net, &mut host, &mut repair);
    repair.repairs_due(0, &guest, plain_play());
    let steps = repair.repairs_due(SETTLED_MS, &guest, plain_play());
    let ask = steps[0]
        .ask
        .clone()
        .expect("the guest asks for the spawn it lacks");
    println!("{}", steps[0].line);
    guest_net.send_relayed(Message::GeneratorSpawnsAsk(ask));
    for message in taken_one(&host_net, |message| {
        matches!(message, Message::GeneratorSpawnsAsk(_))
    }) {
        if let Message::GeneratorSpawnsAsk(ask) = message {
            let spawns = host.spawns_asked(&ask);
            let told_again: Vec<u32> = spawns.iter().map(|spawn| spawn.serial).collect();
            println!("{}", host_answers_a_spawns_ask_line(&ask, &told_again));
            for spawn in spawns {
                host_net.send_relayed(Message::EnemySpawned(spawn));
            }
        }
    }
    for message in taken_one(&guest_net, |message| {
        matches!(message, Message::EnemySpawned(_))
    }) {
        if let Message::EnemySpawned(spawn) = message {
            guest.hear_spawn(spawn);
        }
    }
    assert!(guest.holds(id(3)));
    assert_eq!(
        guest.step(A_GENERATOR, &[]).adds,
        vec![spawn(3)],
        "the asked spawn is made through the spawn share"
    );
}
