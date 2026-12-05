use kindred_hook::build_gate::PeIdentity;
use kindred_hook::net::LinkFiles;
use kindred_launcher_core::GameProfile as LauncherGameProfile;
use kindred_launcher_core::banner_art::BannerFacts;
use kindred_wire::EnvPrefixes;
use replicant_proto::NIER_ENV_PREFIXES;

use crate::profile::{CharacterArt, FreeRoamMap, GameMode, game_of};

const NIER_OLD_LINK_FILE_NAMES: &[&str] = &["nier-coop.toml", "replicant-coop.toml"];
const NIER_LOG_FILE_NAME: &str = "niertogether.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Character {
    pub id: &'static str,
    pub label: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameSupport {
    pub install: bool,
    pub start: bool,
    pub saves: bool,
    /// The lobby's New game and Continue go to the hook as its start, and the hook finds the newest
    /// co-op save itself.
    pub hook_runs_the_campaign_start: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameProfile {
    pub game_id: &'static str,
    pub display_name: &'static str,
    pub steam_app_id: &'static str,
    pub install_folder_name: &'static str,
    pub exe_names: &'static [&'static str],
    pub supported_exe_builds: &'static [PeIdentity],
    pub loader_dll_name: &'static str,
    pub hook_dll_name: &'static str,
    pub link_file_name: &'static str,
    pub characters: &'static [Character],
    pub characters_shareable: bool,
    pub any_look_switch: bool,
    pub character_art: &'static [CharacterArt],
    pub modes: &'static [GameMode],
    pub free_roam_maps: &'static [FreeRoamMap],
    pub support: GameSupport,
}

impl GameProfile {
    pub fn supports_anything(&self) -> bool {
        self.support.install || self.support.start || self.support.saves
    }

    pub fn mode(&self, id: u8) -> Option<&'static GameMode> {
        self.modes.iter().find(|mode| mode.id == id)
    }

    pub fn character(&self, id: &str) -> Option<&'static Character> {
        self.characters.iter().find(|character| character.id == id)
    }

    pub fn character_art(&self, id: &str) -> Option<&'static CharacterArt> {
        self.character_art.iter().find(|art| art.character_id == id)
    }
}

impl LauncherGameProfile for GameProfile {
    fn game_id(&self) -> &'static str {
        self.game_id
    }

    fn display_name(&self) -> &'static str {
        self.display_name
    }

    fn steam_app_id(&self) -> &'static str {
        self.steam_app_id
    }

    fn install_folder_name(&self) -> &'static str {
        self.install_folder_name
    }

    fn exe_names(&self) -> &'static [&'static str] {
        self.exe_names
    }

    fn supported_exe_builds(&self) -> &'static [PeIdentity] {
        self.supported_exe_builds
    }

    fn loader_dll_name(&self) -> &'static str {
        self.loader_dll_name
    }

    fn hook_dll_name(&self) -> &'static str {
        self.hook_dll_name
    }

    fn env_prefixes(&self) -> EnvPrefixes {
        NIER_ENV_PREFIXES
    }

    fn link_files(&self) -> LinkFiles {
        LinkFiles {
            config_file_name: self.link_file_name,
            old_config_file_names: NIER_OLD_LINK_FILE_NAMES,
            log_file_name: NIER_LOG_FILE_NAME,
        }
    }

    fn banner(&self) -> BannerFacts {
        game_of(self).banner()
    }

    fn game_dir_in_legacy_config_field(&self) -> bool {
        game_of(self).game_dir_in_legacy_config_field()
    }

    fn supports_install(&self) -> bool {
        self.support.install
    }
}
