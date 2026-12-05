#[path = "campaign_start.rs"]
mod campaign_start;
#[path = "closing_session.rs"]
mod closing_session;
#[path = "config.rs"]
mod config;
#[path = "game_link.rs"]
mod game_link;
#[path = "join_link_dialog.rs"]
mod join_link_dialog;
#[path = "join_link_handoff.rs"]
mod join_link_handoff;
#[path = "join_link_parse.rs"]
mod join_link_parse;
#[path = "join_link_registry.rs"]
mod join_link_registry;
#[path = "keyboard_mouse_offer.rs"]
mod keyboard_mouse_offer;
#[path = "late_join.rs"]
mod late_join;
#[path = "lobby.rs"]
mod lobby;
#[path = "logs.rs"]
mod logs;
#[path = "look.rs"]
mod look;
#[path = "outfits.rs"]
mod outfits;
#[path = "plain_errors.rs"]
mod plain_errors;
#[path = "saves.rs"]
mod saves;
#[path = "scale_up_late.rs"]
mod scale_up_late;
#[path = "scratch/mod.rs"]
mod scratch;
#[path = "seat_files.rs"]
mod seat_files;
#[path = "seat_round.rs"]
mod seat_round;
#[path = "seats.rs"]
mod seats;
#[path = "second_copy.rs"]
mod second_copy;
#[path = "stale_hook.rs"]
mod stale_hook;
#[path = "tabs.rs"]
mod tabs;
#[path = "two_copies.rs"]
mod two_copies;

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
        .filter(|name| {
            name != "all" && name != "snapshots" && !suite.contains(&format!("mod {name};"))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "test files missing from tests/all.rs: {missing:?}"
    );
}
