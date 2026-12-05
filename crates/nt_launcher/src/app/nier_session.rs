use std::sync::Arc;

use nt_launcher_core::{ControllerCheck, LauncherCore, SessionEndCause};
use replicant_proto::{GameReadiness, PartnerBody};

use crate::app::launch_host::{LaunchHost, SystemHost};
use crate::app::{CoopSaveMenu, Launcher};
use crate::config::{LauncherConfig, NierSettings};
use crate::controllers::SystemControllers;
use crate::home::{MapBannerStore, PortraitArtStore};
use crate::join_link::{JoinLink, JoinListener, LinkRegistry};
use crate::lobby::{
    FollowNotice, GuestStartWait, GuestWaiting, LastLaunch, QuitFallback, SeatQuestion,
};
use crate::net::{
    DEFAULT_PLAYER_NAME, LOBBY_MODE_NEW_GAME, LinkStatus, LobbyReady, SessionOptions,
};
use crate::saves::SlotSummary;
use crate::seat_round::{GuestSeatRound, HostSeatRound};
use kindred_launcher_core::install::GameWatch;
use kindred_launcher_core::second_copy::SecondCopy;

pub struct NierSession {
    pub portrait_art: PortraitArtStore,
    pub map_banners: MapBannerStore,
    pub own_game_running: bool,
    pub follow_notice: Option<FollowNotice>,
    pub coop_save_menu: Option<CoopSaveMenu>,
    pub outfit_note: Option<String>,
    /// Session ends the network told of, with the link as it last was, for the page to act on.
    pub session_ends: Vec<(SessionEndCause, LinkStatus)>,
    pub(super) second_copy: Option<SecondCopy>,
    pub new_game_name: String,
    pub lobby_mode: u8,
    /// The kind of game a guest's lobby switched to by following the host, until the shown tab follows it.
    pub tab_to_follow: Option<u8>,
    pub lobby_started: bool,
    pub link_port: Option<u16>,
    pub link: LinkStatus,
    pub slots: Vec<SlotSummary>,
    pub normal_slots: Vec<SlotSummary>,
    pub copy_from_slot: Option<u8>,
    pub selected_slot: Option<u8>,
    pub host_options_seen: Option<SessionOptions>,
    pub(super) guest_waiting: Option<GuestWaiting>,
    pub(super) guest_start_wait: Option<GuestStartWait>,
    pub(super) host_started: Option<u8>,
    pub(super) seat_question: Option<SeatQuestion>,
    pub(super) host_deciding_on_your_save: bool,
    pub(super) game_watch: Option<GameWatch>,
    pub(super) last_launch: Option<LastLaunch>,
    pub(super) quit_fallback: Option<QuitFallback>,
    pub(super) quit_request_pending: bool,
    pub(super) own_readiness: GameReadiness,
    pub(super) game_closed: bool,
    pub(super) game_linked_since_launch: bool,
    pub(super) hook_of_another_build: bool,
    pub(super) hook_build_when_marked: Option<String>,
    pub(super) partner_game_seen_linked: bool,
    pub backups: Vec<String>,
    pub selected_backup: Option<String>,
    pub(super) role_log_chosen: bool,
    pub(super) last_game_poll: f64,
    pub(super) host_round: Option<HostSeatRound>,
    pub(super) guest_round: Option<GuestSeatRound>,
    pub(super) pending_host_start: Option<u8>,
    pub(super) seat_flush_due: bool,
    pub(super) scale_up_declined: Option<u8>,
    pub core: Option<Arc<LauncherCore>>,
    pub guest_core: Option<Arc<LauncherCore>>,
    pub name_sent_to_core: String,
    pub game_id_sent_to_core: &'static str,
    pub lobby_sent: Option<LobbyReady>,
    pub body_sent: Option<PartnerBody>,
    pub character_sent: Option<u8>,
    pub controller_check: Box<dyn ControllerCheck>,
    pub(super) controller_seen: Option<bool>,
    pub host: Box<dyn LaunchHost>,
    pub(crate) link_registry: Option<Box<dyn LinkRegistry>>,
    pub(crate) join_listener: Option<JoinListener>,
    pub(crate) link_waiting: Option<JoinLink>,
}

impl NierSession {
    pub fn new(config: &LauncherConfig<NierSettings>) -> Self {
        let new_game_name = config
            .game
            .player_name
            .clone()
            .unwrap_or_else(|| DEFAULT_PLAYER_NAME.to_owned());
        Self {
            portrait_art: PortraitArtStore::default(),
            map_banners: MapBannerStore::default(),
            own_game_running: false,
            follow_notice: None,
            coop_save_menu: None,
            outfit_note: None,
            session_ends: Vec::new(),
            second_copy: None,
            new_game_name,
            lobby_mode: LOBBY_MODE_NEW_GAME,
            tab_to_follow: None,
            lobby_started: false,
            link_port: None,
            link: LinkStatus::default(),
            slots: Vec::new(),
            normal_slots: Vec::new(),
            copy_from_slot: None,
            selected_slot: None,
            host_options_seen: None,
            guest_waiting: None,
            guest_start_wait: None,
            host_started: None,
            seat_question: None,
            host_deciding_on_your_save: false,
            game_watch: None,
            last_launch: None,
            quit_fallback: None,
            quit_request_pending: false,
            own_readiness: GameReadiness::NotLinked,
            game_closed: false,
            game_linked_since_launch: false,
            hook_of_another_build: false,
            hook_build_when_marked: None,
            partner_game_seen_linked: false,
            backups: Vec::new(),
            selected_backup: None,
            role_log_chosen: false,
            last_game_poll: f64::NEG_INFINITY,
            host_round: None,
            guest_round: None,
            pending_host_start: None,
            seat_flush_due: false,
            scale_up_declined: None,
            core: None,
            guest_core: None,
            name_sent_to_core: String::new(),
            game_id_sent_to_core: "",
            lobby_sent: None,
            body_sent: None,
            character_sent: None,
            controller_check: Box::new(SystemControllers),
            controller_seen: None,
            host: Box::new(SystemHost),
            link_registry: None,
            join_listener: None,
            link_waiting: None,
        }
    }
}

pub type NierLauncher = Launcher<NierSession>;
