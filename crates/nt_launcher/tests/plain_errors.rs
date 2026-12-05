use std::fs;

use nt_launcher::app::{KeyboardMouseExt, NierLauncher, OutfitMemoryExt};
use nt_launcher::config::LauncherConfig;
use nt_launcher_core::AUTOMATA;

use crate::late_join::found_card;
use crate::scratch::fresh_dir;

#[test]
fn a_failed_look_change_logs_the_detail_and_shows_only_plain_text() {
    let folder = fresh_dir("plain_error_outfit");
    let mut launcher = NierLauncher::with_config(LauncherConfig::default());
    launcher.profile = &AUTOMATA;
    launcher.game = found_card(&AUTOMATA, &folder).install;
    let game_dir = launcher.game.as_ref().expect("game").game_dir.clone();
    fs::write(
        nt_launcher::outfits::remembered_path(&game_dir),
        "[2b\noutfit = ",
    )
    .expect("written");
    launcher.choose_look(0, automata_game::outfit_look::LookKind::Outfit, None);
    let shown = launcher.log.join("\n");
    let note = launcher.session.outfit_note.clone().unwrap_or_default();
    assert!(note.starts_with("Could not change the look"));
    assert!(shown.contains("Could not change the look"));
    let details = launcher.failures.details();
    assert_eq!(details.len(), 1);
    assert!(details[0].starts_with("change the look: "));
    assert_ne!(details[0], launcher.log[0]);
}
