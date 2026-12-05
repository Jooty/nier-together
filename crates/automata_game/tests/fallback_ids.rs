use automata_game::enemies::{
    EnemyId, FALLBACK_ENEMIES_ARE_TOLD_AGAIN_AFTER_MS, FALLBACK_ENEMIES_IN_ONE_NOTE,
    FALLBACK_NOTE_LASTS_MS, FALLBACK_PAIRS_WITHIN_METRES, FallbackCandidate, FallbackEnemy,
    FallbackGuest, FallbackHost, PairedBy,
};

const OBJECT: u32 = 0x2_0010;
const OTHER_OBJECT: u32 = 0x2_0020;

fn candidate(handle: u32, object_id: u32, x: f32) -> FallbackCandidate {
    FallbackCandidate {
        handle,
        object_id,
        position: [x, 0.0, 0.0],
    }
}

fn fallback_id(object_id: u32, serial: u32) -> EnemyId {
    EnemyId::Fallback { object_id, serial }
}

#[test]
fn the_host_numbers_enemies_per_object_and_keeps_a_number_while_the_enemy_stands() {
    let mut host = FallbackHost::default();
    let first = host.step(
        0,
        &[
            candidate(1, OBJECT, 0.0),
            candidate(2, OBJECT, 5.0),
            candidate(3, OTHER_OBJECT, 9.0),
        ],
    );
    assert_eq!(
        first.ids,
        vec![
            (1, fallback_id(OBJECT, 0)),
            (2, fallback_id(OBJECT, 1)),
            (3, fallback_id(OTHER_OBJECT, 0)),
        ]
    );
    let second = host.step(10, &[candidate(2, OBJECT, 6.0), candidate(4, OBJECT, 1.0)]);
    assert_eq!(
        second.ids,
        vec![(2, fallback_id(OBJECT, 1)), (4, fallback_id(OBJECT, 2))]
    );
}

#[test]
fn the_host_tells_at_once_for_a_new_enemy_and_again_after_a_while() {
    let mut host = FallbackHost::default();
    let candidates = [candidate(1, OBJECT, 0.0)];
    let first = host.step(0, &candidates);
    assert_eq!(first.notes.len(), 1);
    assert!(first.notes[0][0].only_one);
    assert!(host.step(100, &candidates).notes.is_empty());
    let again = host.step(FALLBACK_ENEMIES_ARE_TOLD_AGAIN_AFTER_MS, &candidates);
    assert_eq!(again.notes.len(), 1);
    let with_new = host.step(
        FALLBACK_ENEMIES_ARE_TOLD_AGAIN_AFTER_MS + 1,
        &[candidate(1, OBJECT, 0.0), candidate(2, OBJECT, 0.0)],
    );
    assert_eq!(with_new.notes.len(), 1);
    assert!(with_new.notes[0].iter().all(|enemy| !enemy.only_one));
}

#[test]
fn a_long_list_is_told_in_notes_that_each_fit_the_wire() {
    let mut host = FallbackHost::default();
    let candidates: Vec<FallbackCandidate> = (1..=40)
        .map(|handle| candidate(handle, OBJECT, handle as f32))
        .collect();
    let step = host.step(0, &candidates);
    assert!(step.notes.len() >= 3);
    assert!(
        step.notes
            .iter()
            .all(|note| note.len() <= FALLBACK_ENEMIES_IN_ONE_NOTE)
    );
    assert_eq!(step.notes.iter().map(Vec::len).sum::<usize>(), 40);
}

fn told(object_id: u32, serial: u32, x: f32, only_one: bool) -> FallbackEnemy {
    FallbackEnemy {
        object_id,
        serial,
        position: [x, 0.0, 0.0],
        only_one,
    }
}

#[test]
fn the_only_enemy_of_its_object_pairs_at_any_distance() {
    let mut guest = FallbackGuest::default();
    guest.hear(0, &[told(OBJECT, 0, 0.0, true)]);
    let step = guest.step(1, &[candidate(7, OBJECT, 5_000.0)]);
    assert_eq!(step.ids, vec![(7, fallback_id(OBJECT, 0))]);
    assert_eq!(step.new_pairs[0].by, PairedBy::OnlyOneOfItsObject);
}

#[test]
fn an_enemy_that_is_not_the_only_one_pairs_only_within_the_distance() {
    let mut guest = FallbackGuest::default();
    guest.hear(
        0,
        &[told(OBJECT, 0, 0.0, false), told(OBJECT, 1, 400.0, false)],
    );
    let far = guest.step(
        1,
        &[candidate(7, OBJECT, FALLBACK_PAIRS_WITHIN_METRES + 10.0)],
    );
    assert!(far.ids.is_empty());
    let near = guest.step(
        2,
        &[candidate(7, OBJECT, FALLBACK_PAIRS_WITHIN_METRES - 10.0)],
    );
    assert_eq!(near.ids, vec![(7, fallback_id(OBJECT, 0))]);
    assert_eq!(near.new_pairs[0].by, PairedBy::Nearest);
}

#[test]
fn each_enemy_pairs_with_the_nearest_told_one_and_no_two_share_a_pair() {
    let mut guest = FallbackGuest::default();
    guest.hear(
        0,
        &[told(OBJECT, 0, 0.0, false), told(OBJECT, 1, 100.0, false)],
    );
    let step = guest.step(1, &[candidate(8, OBJECT, 90.0), candidate(9, OBJECT, 10.0)]);
    assert_eq!(
        step.ids,
        vec![(8, fallback_id(OBJECT, 1)), (9, fallback_id(OBJECT, 0))]
    );
}

#[test]
fn a_pair_is_kept_while_its_enemy_stands_and_freed_when_it_is_gone() {
    let mut guest = FallbackGuest::default();
    guest.hear(0, &[told(OBJECT, 0, 0.0, true)]);
    guest.step(1, &[candidate(7, OBJECT, 3.0)]);
    let later = guest.step(FALLBACK_NOTE_LASTS_MS * 3, &[candidate(7, OBJECT, 900.0)]);
    assert_eq!(later.ids, vec![(7, fallback_id(OBJECT, 0))]);
    assert!(later.new_pairs.is_empty());
    let gone = guest.step(FALLBACK_NOTE_LASTS_MS * 3 + 1, &[]);
    assert!(gone.ids.is_empty());
}

#[test]
fn a_told_enemy_nobody_pairs_with_is_forgotten_after_its_note_lapses() {
    let mut guest = FallbackGuest::default();
    guest.hear(0, &[told(OBJECT, 0, 0.0, true)]);
    guest.step(FALLBACK_NOTE_LASTS_MS, &[]);
    let late = guest.step(FALLBACK_NOTE_LASTS_MS + 1, &[candidate(7, OBJECT, 1.0)]);
    assert!(late.ids.is_empty());
}

#[test]
fn an_enemy_of_another_object_never_pairs() {
    let mut guest = FallbackGuest::default();
    guest.hear(0, &[told(OBJECT, 0, 0.0, true)]);
    assert!(
        guest
            .step(1, &[candidate(7, OTHER_OBJECT, 0.0)])
            .ids
            .is_empty()
    );
}
