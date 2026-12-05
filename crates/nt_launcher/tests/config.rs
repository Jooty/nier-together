use std::collections::BTreeMap;
use std::path::PathBuf;

use kindred_launcher_core::config::open_config_home;
use nt_launcher::config::{APP_DIR_NAME, NierSettings};
use nt_launcher::game_link::{StartChoice, StartSetting};
use nt_launcher_core::{KeyboardMouseFixes, LauncherScale, REPLICANT};

use crate::scratch::fresh_dir;

type LauncherConfig = nt_launcher::config::LauncherConfig<NierSettings>;

#[test]
fn game_folder_override_survives_a_save_and_load() {
    let dir = fresh_dir("config_roundtrip");
    let path = dir.join("nested/launcher.toml");
    let config = LauncherConfig {
        game_dir: Some(PathBuf::from("/games/nier")),
        check_for_updates: false,
        update_url: Some("http://localhost/test/manifest.json".to_owned()),
        send_logs: false,
        install_id: Some("0123456789abcdef0123456789abcdef".to_owned()),
        game_dirs: BTreeMap::from([("made-up".to_owned(), PathBuf::from("/games/other"))]),
        motion: false,
        scale: LauncherScale::Large,
        game_settings: BTreeMap::new(),
        game: NierSettings {
            player_name: Some("Ayla".to_owned()),
            show_distance: true,
            show_ping: false,
            keep_running: false,
            event_log: true,
            show_names: false,
            show_party_frame: true,
            enemy_health_percent: 100,
            enemy_damage_percent: 20,
            any_look_allowed: true,
            start: StartSetting {
                choice: StartChoice::Slot,
                index: 3,
                slot: 2,
                story_allowed: true,
            },
            character_ids: BTreeMap::from([("made-up".to_owned(), "red".to_owned())]),
            keyboard_mouse: KeyboardMouseFixes {
                on: true,
                asked: true,
            },
            open_join_links: false,
        },
    };
    config.save(&path).unwrap();
    assert_eq!(LauncherConfig::load(&path), config);
}

#[test]
fn the_scale_survives_a_restart() {
    let dir = fresh_dir("config_scale");
    let path = dir.join("launcher.toml");
    let config = LauncherConfig {
        scale: LauncherScale::Large,
        ..LauncherConfig::default()
    };
    config.save(&path).unwrap();
    assert_eq!(LauncherConfig::load(&path).scale, LauncherScale::Large);
    assert_eq!(LauncherConfig::parse("").scale, LauncherScale::Medium);
}

#[test]
fn motion_is_on_until_it_is_turned_off() {
    assert!(LauncherConfig::default().motion);
    assert!(LauncherConfig::parse("").motion);
    assert!(!LauncherConfig::parse("motion = false").motion);
}

#[test]
fn missing_or_broken_config_gives_the_default() {
    let dir = fresh_dir("config_broken");
    assert_eq!(
        LauncherConfig::load(&dir.join("none.toml")),
        LauncherConfig::default()
    );
    assert_eq!(
        LauncherConfig::parse("game_dir = [1"),
        LauncherConfig::default()
    );
}

#[test]
fn empty_override_writes_no_key() {
    assert_eq!(LauncherConfig::default().render().trim(), "");
}

#[test]
fn the_shared_settings_default_to_the_games_own_defaults() {
    let config = LauncherConfig::default();
    assert!(config.game.keep_running && config.game.event_log);
    assert!(config.game.show_names && config.game.show_party_frame);
    assert!(!config.game.show_distance && !config.game.show_ping);
}

#[test]
fn a_config_file_without_the_new_keys_reads_as_all_defaults() {
    assert_eq!(
        LauncherConfig::parse("show_ping = true\n"),
        LauncherConfig {
            game: NierSettings {
                show_ping: true,
                ..NierSettings::default()
            },
            ..LauncherConfig::default()
        }
    );
}

#[test]
fn settings_map_to_what_the_game_is_told() {
    let mut config = LauncherConfig::default();
    config
        .game
        .take_player_settings(nt_launcher_core::PlayerSettings {
            keep_running: false,
            event_log: false,
        });
    assert!(!config.game.player_settings(false).keep_running);
    assert!(config.game.player_settings(true).keep_running);
    assert!(!config.game.player_settings(false).event_log);
}

#[test]
fn the_display_settings_are_host_options_not_player_settings() {
    let mut config = LauncherConfig::default();
    config
        .game
        .take_session_options(nt_launcher_core::SessionOptions {
            show_names: true,
            show_party_frame: true,
            show_distance: true,
            show_ping: true,
            ..nt_launcher_core::SessionOptions::default()
        });
    assert!(config.game.session_options().show_distance && config.game.session_options().show_ping);
}

#[test]
fn enemy_difficulty_defaults_to_sixty_and_ten_and_leaves_no_key() {
    let config = LauncherConfig::default();
    assert_eq!(config.game.session_options().enemy_health_percent, 60);
    assert_eq!(config.game.session_options().enemy_damage_percent, 10);
    let text = config.render();
    assert!(!text.contains("enemy_health_percent"));
    assert!(!text.contains("enemy_damage_percent"));
}

#[test]
fn the_any_look_switch_is_off_by_default_and_leaves_no_key() {
    let config = LauncherConfig::default();
    assert!(!config.game.session_options().any_look_allowed);
    assert!(!config.render().contains("any_look_allowed"));
}

