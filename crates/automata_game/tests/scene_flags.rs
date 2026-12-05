use automata_game::scene_flags::{
    SCENE_FLAG_PART_NAME_BYTES, SceneFlagsMachine, SceneFlagsPart, SceneFlagsReadings,
    flag_is_kept_local, flag_name_is_valid, parts_of,
};
use automata_game::travel::JumpRole;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn readings(role: JumpRole, now_ms: u64, heard: Vec<SceneFlagsPart>) -> SceneFlagsReadings {
    SceneFlagsReadings {
        now_ms,
        role,
        partner_present: true,
        heard,
    }
}

fn host_tells(host: &mut SceneFlagsMachine, now_ms: u64, flags: &[&str]) -> Vec<SceneFlagsPart> {
    assert!(host.wants_local_names(now_ms, JumpRole::Host));
    host.step(
        &readings(JumpRole::Host, now_ms, Vec::new()),
        Some(&names(flags)),
    )
    .sends
}

#[test]
fn the_prefixes_of_one_machine_or_character_stay_local() {
    for name in ["Buddy/2B", "PL/x", "DLC_a", "playgo_x", "auto/y"] {
        assert!(flag_is_kept_local(name), "{name}");
    }
    assert!(!flag_is_kept_local("q010_DONE"));
    assert!(!flag_is_kept_local("Route/A"));
}

#[test]
fn a_flag_name_is_short_and_printable() {
    assert!(flag_name_is_valid("q010_DONE"));
    assert!(!flag_name_is_valid(""));
    assert!(!flag_name_is_valid("has space"));
    assert!(!flag_name_is_valid(&"x".repeat(49)));
}

#[test]
fn a_long_list_is_cut_into_parts_that_fit_one_message() {
    let list: Vec<String> = (0..200).map(|index| format!("q{index:03x}_DONE")).collect();
    let parts = parts_of(3, &list);
    assert!(parts.len() > 1);
    let mut joined = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        assert!(part.is_valid());
        assert_eq!(usize::from(part.part), index);
        assert_eq!(usize::from(part.parts), parts.len());
        let bytes: usize = part.names.iter().map(|name| name.len() + 1).sum();
        assert!(bytes <= SCENE_FLAG_PART_NAME_BYTES);
        joined.extend(part.names.clone());
    }
    assert_eq!(joined, list);
    assert!(parts_of(1, &[]).is_empty());
}

#[test]
fn the_host_tells_a_changed_list_at_once_and_an_unchanged_one_every_five_seconds() {
    let mut host = SceneFlagsMachine::default();
    assert!(!host_tells(&mut host, 0, &["q010_DONE", "Buddy/2B"]).is_empty());
    assert!(!host.wants_local_names(500, JumpRole::Host));
    assert!(host_tells(&mut host, 1_000, &["q010_DONE"]).is_empty());
    assert!(host_tells(&mut host, 4_000, &["q010_DONE"]).is_empty());
    let resent = host_tells(&mut host, 5_000, &["q010_DONE"]);
    assert_eq!(resent[0].round, 2);
    let changed = host_tells(&mut host, 6_000, &["q010_DONE", "Route/A"]);
    assert_eq!(changed[0].round, 3);
}

#[test]
fn the_host_never_tells_a_flag_that_stays_local() {
    let mut host = SceneFlagsMachine::default();
    let sent = host_tells(&mut host, 0, &["Buddy/2B", "auto/x", "q010_DONE"]);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].names, names(&["q010_DONE"]));
}

#[test]
fn the_guest_sets_what_it_lacks_the_moment_the_list_is_whole() {
    let mut guest = SceneFlagsMachine::default();
    let list: Vec<String> = (0..120).map(|index| format!("q{index:03x}_DONE")).collect();
    let parts = parts_of(1, &list);
    assert!(parts.len() > 1);
    let first = guest.step(&readings(JumpRole::Guest, 0, vec![parts[0].clone()]), None);
    assert!(first.set.is_empty());
    assert!(!guest.wants_local_names(0, JumpRole::Guest));
    let rest = guest.step(&readings(JumpRole::Guest, 10, parts[1..].to_vec()), None);
    assert!(rest.set.is_empty());
    assert!(guest.wants_local_names(10, JumpRole::Guest));
    let local = names(&["q000_DONE", "q001_DONE"]);
    let applied = guest.step(&readings(JumpRole::Guest, 20, Vec::new()), Some(&local));
    assert_eq!(applied.set.len(), 64);
    assert!(!applied.set.contains(&"q000_DONE".to_owned()));
    assert!(applied.clear.is_empty());
    assert!(!guest.wants_local_names(30, JumpRole::Guest));
}

#[test]
fn a_flag_goes_only_after_three_host_lists_lack_it() {
    let mut guest = SceneFlagsMachine::default();
    let local = names(&["q010_DONE", "q020_DONE", "own_only"]);
    for round in 1..=3u32 {
        let part = SceneFlagsPart {
            round,
            part: 0,
            parts: 1,
            names: names(&["q010_DONE", "q020_DONE"]),
        };
        guest.step(
            &readings(JumpRole::Guest, u64::from(round), vec![part]),
            None,
        );
        let step = guest.step(
            &readings(JumpRole::Guest, u64::from(round), Vec::new()),
            Some(&local),
        );
        assert!(step.set.is_empty());
        if round < 3 {
            assert!(step.clear.is_empty(), "round {round}");
        } else {
            assert_eq!(step.clear, names(&["own_only"]));
        }
    }
}

#[test]
fn a_list_under_half_the_guests_removes_nothing() {
    let mut guest = SceneFlagsMachine::default();
    let local: Vec<String> = (0..10).map(|index| format!("q{index:03x}_DONE")).collect();
    for round in 1..=5u32 {
        let part = SceneFlagsPart {
            round,
            part: 0,
            parts: 1,
            names: names(&["q000_DONE"]),
        };
        guest.step(
            &readings(JumpRole::Guest, u64::from(round), vec![part]),
            None,
        );
        let step = guest.step(
            &readings(JumpRole::Guest, u64::from(round), Vec::new()),
            Some(&local),
        );
        assert!(step.clear.is_empty());
    }
}

#[test]
fn a_repeated_or_older_round_is_not_applied_twice() {
    let mut guest = SceneFlagsMachine::default();
    let part = SceneFlagsPart {
        round: 4,
        part: 0,
        parts: 1,
        names: names(&["q010_DONE"]),
    };
    guest.step(&readings(JumpRole::Guest, 0, vec![part.clone()]), None);
    guest.step(&readings(JumpRole::Guest, 1, Vec::new()), Some(&[]));
    guest.step(&readings(JumpRole::Guest, 2, vec![part]), None);
    assert!(!guest.wants_local_names(2, JumpRole::Guest));
}

#[test]
fn a_solo_copy_and_a_lost_link_do_nothing_and_forget() {
    let mut machine = SceneFlagsMachine::default();
    let part = SceneFlagsPart {
        round: 1,
        part: 0,
        parts: 1,
        names: names(&["q010_DONE"]),
    };
    machine.step(&readings(JumpRole::Guest, 0, vec![part]), None);
    assert!(machine.wants_local_names(0, JumpRole::Guest));
    let alone = SceneFlagsReadings {
        partner_present: false,
        ..readings(JumpRole::Guest, 1, Vec::new())
    };
    assert_eq!(machine.step(&alone, Some(&[])), Default::default());
    assert!(!machine.wants_local_names(1, JumpRole::Guest));
}
