#[path = "boss_volley.rs"]
mod boss_volley;
#[path = "character_setting.rs"]
mod character_setting;
#[path = "generator_repair.rs"]
mod generator_repair;
#[path = "join_line.rs"]
mod join_line;
#[path = "late_join.rs"]
mod late_join;
#[path = "log_settings.rs"]
mod log_settings;
#[path = "menu.rs"]
mod menu;
#[path = "net.rs"]
mod net;
#[path = "raw_mouse_setting.rs"]
mod raw_mouse_setting;
#[path = "solo_session_rules.rs"]
mod solo_session_rules;
#[path = "start_setting.rs"]
mod start_setting;
#[path = "talk_follow.rs"]
mod talk_follow;
#[path = "watch_placement.rs"]
mod watch_placement;

use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn every_test_file_is_part_of_the_suite() {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let suite = include_str!("all.rs");
    let missing: BTreeSet<String> = std::fs::read_dir(&tests_dir)
        .expect("tests directory is readable")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| name.strip_suffix(".rs").map(str::to_owned))
        .filter(|name| name != "all" && !suite.contains(&format!("mod {name};")))
        .collect();
    assert!(
        missing.is_empty(),
        "test files missing from tests/all.rs: {missing:?}"
    );
}
