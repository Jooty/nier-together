use kindred_launcher_core::update::BuildInputs;
use kindred_launcher_core::{
    AppIdentity, GameProfile, build_commit, build_commit_time, build_inputs,
};
use nt_launcher_core::{AUTOMATA, REPLICANT};
use replicant_proto::NIER_ENV_PREFIXES;

use crate::config::{APP_DIR_NAME, OLD_APP_DIR_NAMES};

const USER_REG_BACKUP_SUFFIX: &str = "replicant-coop.bak";
const RELEASE_UPDATE_URL: &str = "https://niertogether.ctrldevil.com/builds/release/manifest.json";
const TEST_CHANNEL_UPDATE_URL: &str =
    "https://niertogether.ctrldevil.com/builds/test/manifest.json";
const DEV_UPDATE_PUBLIC_KEY_HEX: &str =
    "f23861e82877ff5069ca9b864a32238624f05db56067a45e148f3a586be45cad";

static NIER_GAMES: [&dyn GameProfile; 2] = [&REPLICANT, &AUTOMATA];

pub static NIER_APP: AppIdentity = AppIdentity {
    display_name: "Nier Together",
    launcher_version: env!("CARGO_PKG_VERSION"),
    app_dir_name: APP_DIR_NAME,
    old_app_dir_names: &OLD_APP_DIR_NAMES,
    env_prefixes: NIER_ENV_PREFIXES,
    user_agent_name: "niertogether-launcher",
    user_reg_backup_suffix: USER_REG_BACKUP_SUFFIX,
    log_bundle_title: "niertogether log bundle",
    github_repo: "Jooty/nier-together",
    release_update_url: RELEASE_UPDATE_URL,
    update_public_key_hex: DEV_UPDATE_PUBLIC_KEY_HEX,
    build_inputs: BuildInputs {
        dev_update_url: match build_inputs!().dev_update_url {
            Some(url) => Some(url),
            None => Some(TEST_CHANNEL_UPDATE_URL),
        },
        ..build_inputs!()
    },
    build_commit: build_commit!(),
    build_commit_time_text: build_commit_time!(),
    games: &NIER_GAMES,
};
