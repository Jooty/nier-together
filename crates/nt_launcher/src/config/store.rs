use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use nt_launcher_core::{
    DEFAULT_ENEMY_DAMAGE_PERCENT, DEFAULT_ENEMY_HEALTH_PERCENT, KeyboardMouseFixes,
    MAX_ENEMY_DAMAGE_PERCENT, MAX_ENEMY_HEALTH_PERCENT, PlayerSettings, SessionOptions,
};

use kindred_launcher::saved::SavedConfig;

use crate::game_link::StartSetting;

pub type LauncherConfig<G = NierSettings> = SavedConfig<G>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NierSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_distance: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_ping: bool,
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub keep_running: bool,
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub event_log: bool,
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub show_names: bool,
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub show_party_frame: bool,
    #[serde(
        default = "default_enemy_health_percent",
        skip_serializing_if = "is_default_enemy_health_percent"
    )]
    pub enemy_health_percent: u16,
    #[serde(
        default = "default_enemy_damage_percent",
        skip_serializing_if = "is_default_enemy_damage_percent"
    )]
    pub enemy_damage_percent: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub any_look_allowed: bool,
    #[serde(default, skip_serializing_if = "is_default_start")]
    pub start: StartSetting,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub character_ids: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "is_default_keyboard_mouse")]
    pub keyboard_mouse: KeyboardMouseFixes,
    #[serde(default = "enabled", skip_serializing_if = "is_enabled")]
    pub open_join_links: bool,
}

impl Default for NierSettings {
    fn default() -> Self {
        Self {
            player_name: None,
            show_distance: false,
            show_ping: false,
            keep_running: true,
            event_log: true,
            show_names: true,
            show_party_frame: true,
            enemy_health_percent: DEFAULT_ENEMY_HEALTH_PERCENT,
            enemy_damage_percent: DEFAULT_ENEMY_DAMAGE_PERCENT,
            any_look_allowed: false,
            start: StartSetting::default(),
            character_ids: BTreeMap::new(),
            keyboard_mouse: KeyboardMouseFixes::default(),
            open_join_links: true,
        }
    }
}

impl NierSettings {
    pub fn player_settings(&self, force_keep_running: bool) -> PlayerSettings {
        PlayerSettings {
            keep_running: self.keep_running || force_keep_running,
            event_log: self.event_log,
        }
    }

    pub fn session_options(&self) -> SessionOptions {
        SessionOptions {
            show_names: self.show_names,
            show_party_frame: self.show_party_frame,
            show_distance: self.show_distance,
            show_ping: self.show_ping,
            enemy_health_percent: self.enemy_health_percent,
            enemy_damage_percent: self.enemy_damage_percent,
            any_look_allowed: self.any_look_allowed,
        }
        .clamped()
    }

    pub fn take_player_settings(&mut self, settings: PlayerSettings) {
        self.keep_running = settings.keep_running;
        self.event_log = settings.event_log;
    }

    pub fn take_session_options(&mut self, options: SessionOptions) {
        self.show_names = options.show_names;
        self.show_party_frame = options.show_party_frame;
        self.show_distance = options.show_distance;
        self.show_ping = options.show_ping;
        self.enemy_health_percent = options.enemy_health_percent.min(MAX_ENEMY_HEALTH_PERCENT);
        self.enemy_damage_percent = options.enemy_damage_percent.min(MAX_ENEMY_DAMAGE_PERCENT);
        self.any_look_allowed = options.any_look_allowed;
    }

    pub fn set_character_id(&mut self, game_id: &str, id: &str) -> bool {
        if self.character_ids.get(game_id).map(String::as_str) == Some(id) {
            return false;
        }
        self.character_ids.insert(game_id.to_owned(), id.to_owned());
        true
    }
}

fn enabled() -> bool {
    true
}

fn is_enabled(value: &bool) -> bool {
    *value
}

fn is_default_start(value: &StartSetting) -> bool {
    *value == StartSetting::default()
}

fn default_enemy_health_percent() -> u16 {
    DEFAULT_ENEMY_HEALTH_PERCENT
}

fn default_enemy_damage_percent() -> u16 {
    DEFAULT_ENEMY_DAMAGE_PERCENT
}

fn is_default_enemy_health_percent(value: &u16) -> bool {
    *value == DEFAULT_ENEMY_HEALTH_PERCENT
}

fn is_default_enemy_damage_percent(value: &u16) -> bool {
    *value == DEFAULT_ENEMY_DAMAGE_PERCENT
}

fn is_default_keyboard_mouse(value: &KeyboardMouseFixes) -> bool {
    *value == KeyboardMouseFixes::default()
}
