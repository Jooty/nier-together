use automata_game::enemy_lead::{MOST_OWN_STARTS_LEARNED, StartAllowList, refused_start_line};

const CLASS: u64 = 0x1_4000_0000;

#[test]
fn only_a_start_the_copy_made_itself_is_allowed() {
    let mut list = StartAllowList::default();
    assert!(list.is_empty());
    list.learn(CLASS, [0x3E8, 1, 2, 3]);
    assert!(list.allows(CLASS, [0x3E8, 1, 2, 3]));
    assert!(!list.allows(CLASS, [0x3E8, 1, 2, 4]));
    assert!(!list.allows(CLASS + 8, [0x3E8, 1, 2, 3]));
    assert_eq!(list.len(), 1);
}

#[test]
fn a_full_list_learns_no_more_and_forgets_on_demand() {
    let mut list = StartAllowList::default();
    for state in 0..MOST_OWN_STARTS_LEARNED as i32 + 5 {
        list.learn(CLASS, [state, 0, 0, 0]);
    }
    assert_eq!(list.len(), MOST_OWN_STARTS_LEARNED);
    assert!(!list.allows(CLASS, [MOST_OWN_STARTS_LEARNED as i32 + 1, 0, 0, 0]));
    list.forget();
    assert!(list.is_empty());
}

#[test]
fn the_refused_line_names_the_enemy_the_start_and_the_count() {
    let line = refused_start_line("layout 0x1 entry 0x2", Some(0xC4_0000), [0x83, 1, 2, 3], 12);
    assert!(line.contains("0x83 1 2 3"));
    assert!(line.contains("layout 0x1 entry 0x2"));
    assert!(line.contains("0xC40000"));
    assert!(line.contains("12 learned"));
}