#[test]
fn the_any_look_switch_is_saved_and_read_back_like_the_other_lobby_rules() {
    let mut config = LauncherConfig::default();
    config
        .game
        .take_session_options(nt_launcher_core::SessionOptions {
            any_look_allowed: true,
            ..nt_launcher_core::SessionOptions::default()
        });
    assert!(config.game.session_options().any_look_allowed);
    let text = config.render();
    assert!(text.contains("any_look_allowed = true"));
    assert!(
        LauncherConfig::parse(&text)
            .game
            .session_options()
            .any_look_allowed
    );
}

#[test]
fn enemy_difficulty_is_capped_when_the_game_reports_too_much() {
    let mut config = LauncherConfig::default();
    config
        .game
        .take_session_options(nt_launcher_core::SessionOptions {
            enemy_health_percent: 9000,
            enemy_damage_percent: 9000,
            ..nt_launcher_core::SessionOptions::default()
        });
    assert_eq!(config.game.enemy_health_percent, 300);
    assert_eq!(config.game.enemy_damage_percent, 50);
}

#[test]
fn a_body_stored_by_an_older_launcher_is_ignored_and_dropped() {
    let config = LauncherConfig::parse("player_name = \"Ayla\"\nbody = \"prologue\"\n");
    assert_eq!(config.game.player_name.as_deref(), Some("Ayla"));
    assert!(!config.render().contains("body"));
}

#[test]
fn each_game_keeps_its_own_folder_override() {
    let other = nt_launcher_core::GameProfile {
        game_id: "made-up",
        ..REPLICANT
    };
    let mut config = LauncherConfig::default();
    config.set_game_dir_for(&REPLICANT, Some(PathBuf::from("/games/first")));
    config.set_game_dir_for(&other, Some(PathBuf::from("/games/second")));
    assert_eq!(
        config.game_dir_for(&REPLICANT),
        Some(PathBuf::from("/games/first"))
    );
    assert_eq!(
        config.game_dir_for(&other),
        Some(PathBuf::from("/games/second"))
    );
    config.set_game_dir_for(&other, None);
    assert_eq!(config.game_dir_for(&other), None);
    assert_eq!(
        config.game_dir_for(&REPLICANT),
        Some(PathBuf::from("/games/first"))
    );
}

#[test]
fn a_character_pick_is_stored_once_and_survives_another_launchers_save() {
    let base = fresh_dir("config_pick_survives");
    let first = open_config_home(APP_DIR_NAME, None, Some(base.clone()), 0).unwrap();
    let second = open_config_home(APP_DIR_NAME, None, Some(base), 0).unwrap();
    let first_file = first.dir.join("launcher.toml");
    let mut host = LauncherConfig::default();
    assert!(host.game.set_character_id("made-up", "blue"));
    assert!(!host.game.set_character_id("made-up", "blue"));
    host.save(&first_file).unwrap();
    let mut guest = LauncherConfig::load(&first_file);
    guest.game.set_character_id("made-up", "green");
    guest.game.player_name = Some("Guest".to_owned());
    guest.save(&second.dir.join("launcher.toml")).unwrap();
    let reloaded = LauncherConfig::load(&first_file);
    assert_eq!(
        reloaded
            .game
            .character_ids
            .get("made-up")
            .map(String::as_str),
        Some("blue")
    );
    assert_eq!(host.game.character_ids, reloaded.game.character_ids);
}

const RELEASE_FORMAT_CONFIG: &str = "\
game_dir = \"/games/nier\"
player_name = \"Ayla\"
show_distance = true
show_ping = true
keep_running = false
event_log = false
show_names = false
show_party_frame = false
enemy_health_percent = 100
enemy_damage_percent = 20
check_for_updates = false
update_url = \"http://localhost/test/manifest.json\"
send_logs = false
install_id = \"0123456789abcdef0123456789abcdef\"
motion = false
scale = \"large\"

[start]
choice = \"slot\"
index = 3
slot = 2
story_allowed = true

[game_dirs]
replicant = \"/games/other\"

[character_ids]
replicant = \"red\"
";

fn release_format_config() -> LauncherConfig {
    LauncherConfig {
        game_dir: Some(PathBuf::from("/games/nier")),
        check_for_updates: false,
        update_url: Some("http://localhost/test/manifest.json".to_owned()),
        send_logs: false,
        install_id: Some("0123456789abcdef0123456789abcdef".to_owned()),
        game_dirs: BTreeMap::from([("replicant".to_owned(), PathBuf::from("/games/other"))]),
        motion: false,
        scale: LauncherScale::Large,
        game_settings: BTreeMap::new(),
        game: NierSettings {
            player_name: Some("Ayla".to_owned()),
            show_distance: true,
            show_ping: true,
            keep_running: false,
            event_log: false,
            show_names: false,
            show_party_frame: false,
            enemy_health_percent: 100,
            enemy_damage_percent: 20,
            any_look_allowed: false,
            start: StartSetting {
                choice: StartChoice::Slot,
                index: 3,
                slot: 2,
                story_allowed: true,
            },
            character_ids: BTreeMap::from([("replicant".to_owned(), "red".to_owned())]),
            keyboard_mouse: KeyboardMouseFixes::default(),
            open_join_links: true,
        },
    }
}

#[test]
fn a_config_written_by_the_release_format_still_loads() {
    assert_eq!(
        LauncherConfig::parse(RELEASE_FORMAT_CONFIG),
        release_format_config()
    );
}

#[test]
fn a_config_is_written_in_a_format_the_release_reads() {
    let written = release_format_config().render();
    assert_eq!(LauncherConfig::parse(&written), release_format_config());
    for key in [
        "game_dir",
        "player_name",
        "keep_running",
        "scale",
        "[start]",
    ] {
        assert!(written.contains(key), "{key} missing from {written}");
    }
}
