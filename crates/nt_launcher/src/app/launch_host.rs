use std::io;
use std::path::PathBuf;

use kindred_launcher_core::config::data_dir;
use kindred_launcher_core::install::{game_pids, open_url};
use kindred_launcher_core::logs::logs_dir;
use nt_launcher_core::GameProfile;

use crate::home::GameCard;
use crate::nier_app::NIER_APP;
use crate::saves::coop_backup_root;

/// What the NieR launch code asks of the system, so a test can stand in for Steam, the game's processes and
/// the launcher's folders. `cards` replaces the home rows the launcher found when it is `Some`.
pub trait LaunchHost {
    fn open_url(&self, url: &str) -> io::Result<()>;
    fn game_pids(&self, profile: &GameProfile) -> Vec<u32>;
    fn logs_dir(&self) -> Option<PathBuf>;
    fn data_dir(&self) -> Option<PathBuf>;
    fn coop_backup_root(&self) -> Option<PathBuf>;
    fn cards(&self) -> Option<Vec<GameCard>>;
}

pub struct SystemHost;

impl LaunchHost for SystemHost {
    fn open_url(&self, url: &str) -> io::Result<()> {
        open_url(url)
    }

    fn game_pids(&self, profile: &GameProfile) -> Vec<u32> {
        game_pids(profile)
    }

    fn logs_dir(&self) -> Option<PathBuf> {
        logs_dir(&NIER_APP)
    }

    fn data_dir(&self) -> Option<PathBuf> {
        data_dir(&NIER_APP)
    }

    fn coop_backup_root(&self) -> Option<PathBuf> {
        coop_backup_root()
    }

    fn cards(&self) -> Option<Vec<GameCard>> {
        None
    }
}
