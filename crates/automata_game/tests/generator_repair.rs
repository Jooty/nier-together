use automata_game::enemies::{
    EnemyId, EnemySpawn, GENERATOR_REPAIR_IS_TRIED_AGAIN_AFTER_MS,
    GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH, GENERATOR_SLOT_STATE_ENEMY_MADE,
    GeneratorAliveSet, GeneratorPhase, GeneratorRepair, GeneratorSlot, GeneratorSpawnsAsk,
    GeneratorState, GuestGenerators, HeldStartCounts, HostSpawns, MostHeldStarts, ObservedSpawn,
    RepairGate, held_back_starts_line,
};

const A_GENERATOR: u32 = 0x9A15_C277;
const A_SMALL_ENEMY: u32 = 0x2_0000;
const A_FACING: [f32; 4] = [0.0, 1.5, 0.0, 1.0];
const SETTLED_MS: u64 = GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH;

fn place_of(serial: u32) -> [f32; 4] {
    [100.0 + serial as f32 * 3.0, -3.25, 44.0, 1.0]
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

fn id(serial: u32) -> EnemyId {
    EnemyId::Generated {
        generator: A_GENERATOR,
        serial,
    }
}

fn state(spawned: u32) -> GeneratorState {
    GeneratorState {
        generator: A_GENERATOR,
        phase: GeneratorPhase::Spawning,
        spawned,
        counts: None,
    }
}

fn hosts_set(alive: &[u32]) -> GeneratorAliveSet {
    GeneratorAliveSet {
        state: state(5),
        alive: alive.to_vec(),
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

#[test]
fn the_guests_two_extra_enemies_are_taken_away_in_one_repair() {
    let mut guest = guest_with_made(&[1, 2, 3, 4, 5]);
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    assert!(repair.repairs_due(0, &guest, plain_play()).is_empty());
    let steps = repair.repairs_due(SETTLED_MS, &guest, plain_play());
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].extras, vec![id(4), id(5)]);
    assert_eq!(steps[0].ask, None);
    guest.take_away_extras(&steps[0].extras);
    assert_eq!(
        guest
            .book_of(A_GENERATOR)
            .alive
            .into_iter()
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(
        guest.made_and_gone_on_the_host(),
        vec![(id(4), 0x104), (id(5), 0x105)]
    );
}

#[test]
fn a_spawn_the_guest_lacks_is_asked_of_the_host() {
    let guest = guest_with_made(&[1, 2]);
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    repair.repairs_due(0, &guest, plain_play());
    let steps = repair.repairs_due(SETTLED_MS, &guest, plain_play());
    assert_eq!(
        steps[0].ask,
        Some(GeneratorSpawnsAsk {
            generator: A_GENERATOR,
            serials: vec![3],
        })
    );
    assert!(steps[0].extras.is_empty());
}

#[test]
fn no_repair_runs_in_the_settle_time_after_a_spawn_or_a_death() {
    let guest = guest_with_made(&[1, 2, 3, 4, 5]);
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    repair.repairs_due(0, &guest, plain_play());
    repair.note_spawn_or_death(A_GENERATOR, SETTLED_MS - 1);
    assert!(
        repair
            .repairs_due(SETTLED_MS, &guest, plain_play())
            .is_empty()
    );
    assert!(
        repair
            .repairs_due(2 * SETTLED_MS - 2, &guest, plain_play())
            .is_empty()
    );
    assert_eq!(
        repair
            .repairs_due(2 * SETTLED_MS - 1, &guest, plain_play())
            .len(),
        1
    );
}

#[test]
fn no_repair_runs_while_a_spawn_of_the_generator_is_being_made_here() {
    let mut guest = guest_with_made(&[1, 2, 3, 4]);
    guest.hear_spawn(spawn(5));
    guest.note_added(id(5));
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    repair.repairs_due(0, &guest, plain_play());
    assert!(guest.book_of(A_GENERATOR).being_made);
    assert!(
        repair
            .repairs_due(10 * SETTLED_MS, &guest, plain_play())
            .is_empty()
    );
}

#[test]
fn no_repair_runs_while_either_copy_loads_is_paused_or_plays_an_event() {
    let guest = guest_with_made(&[1, 2, 3, 4, 5]);
    let closed = [
        RepairGate {
            here_in_play: false,
            ..plain_play()
        },
        RepairGate {
            here_paused_or_frozen: true,
            ..plain_play()
        },
        RepairGate {
            here_in_an_event: true,
            ..plain_play()
        },
        RepairGate {
            host_in_play: false,
            ..plain_play()
        },
        RepairGate {
            host_paused: true,
            ..plain_play()
        },
        RepairGate {
            host_in_an_event: true,
            ..plain_play()
        },
    ];
    for gate in closed {
        let mut repair = GeneratorRepair::default();
        repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
        repair.repairs_due(0, &guest, gate);
        assert!(
            repair.repairs_due(SETTLED_MS, &guest, gate).is_empty(),
            "{gate:?}"
        );
    }
}

#[test]
fn a_generator_is_repaired_again_only_after_its_rest() {
    let guest = guest_with_made(&[1, 2, 3, 4, 5]);
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    repair.repairs_due(0, &guest, plain_play());
    assert_eq!(
        repair.repairs_due(SETTLED_MS, &guest, plain_play()).len(),
        1
    );
    let rested_at_ms = SETTLED_MS + GENERATOR_REPAIR_IS_TRIED_AGAIN_AFTER_MS;
    assert!(
        repair
            .repairs_due(rested_at_ms - 1, &guest, plain_play())
            .is_empty()
    );
    assert_eq!(
        repair.repairs_due(rested_at_ms, &guest, plain_play()).len(),
        1
    );
}

#[test]
fn matching_sets_need_no_repair() {
    let guest = guest_with_made(&[1, 2, 3]);
    let mut repair = GeneratorRepair::default();
    repair.hear_alive_set(0, hosts_set(&[1, 2, 3]));
    assert!(
        repair
            .repairs_due(10 * SETTLED_MS, &guest, plain_play())
            .is_empty()
    );
}

#[test]
fn the_host_tells_an_alive_set_once_until_its_spawns_change() {
    let mut host = host_with_living(5, &[4, 5]);
    assert_eq!(
        host.alive_sets_to_tell(&[state(5)]),
        vec![GeneratorAliveSet {
            state: state(5),
            alive: vec![1, 2, 3],
        }]
    );
    assert!(host.alive_sets_to_tell(&[state(5)]).is_empty());
    host.note_gone(id(3));
    assert_eq!(host.alive_sets_to_tell(&[state(5)])[0].alive, vec![1, 2]);
    let not_started = GeneratorState {
        phase: GeneratorPhase::NotStarted,
        ..state(0)
    };
    assert!(host.alive_sets_to_tell(&[not_started]).is_empty());
}

#[test]
fn the_host_tells_again_only_the_asked_spawns_it_still_has() {
    let host = host_with_living(5, &[4]);
    let told = host.spawns_asked(&GeneratorSpawnsAsk {
        generator: A_GENERATOR,
        serials: vec![3, 4],
    });
    assert_eq!(
        told.iter().map(|spawn| spawn.serial).collect::<Vec<_>>(),
        vec![3]
    );
}

#[test]
fn the_held_back_starts_line_names_the_enemy_that_repeats_most() {
    let mut counts = HeldStartCounts::new();
    for body in [0x20, 0x10, 0x20, 0x30, 0x20, 0x10] {
        counts.note(body);
    }
    assert_eq!(counts.take_most(), Some((0x20, 3)));
    assert_eq!(counts.take_most(), None);
    let placed = EnemyId::Placed {
        layout: 0x1237_A64D,
        entry: 0x4,
    };
    assert_eq!(
        held_back_starts_line(
            60,
            2,
            Some(MostHeldStarts {
                enemy: Some(placed),
                starts: 58,
            })
        ),
        "enemies: in the last two seconds 60 own state starts were held back; most of them by layout 0x1237A64D entry 0x4 (58 times) and 2 player targets replaced"
    );
    assert_eq!(
        held_back_starts_line(3, 0, None),
        "enemies: in the last two seconds 3 own state starts were held back and 0 player targets replaced"
    );
}
