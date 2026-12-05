use crate::app::Role;
use crate::app::nier_state::ResolvedLaunch;
use crate::game_link::StartSetting;
use crate::lobby::{NameError, PlayerStatus};
use crate::net::{LauncherEvent, LauncherNet, LobbyReady, PlayerSettings};
use crate::saves::SlotSummary;
use eframe::egui::Context;
use kindred_launcher_core::plain_error::PlainError;
use nt_launcher_core::StartGateStep;
use nt_launcher_core::{Character, GameProfile, SeatNameChoice};
use replicant_proto::CampaignCard;
use replicant_proto::GameReadiness;
use replicant_proto::PartnerBody;

pub trait NierLauncherExt {
    /// Picks the kind of game HOST opens the lobby on, for the game chosen now.
    fn take_hosting_kind(&mut self) -> u8;

    /// The two checks hosting makes before it asks for a session: the game's folder, and the mod's files.
    fn hosting_checks(&self) -> (Result<(), String>, Result<(), String>);

    fn refresh_saves(&mut self);

    fn own_character_id(&self, is_guest: bool) -> &'static str;

    fn partner_character_id(&self, is_guest: bool) -> Option<&'static str>;

    fn own_character_index(&self, is_guest: bool) -> Option<u8>;

    fn own_character_choices(&self) -> Vec<&'static Character>;

    fn set_start(&mut self, start: StartSetting);

    fn set_character_id(&mut self, id: &str);

    fn player_name(&self) -> String;

    fn effective_player_name(&self) -> String;

    /// The co-op save picked to continue, when one is.
    fn selected_save(&self) -> Option<&SlotSummary>;

    /// The name on the own seat, the one the session and the game get, and whether it may be typed into.
    fn own_seat_name(&self) -> SeatNameChoice;

    fn name_check(&self) -> Result<String, NameError>;

    fn lobby_ready_as(&self, is_guest: bool) -> LobbyReady;

    fn own_lobby_body(&self) -> PartnerBody;

    fn own_lobby_ready(&self) -> LobbyReady;

    fn note_events(&mut self, events: &[LauncherEvent], net: &dyn LauncherNet);

    fn release_game_link(&mut self);

    fn can_start_game(&self) -> bool;

    fn take_quit_request(&mut self) -> bool;

    fn can_relaunch_and_rejoin(&self) -> bool;

    fn relaunch_and_rejoin(&mut self);

    fn your_player_status(&self) -> PlayerStatus;

    fn their_player_status(&self) -> PlayerStatus;

    fn launch(&mut self, role: Role, mode: u8) -> bool;

    fn launch_start(&self) -> StartSetting;

    fn player_settings(&self) -> PlayerSettings;

    fn apply_settings(&mut self);

    fn copy_launch_command(&mut self, ctx: &Context);

    fn backup_saves(&mut self);

    fn backup_coop_saves(&mut self);

    fn restore_selected_backup(&mut self);

    fn copy_normal_slot_into_coop(&mut self);

    /// Once joined, a guest's lobby runs the host's kind of game (new or saved), whichever tab it joined from.
    fn follow_the_hosts_kind(&mut self);

    fn guest_plays_a_seat(&self) -> bool;

    fn guest_session_path(&self) -> Option<std::path::PathBuf>;

    fn campaign_card(&self) -> Option<&CampaignCard>;

    fn host_start_waiting(&self) -> bool;

    fn press_start(&mut self, net: &dyn LauncherNet, mode: u8, now_seconds: f64);

    fn scale_up_offered(&self) -> bool;

    fn scale_up_guest_name(&self) -> Option<String>;

    fn decline_scale_up(&mut self);

    fn scale_up_partner(&mut self, net: &dyn LauncherNet);

    fn step_seat_round(&mut self, net: &dyn LauncherNet, now_seconds: f64);

    fn step_guest_launch(&mut self, now_seconds: f64);

    /// Starts the game through Steam with no co-op, for a game the mod does not support since it changed.
    fn play_without_coop(&mut self, profile: &'static GameProfile) -> Result<(), String>;

    /// The game reported another protocol than this launcher's, so its hook is from another build.
    fn mark_hook_as_another_build(&mut self);

    /// Follows a refresh of the home rows: a test host's rows stand in for the found ones, and a hook of
    /// another build keeps the mod outdated.
    fn follow_refreshed_cards(&mut self);

    fn before_leaving(&mut self, net: &dyn LauncherNet);
}

pub(crate) trait NierLauncherSteps {
    fn missing_hook_text(&self) -> String;

    fn wanted_character_id(&self) -> Option<&str>;

    fn peer_character_id(&self) -> Option<&'static str>;

    fn start_as_guest(&mut self, mode: u8);

    fn step_guest_start(&mut self, now_seconds: f64);

    fn active_installed_build(&self) -> Option<String>;

    fn remember_host_start(&mut self, net: &dyn LauncherNet, mode: u8);

    fn watched_game_readiness(&self) -> GameReadiness;

    fn begin_game_launch(&mut self);

    fn step_guest_wait(&mut self, now_seconds: f64);

    fn poll_game_process(&mut self, now_seconds: f64, ctx: &Context);

    fn mark_game_closed(&mut self);

    fn step_follow_host_game(&mut self, now_seconds: f64);

    fn remember_launch(&mut self, role: Role, mode: u8, resolved: &ResolvedLaunch);

    fn write_character_file(&mut self, role: Role);

    fn write_boot_settings(&mut self, resolved: &ResolvedLaunch);

    fn plan_launch(&self, mode: u8) -> Option<ResolvedLaunch>;

    fn continue_slot(&self) -> Option<u8>;

    fn resolve_launch(&mut self, mode: u8) -> Option<ResolvedLaunch>;

    fn ensure_coop_file(&mut self);

    fn fail_launch(&mut self, message: String);

    fn write_settings_file(&mut self);

    fn launch_second_copy(&mut self, role: Role, resolved: &ResolvedLaunch);

    fn switch_launcher_log(&mut self, role: Role);

    fn start_game_log(&mut self, role: Role) -> Option<String>;

    fn fail_second_copy(&mut self, plain: PlainError);

    fn poll_second_copy(&mut self);

    #[cfg(feature = "snapshots")]
    fn hold_campaign_card(&mut self, card: CampaignCard);

    #[cfg(feature = "snapshots")]
    fn hold_card_without_seat(&mut self);

    fn feed_seat_rounds(&mut self, event: &LauncherEvent, net: &dyn LauncherNet);

    fn on_start_gate(&mut self, step: StartGateStep, net: &dyn LauncherNet);

    fn send_card_for_pick(&mut self, net: &dyn LauncherNet);

    fn take_round_logs(&mut self);

    fn seat_launch(&self) -> Option<ResolvedLaunch>;

    fn set_aside_lost_campaigns(&mut self);

    fn ensure_seat_rounds(&mut self);
}
