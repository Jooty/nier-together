use eframe::egui::Context;

use kindred_launcher_core::plain_error::{PlainError, plain_error};
use nt_launcher_core::{
    Character, GameProfile, ScaleUpInputs, SeatNameChoice, SeatNameInputs, current_map,
    current_mode, declined_scale_up_kept, followed_lobby_kind, hosting_kind,
    offers_keyboard_mouse_fixes, own_seat_name, scale_up_offered,
};

use replicant_proto::{GUEST_BODY, GameReadiness, HOST_BODY, PartnerBody};

use crate::app::event_log_line;
use crate::app::late_seat::LateSeatExt;
use crate::app::nier_launcher_ext::NierLauncherSteps;
use crate::app::{FailureLines, NierLauncher, NierLauncherExt, Role};
use crate::app::{STEAM_RUN_URL_PREFIX, run_install};
use crate::game_link::{
    StartSetting, clear_boot, clear_link, write_boot, write_character, write_coop_save_file,
    write_dev_switches, write_keyboard_mouse, write_link, write_log, write_new_game,
    write_settings, write_start, write_started_alone,
};
use crate::lobby::{
    FollowNotice, GUEST_WAIT_FOR_HOST_GAME_SECONDS, GuestStartStep, GuestStartWait, GuestWaitStep,
    GuestWaiting, HostClosedInputs, LastLaunch, LaunchMode, NameError, PlayerStatus, QuitFallback,
    QuitStep, ReadyInputs, character_id_at, character_index_of, host_game_closed, launch_start,
    lobby_picks_character_id, lobby_ready, new_game_slot, own_character_id, own_choices,
    own_close_notice, partner_character_id, player_status, relaunch_choice, resolve_mode,
    started_with_nobody_else, validate_name,
};
use crate::logs::{game_log_name, launcher_log_name};
use crate::net::{
    ConnectionState, DEFAULT_PLAYER_NAME, LOBBY_MODE_CONTINUE, LauncherEvent, LauncherNet,
    LobbyReady, MemberChange, PlayerSettings,
};
use crate::nier_app::NIER_APP;
use crate::saves::{
    CoopTargetError, SlotError, SlotSummary, backup_coop_file, backup_root, backup_saves,
    coop_copy_target_slot, coop_gamedata_path, copy_slot_into_coop, default_slot,
    drop_lost_campaigns, format_stamp, fresh_coop_file, gamedata_path, list_backups,
    read_coop_slots, read_slots, restore_coop_backup, save_dir, seat_backups_dir, slot_label,
    slot_player_name,
};
use crate::seat_round::{GuestSeatRound, HostSeatRound, HostStartStep};
use crate::second_copy::{character_environment, start_environment};
use kindred_launcher_core::install::{
    GAME_NEVER_APPEARED_SECONDS, GameWatch, GameWatchStep, ModStatus, end_processes, mod_mismatch,
};
use kindred_launcher_core::logs::{LogWriter, path_as_the_game_sees_it, rotate_log};
use kindred_launcher_core::second_copy::{EARLY_EXIT_SECONDS, build_command, start_second_copy};
use nt_launcher_core::StartGateStep;
use replicant_proto::CampaignCard;

const HOST_MEMBER_SLOT: u8 = 0;
const HOOK_OF_ANOTHER_BUILD_TEXT: &str =
    "The mod in your game is from another build than this launcher. Press Play to update it.";
const GAME_NOT_FOUND_TEXT: &str = "Game not found. Set the folder in Settings.";

pub(crate) struct ResolvedLaunch {
    pub(crate) name: String,
    pub(crate) boot_slot: Option<u8>,
    pub(crate) new_game: Option<(u8, String)>,
    pub(crate) coop_save_file: Option<String>,
}

impl NierLauncherExt for NierLauncher {
    fn take_hosting_kind(&mut self) -> u8 {
        let has_coop_save =
            self.profile.support.saves && self.session.slots.iter().any(|slot| slot.used);
        self.session.lobby_mode = hosting_kind(has_coop_save);
        self.session.lobby_mode
    }

    fn hosting_checks(&self) -> (Result<(), String>, Result<(), String>) {
        let folder = if self.game.is_some() {
            Ok(())
        } else {
            Err(GAME_NOT_FOUND_TEXT.to_owned())
        };
        let mod_files = if self.mod_status == ModStatus::Current || self.dll_source.is_some() {
            Ok(())
        } else {
            Err(self.missing_hook_text())
        };
        (folder, mod_files)
    }

    fn refresh_saves(&mut self) {
        self.session.backups = self
            .session
            .host
            .coop_backup_root()
            .map(|root| list_backups(&root))
            .unwrap_or_default();
        self.session.normal_slots = self
            .game
            .as_ref()
            .and_then(save_dir)
            .and_then(|dir| read_slots(&dir).ok())
            .unwrap_or_default();
        if !self.session.copy_from_slot.is_some_and(|picked| {
            self.session
                .normal_slots
                .iter()
                .any(|slot| slot.index == picked && slot.used)
        }) {
            self.session.copy_from_slot = default_slot(&self.session.normal_slots);
        }
        self.session.slots = match self
            .game
            .as_ref()
            .and_then(save_dir)
            .map(|dir| read_coop_slots(&dir))
        {
            Some(Ok(slots)) => slots,
            Some(Err(SlotError::Io(error))) if error.kind() == std::io::ErrorKind::NotFound => {
                Vec::new()
            }
            Some(Err(error)) => {
                self.failures
                    .record(&mut self.log, plain_error("read the save slots", &error));
                Vec::new()
            }
            None => Vec::new(),
        };
        self.set_aside_lost_campaigns();
        self.ensure_seat_rounds();
        let still_valid = self.session.selected_slot.is_some_and(|picked| {
            self.session
                .slots
                .iter()
                .any(|slot| slot.index == picked && slot.used)
        });
        if !still_valid {
            self.session.selected_slot = default_slot(&self.session.slots);
        }
    }

    fn own_character_id(&self, is_guest: bool) -> &'static str {
        own_character_id(
            self.profile,
            self.session.link.rules,
            is_guest,
            self.wanted_character_id(),
        )
    }

    fn partner_character_id(&self, is_guest: bool) -> Option<&'static str> {
        partner_character_id(
            self.profile,
            self.session.link.rules,
            is_guest,
            self.peer_character_id(),
        )
    }

    fn own_character_index(&self, is_guest: bool) -> Option<u8> {
        character_index_of(self.profile, self.own_character_id(is_guest))
    }

    fn own_character_choices(&self) -> Vec<&'static Character> {
        own_choices(self.profile, self.session.link.rules)
    }

    fn set_start(&mut self, start: StartSetting) {
        if self.config.game.start != start {
            self.config.game.start = start;
            self.save_config();
        }
    }

    fn set_character_id(&mut self, id: &str) {
        if self.config.game.set_character_id(self.profile.game_id, id) {
            self.log.push(format!("lobby: you picked character {id}"));
            self.save_config();
        }
    }

    fn player_name(&self) -> String {
        self.config
            .game
            .player_name
            .clone()
            .unwrap_or_else(|| DEFAULT_PLAYER_NAME.to_owned())
    }

    fn effective_player_name(&self) -> String {
        self.own_seat_name().name
    }

    fn selected_save(&self) -> Option<&SlotSummary> {
        let picked = self.session.selected_slot?;
        self.session
            .slots
            .iter()
            .find(|slot| slot.index == picked && slot.used)
    }

    fn own_seat_name(&self) -> SeatNameChoice {
        let typed = validate_name(&self.session.new_game_name).ok();
        let picked = slot_player_name(&self.session.slots, self.session.selected_slot);
        let stored = self.player_name();
        let card_seat_name = self
            .campaign_card()
            .and_then(|card| card.second_seat.as_ref())
            .map(|seat| seat.summary.name.as_str());
        own_seat_name(SeatNameInputs {
            mode: self.session.lobby_mode,
            viewer_is_guest: self.session.link.guest,
            partner_seated: !self.session.link.members.is_empty(),
            picked_save_name: picked.as_deref(),
            hosts_card_seat_name: card_seat_name,
            typed_name: typed.as_deref(),
            stored_name: &stored,
        })
    }

    fn name_check(&self) -> Result<String, NameError> {
        validate_name(&self.session.new_game_name)
    }

    fn lobby_ready_as(&self, is_guest: bool) -> LobbyReady {
        lobby_ready(ReadyInputs {
            mode: self.session.lobby_mode,
            game_ok: self.can_start_game(),
            name_ok: self.name_check().is_ok(),
            new_game_slot_free: new_game_slot(&self.session.slots).is_some(),
            continue_slot: if is_guest && self.guest_plays_a_seat() {
                Some(0)
            } else {
                self.continue_slot()
            },
            is_guest,
        })
    }

    fn own_lobby_body(&self) -> PartnerBody {
        if self.session.link.guest {
            GUEST_BODY
        } else {
            HOST_BODY
        }
    }

    fn own_lobby_ready(&self) -> LobbyReady {
        self.lobby_ready_as(self.session.link.guest)
    }

    fn note_events(&mut self, events: &[LauncherEvent], net: &dyn LauncherNet) {
        let game_name = self.profile.display_name;
        // A session's end is logged by the page, once it knows where the launcher went.
        self.log.extend(
            events
                .iter()
                .filter(|event| !matches!(event, LauncherEvent::SessionEnded { .. }))
                .map(|event| event_log_line(event, game_name)),
        );
        for event in events {
            self.feed_seat_rounds(event, net);
            self.feed_seat_question(event, net);
            match event {
                LauncherEvent::GameChangedSettings { settings } => {
                    self.config.game.take_player_settings(*settings);
                    self.apply_settings();
                }
                LauncherEvent::SessionOptionsChanged { options } if self.session.link.guest => {
                    self.session.host_options_seen = Some(*options);
                }
                LauncherEvent::SessionOptionsChanged { options } => {
                    self.config.game.take_session_options(*options);
                    self.apply_settings();
                }
                LauncherEvent::OwnGameReadiness { readiness } => {
                    self.session.own_readiness = *readiness
                }
                LauncherEvent::MemberChanged {
                    change: MemberChange::Readiness(readiness),
                    ..
                } => {
                    self.session.partner_game_seen_linked |= *readiness != GameReadiness::NotLinked;
                }
                LauncherEvent::GameLinked => self.session.game_linked_since_launch = true,
                LauncherEvent::BuildsDiffer { .. } => self.mark_hook_as_another_build(),
                LauncherEvent::GameUnlinked { .. }
                    if self.session.game_linked_since_launch && self.session.lobby_started =>
                {
                    self.mark_game_closed();
                }
                LauncherEvent::LobbyStartReceived { mode } => self.start_as_guest(*mode),
                LauncherEvent::MemberJoined { slot, name } if !self.session.link.guest => {
                    self.catch_up_late_member(*slot, name, net);
                }
                LauncherEvent::MemberLeft { slot, .. }
                    if self.session.link.guest && *slot != HOST_MEMBER_SLOT => {}
                LauncherEvent::SessionEnded { cause, last_seen } => {
                    self.session.session_ends.push((*cause, last_seen.clone()));
                    self.session.host_started = None;
                    self.session.guest_start_wait = None;
                    self.session.lobby_started = false;
                    self.session.guest_waiting = None;
                    self.session.partner_game_seen_linked = false;
                    self.session.follow_notice = None;
                    self.session.quit_fallback = None;
                }
                LauncherEvent::MemberLeft { .. }
                | LauncherEvent::Stopped
                | LauncherEvent::Failed { .. } => {
                    if !matches!(event, LauncherEvent::MemberLeft { .. }) {
                        self.session.host_started = None;
                    }
                    self.session.guest_start_wait = None;
                    self.session.lobby_started = false;
                    self.session.guest_waiting = None;
                    self.session.partner_game_seen_linked = false;
                    self.session.follow_notice = None;
                    self.session.quit_fallback = None;
                }
                _ => {}
            }
        }
    }

    fn release_game_link(&mut self) {
        if let Some(copy) = self.session.second_copy.take() {
            copy.kill_tree();
        }
        if let Some(game) = &self.game
            && let Err(error) = clear_link(game.profile, &game.game_dir)
                .and_then(|()| clear_boot(game.profile, &game.game_dir))
        {
            self.failures
                .record(&mut self.log, plain_error("clean up the link", &error));
        }
    }

    fn can_start_game(&self) -> bool {
        self.game.is_some()
            && self.profile.support.start
            && (!self.any_game_running || crate::DEV_BUILD)
            && !self.busy()
            && (self.mod_status == ModStatus::Current || self.dll_source.is_some())
    }

    fn take_quit_request(&mut self) -> bool {
        std::mem::take(&mut self.session.quit_request_pending)
    }

    fn can_relaunch_and_rejoin(&self) -> bool {
        self.session.link.guest
            && self.session.follow_notice == Some(FollowNotice::YourGameClosed)
            && self.session.last_launch.is_some()
            && self.session.link.state == ConnectionState::Connected
    }

    fn relaunch_and_rejoin(&mut self) {
        let Some(last) = self
            .session
            .last_launch
            .filter(|_| self.can_relaunch_and_rejoin())
        else {
            return;
        };
        let (mode, slot) = relaunch_choice(last, |slot| {
            self.session
                .slots
                .iter()
                .any(|summary| summary.index == slot && summary.used)
        });
        if let Some(slot) = slot {
            self.session.selected_slot = Some(slot);
        }
        self.session.lobby_mode = mode;
        self.log.push(format!(
            "follow: relaunching your game (mode {mode}, slot {}), waiting for the host's game",
            slot.map_or_else(|| "none".to_owned(), slot_label)
        ));
        self.begin_game_launch();
        self.session.lobby_started = true;
        self.session.guest_waiting = Some(GuestWaiting::new(mode));
    }

    fn your_player_status(&self) -> PlayerStatus {
        player_status(
            self.own_lobby_ready().ready,
            self.session.own_readiness,
            self.session.game_closed,
        )
    }

    fn their_player_status(&self) -> PlayerStatus {
        let partner = self.session.link.partner();
        let ready = partner
            .and_then(|partner| partner.lobby)
            .is_some_and(|lobby| lobby.ready);
        let readiness = self.session.link.partner_readiness();
        let closed = self.session.partner_game_seen_linked && readiness == GameReadiness::NotLinked;
        player_status(ready, readiness, closed)
    }

    fn launch(&mut self, role: Role, mode: u8) -> bool {
        self.switch_launcher_log(role);
        self.note_run_started(role);
        self.refresh();
        if role == Role::Host {
            self.begin_game_launch();
        }
        if role == Role::Guest
            && mode == LOBBY_MODE_CONTINUE
            && self.guest_plays_a_seat()
            && self.seat_launch().is_none()
        {
            self.fail_launch(
                "The host's save for your seat was not written on this machine (see the log), so the game was not started."
                    .to_owned(),
            );
            return false;
        }
        let Some(resolved) = self.resolve_launch(mode) else {
            self.fail_launch(
                "could not start: no valid name or save slot for this mode".to_owned(),
            );
            return false;
        };
        self.session.lobby_started = true;
        if self.any_game_running {
            self.launch_second_copy(role, &resolved);
            if self.session.lobby_started {
                self.remember_launch(role, mode, &resolved);
            }
            return self.session.lobby_started;
        }
        if self.mod_status != ModStatus::Current
            && let Some(game) = self.game.clone()
        {
            let report = run_install(game, &self.settings, self.dll_source.clone());
            let failed = report.failed;
            if !failed {
                self.session.hook_of_another_build = false;
            }
            self.failures
                .record_lines(&mut self.log, report.into_failure_lines());
            self.refresh();
            if failed {
                self.session.lobby_started = false;
                return false;
            }
        }
        let log_path = self.start_game_log(role);
        if let (Some(game), Some(port)) = (&self.game, self.session.link_port) {
            if let Err(error) = write_link(game.profile, &game.game_dir, port, &resolved.name) {
                self.failures.record(
                    &mut self.log,
                    plain_error("write the link for the game", &error),
                );
            }
            if let Some(log_path) = &log_path
                && let Err(error) = write_log(game.profile, &game.game_dir, log_path)
            {
                self.failures.record(
                    &mut self.log,
                    plain_error("write the game log path", &error),
                );
            }
            let alone =
                started_with_nobody_else(role == Role::Guest, self.session.link.members.len());
            if let Err(error) = write_started_alone(game.profile, &game.game_dir, alone) {
                self.failures.record(
                    &mut self.log,
                    plain_error("write whether the start was alone", &error),
                );
            }
            if lobby_picks_character_id(game.profile) {
                self.write_character_file(role);
            } else {
                self.write_boot_settings(&resolved);
            }
            self.write_settings_file();
        }
        let pids_before_launch = self.session.host.game_pids(self.profile);
        match self.session.host.open_url(&format!(
            "{STEAM_RUN_URL_PREFIX}{}",
            self.profile.steam_app_id
        )) {
            Ok(()) => {
                self.log.push("asked Steam to start the game".to_owned());
                self.remember_launch(role, mode, &resolved);
                self.session.game_watch = Some(GameWatch::new(&pids_before_launch));
            }
            Err(error) => {
                self.failures
                    .record(&mut self.log, plain_error("open Steam", &error));
                self.session.lobby_started = false;
                return false;
            }
        }
        true
    }

    fn launch_start(&self) -> StartSetting {
        launch_start(
            self.config.game.start,
            self.profile.support.hook_runs_the_campaign_start,
            self.session.lobby_mode,
            current_mode(self.profile, self.session.link.rules)
                .is_none_or(|mode| mode.is_campaign()),
            current_map(self.profile, self.session.link.rules).map(|map| map.start_index),
        )
    }

    fn player_settings(&self) -> PlayerSettings {
        self.config.game.player_settings(crate::DEV_BUILD)
    }

    fn apply_settings(&mut self) {
        self.save_config();
        self.write_settings_file();
    }

    fn copy_launch_command(&mut self, ctx: &Context) {
        let (Some(game), Some(port)) = (self.game.clone(), self.session.link_port) else {
            self.log
                .push("no game or no link port to build the command".to_owned());
            return;
        };
        let Some(resolved) = self.plan_launch(self.session.lobby_mode) else {
            self.log
                .push("no valid name or save slot to build the command".to_owned());
            return;
        };
        match build_command(
            &game,
            &self.settings,
            port,
            &resolved.name,
            resolved.boot_slot,
            resolved
                .new_game
                .as_ref()
                .map(|(slot, name)| (*slot, name.as_str())),
            None,
        ) {
            Ok(command) => {
                ctx.copy_text(command.shell_line());
                self.log.push(format!(
                    "copied the launch command: {}",
                    command.shell_line()
                ));
            }
            Err(error) => self.failures.record(
                &mut self.log,
                PlainError::from_text("build the launch command", &error),
            ),
        }
    }

    fn backup_saves(&mut self) {
        let (Some(game), Some(root)) = (&self.game, backup_root()) else {
            self.log
                .push("no game found, so no saves to back up".to_owned());
            return;
        };
        let Some(saves) = save_dir(game) else {
            self.log
                .push("could not find the Documents folder".to_owned());
            return;
        };
        let stamp = format_stamp(&chrono::Local::now());
        match backup_saves(&saves, &root, &stamp) {
            Ok((_, files)) => self
                .log
                .push(format!("saved backup {stamp} ({files} files)")),
            Err(error) => self
                .failures
                .record(&mut self.log, plain_error("back up the saves", &error)),
        }
        self.refresh_saves();
    }

    fn backup_coop_saves(&mut self) {
        let (Some(game), Some(root)) = (&self.game, self.session.host.coop_backup_root()) else {
            self.log
                .push("no game found, so no co-op saves to back up".to_owned());
            return;
        };
        let Some(saves) = save_dir(game) else {
            self.log
                .push("could not find the Documents folder".to_owned());
            return;
        };
        let stamp = format_stamp(&chrono::Local::now());
        match backup_coop_file(&saves, &root, &stamp) {
            Ok(_) => self.log.push(format!("saved co-op backup {stamp}")),
            Err(error) => self.failures.record(
                &mut self.log,
                plain_error("back up the co-op saves", &error),
            ),
        }
        self.refresh_saves();
    }

    fn restore_selected_backup(&mut self) {
        let (Some(game), Some(root), Some(stamp)) = (
            &self.game,
            self.session.host.coop_backup_root(),
            self.session.selected_backup.clone(),
        ) else {
            return;
        };
        if self.any_game_running {
            self.log
                .push("close the game before restoring saves".to_owned());
            return;
        }
        let Some(saves) = save_dir(game) else {
            self.log
                .push("could not find the Documents folder".to_owned());
            return;
        };
        let now = format_stamp(&chrono::Local::now());
        match restore_coop_backup(&saves, &root, &stamp, &now) {
            Ok(_) => self.log.push(format!(
                "restored co-op backup {stamp}; the co-op saves it replaced are in before-restore-{now}"
            )),
            Err(error) => self
                .failures
                .record(&mut self.log, plain_error("restore the co-op backup", &error)),
        }
        self.refresh_saves();
    }

    fn copy_normal_slot_into_coop(&mut self) {
        let (Some(game), Some(from)) = (&self.game, self.session.copy_from_slot) else {
            return;
        };
        if self.any_game_running {
            self.log
                .push("close the game before copying a save".to_owned());
            return;
        }
        let Some(saves) = save_dir(game) else {
            self.log
                .push("could not find the Documents folder".to_owned());
            return;
        };
        let to = match coop_copy_target_slot(&saves) {
            Ok(slot) => slot,
            Err(CoopTargetError::Full) => {
                self.log
                    .push("copy refused: the co-op save file has no empty slot left".to_owned());
                return;
            }
            Err(error) => {
                self.failures
                    .record(&mut self.log, plain_error("copy the save", &error));
                return;
            }
        };
        let stamp = format_stamp(&chrono::Local::now());
        if let Some(root) = self.session.host.coop_backup_root()
            && coop_gamedata_path(&saves).is_some_and(|path| path.is_file())
            && let Err(error) = backup_coop_file(&saves, &root, &format!("before-copy-{stamp}"))
        {
            self.failures.record(
                &mut self.log,
                plain_error("back up the co-op file before copying", &error),
            );
            return;
        }
        match copy_slot_into_coop(&saves, from, to) {
            Ok(_) => {
                self.log.push(format!(
                    "copied normal slot {} into co-op slot {}",
                    slot_label(from),
                    slot_label(to)
                ));
            }
            Err(error) => self
                .failures
                .record(&mut self.log, plain_error("copy the save", &error)),
        }
        self.refresh_saves();
    }

    fn follow_the_hosts_kind(&mut self) {
        if !self.session.link.guest
            || self.session.link.state != ConnectionState::Connected
            || self.session.guest_start_wait.is_some()
            || self.session.guest_waiting.is_some()
            || self.session.lobby_started
        {
            return;
        }
        let host_kind = self
            .session
            .link
            .member(HOST_MEMBER_SLOT)
            .and_then(|host| host.lobby)
            .map(|lobby| lobby.mode);
        let kind = followed_lobby_kind(self.session.lobby_mode, true, host_kind);
        if kind == self.session.lobby_mode {
            return;
        }
        self.log.push(format!(
            "lobby: following the host's kind of game (mode {kind})"
        ));
        self.session.lobby_mode = kind;
        self.session.tab_to_follow = Some(kind);
    }

    fn guest_plays_a_seat(&self) -> bool {
        self.session.lobby_mode == LOBBY_MODE_CONTINUE
            && self
                .session
                .guest_round
                .as_ref()
                .is_some_and(GuestSeatRound::seat_expected)
    }

    fn guest_session_path(&self) -> Option<std::path::PathBuf> {
        self.session
            .guest_round
            .as_ref()?
            .prepared()
            .map(|prepared| prepared.path.clone())
    }

    fn campaign_card(&self) -> Option<&CampaignCard> {
        self.session.guest_round.as_ref()?.card()
    }

    fn host_start_waiting(&self) -> bool {
        self.session.pending_host_start.is_some()
    }

    fn press_start(&mut self, net: &dyn LauncherNet, mode: u8, now_seconds: f64) {
        self.drop_seat_question(net);
        self.refresh_saves();
        let slot = self.session.selected_slot.and_then(|picked| {
            self.session
                .slots
                .iter()
                .find(|slot| slot.index == picked && slot.used)
                .cloned()
        });
        let guest = self.session.link.partner().map(|partner| partner.slot);
        let step = match (
            mode == LOBBY_MODE_CONTINUE,
            slot,
            guest,
            self.session.host_round.as_mut(),
        ) {
            (true, Some(slot), Some(guest), Some(round)) => {
                round.begin_start(net, guest, &slot, now_seconds)
            }
            (true, Some(slot), None, Some(round)) => {
                round.begin_alone(net, &slot);
                HostStartStep::LaunchNow
            }
            _ => HostStartStep::LaunchNow,
        };
        self.take_round_logs();
        match step {
            HostStartStep::LaunchNow => {
                if self.launch(Role::Host, mode) {
                    net.start_lobby(mode);
                    self.remember_host_start(net, mode);
                }
            }
            HostStartStep::Waiting => {
                self.session.pending_host_start = Some(mode);
            }
            HostStartStep::Stop(reason) => self.fail_launch(reason),
        }
    }

    fn scale_up_offered(&self) -> bool {
        let picked = self.selected_save().map(|slot| slot.index);
        scale_up_offered(ScaleUpInputs {
            viewer_is_guest: self.session.link.guest,
            continue_mode: self.session.lobby_mode == LOBBY_MODE_CONTINUE,
            already_started: self.session.lobby_started
                || self.session.pending_host_start.is_some()
                || self.session.host_started.is_some(),
            picked_slot: picked,
            guest_connected: self.session.link.partner().is_some(),
            picked_slot_has_seat: picked.and_then(|slot| {
                self.session
                    .host_round
                    .as_ref()
                    .and_then(|round| round.picked_slot_has_seat(slot))
            }),
            declined_slot: self.session.scale_up_declined,
        })
    }

    fn scale_up_guest_name(&self) -> Option<String> {
        self.session
            .link
            .partner()
            .map(|partner| partner.name.trim().to_owned())
    }

    fn decline_scale_up(&mut self) {
        self.session.scale_up_declined = self.session.selected_slot;
    }

    fn scale_up_partner(&mut self, net: &dyn LauncherNet) {
        let (Some(name), Some(round)) =
            (self.scale_up_guest_name(), self.session.host_round.as_mut())
        else {
            return;
        };
        if let Err(reason) = round.give_seat_copy(net, &name) {
            self.log.push(format!(
                "could not give {name} a copy of the host's save: {reason}"
            ));
            self.failures.record_detail(&self.log, reason.detail);
            self.session.scale_up_declined = self.session.selected_slot;
        }
        self.take_round_logs();
    }

    fn step_seat_round(&mut self, net: &dyn LauncherNet, now_seconds: f64) {
        self.step_seat_question(net, now_seconds);
        if let Some(step) = self
            .session
            .host_round
            .as_mut()
            .and_then(|round| round.tick(now_seconds))
        {
            self.on_start_gate(step, net);
        }
        if std::mem::take(&mut self.session.seat_flush_due)
            && let Some(round) = self.session.guest_round.as_mut()
        {
            round.flush(net);
        }
        self.session.scale_up_declined = declined_scale_up_kept(
            self.session.scale_up_declined,
            self.session.selected_slot,
            self.session.link.partner().is_some(),
        );
        self.send_card_for_pick(net);
        self.take_round_logs();
    }

    fn step_guest_launch(&mut self, now_seconds: f64) {
        self.step_guest_start(now_seconds);
        self.step_guest_wait(now_seconds);
    }

    fn play_without_coop(&mut self, profile: &'static GameProfile) -> Result<(), String> {
        if !self.choose_game(profile) {
            return Err("Finish the current game first.".to_owned());
        }
        if !self.session.host.game_pids(profile).is_empty() {
            return Err("The game is already running. Close it, then try again.".to_owned());
        }
        match self
            .session
            .host
            .open_url(&format!("{STEAM_RUN_URL_PREFIX}{}", profile.steam_app_id))
        {
            Ok(()) => {
                self.log
                    .push("asked Steam to start the game without co-op".to_owned());
                Ok(())
            }
            Err(error) => {
                self.failures
                    .record(&mut self.log, plain_error("open Steam", &error));
                Err("Steam could not be opened. Start Steam, then try again.".to_owned())
            }
        }
    }

    fn mark_hook_as_another_build(&mut self) {
        self.session.hook_of_another_build = true;
        self.session.hook_build_when_marked = self.active_installed_build();
        if self.mod_status == ModStatus::Current {
            self.mod_status = ModStatus::Outdated;
        }
        self.log.push(HOOK_OF_ANOTHER_BUILD_TEXT.to_owned());
    }

    fn follow_refreshed_cards(&mut self) {
        if let Some(cards) = self.session.host.cards() {
            let active = cards
                .iter()
                .find(|card| card.profile.game_id == self.profile.game_id)
                .cloned();
            self.game = active.as_ref().and_then(|card| card.install.clone());
            self.dll_source = active.as_ref().and_then(|card| card.dll_source.clone());
            self.mod_status = active.map_or(ModStatus::NotInstalled, |card| card.mod_status);
            self.cards = cards;
        }
        // An install since the mark replaced the hook, so it is no longer known to be of another build.
        if self.session.hook_of_another_build
            && self.active_installed_build() != self.session.hook_build_when_marked
        {
            self.session.hook_of_another_build = false;
        }
        if self.session.hook_of_another_build && self.mod_status == ModStatus::Current {
            self.mod_status = ModStatus::Outdated;
        }
        self.refresh_saves();
    }

    fn before_leaving(&mut self, net: &dyn LauncherNet) {
        if self.session.link.guest
            && let Some(round) = self.session.guest_round.as_mut()
        {
            round.flush(net);
        }
        self.session.pending_host_start = None;
        self.take_round_logs();
    }
}

impl NierLauncherSteps for NierLauncher {
    fn missing_hook_text(&self) -> String {
        format!(
            "No {} next to the launcher to install.",
            self.profile.hook_dll_name
        )
    }

    fn wanted_character_id(&self) -> Option<&str> {
        self.config
            .game
            .character_ids
            .get(self.profile.game_id)
            .map(String::as_str)
    }

    fn peer_character_id(&self) -> Option<&'static str> {
        self.session
            .link
            .partner_character()
            .and_then(|index| character_id_at(self.profile, index))
    }

    fn start_as_guest(&mut self, mode: u8) {
        if !self.session.link.guest
            || self.session.lobby_started
            || self.session.own_game_running
            || self.session.guest_start_wait.is_some()
        {
            self.log.push(
                "ignored a start from the host: not a guest, already started or already waiting"
                    .to_owned(),
            );
            return;
        }
        self.session.lobby_mode = mode;
        self.session.tab_to_follow = Some(mode);
        self.session.guest_start_wait = Some(GuestStartWait::new());
        self.log
            .push("the host started: your game launches as soon as you are ready".to_owned());
    }

    fn step_guest_start(&mut self, now_seconds: f64) {
        if self.session.guest_start_wait.is_none()
            || !self.session.link.guest
            || self.session.link.state != ConnectionState::Connected
            || self.session.host_deciding_on_your_save
        {
            return;
        }
        let own = self.own_lobby_ready();
        let seat_pending = self.guest_plays_a_seat()
            && !self
                .session
                .guest_round
                .as_ref()
                .is_some_and(GuestSeatRound::seat_written_this_session);
        let Some(step) = self
            .session
            .guest_start_wait
            .as_mut()
            .map(|wait| wait.step(own.ready, seat_pending, now_seconds))
        else {
            return;
        };
        match step {
            GuestStartStep::KeepWaiting => {}
            GuestStartStep::Begin => {
                self.session.guest_start_wait = None;
                self.begin_game_launch();
                self.session.lobby_started = true;
                self.session.guest_waiting = Some(GuestWaiting::new(own.mode));
                self.log
                    .push("waiting for the host's game to start".to_owned());
            }
            GuestStartStep::GiveUpOnSeat => {
                self.session.guest_start_wait = None;
                self.fail_launch(
                    "The host's save for your seat did not arrive in time, so the game was not started."
                        .to_owned(),
                );
            }
        }
    }

    fn active_installed_build(&self) -> Option<String> {
        self.cards
            .iter()
            .find(|card| card.profile.game_id == self.profile.game_id)
            .and_then(|card| card.installed_build.clone())
    }

    fn remember_host_start(&mut self, net: &dyn LauncherNet, mode: u8) {
        self.session.host_started = Some(mode);
        net.hold_late_starts(true);
    }

    fn watched_game_readiness(&self) -> GameReadiness {
        if self.session.link.guest {
            self.session.link.host_readiness()
        } else {
            self.session.link.partner_readiness()
        }
    }

    fn begin_game_launch(&mut self) {
        self.session.game_closed = false;
        self.session.follow_notice = None;
        self.session.game_linked_since_launch = false;
        self.session.partner_game_seen_linked =
            self.watched_game_readiness() != GameReadiness::NotLinked;
    }

    fn step_guest_wait(&mut self, now_seconds: f64) {
        let readiness = self.watched_game_readiness();
        let Some(waiting) = self.session.guest_waiting.as_mut() else {
            return;
        };
        let mode = waiting.mode;
        match waiting.step(readiness, now_seconds) {
            GuestWaitStep::KeepWaiting => {}
            GuestWaitStep::LaunchNow => {
                self.session.guest_waiting = None;
                self.session.lobby_started = false;
                self.launch(Role::Guest, mode);
            }
            GuestWaitStep::GiveUp => {
                self.session.guest_waiting = None;
                self.session.lobby_started = false;
                self.fail_launch(format!(
                    "the host's game did not start within {GUEST_WAIT_FOR_HOST_GAME_SECONDS:.0} s"
                ));
            }
        }
    }

    fn poll_game_process(&mut self, now_seconds: f64, ctx: &Context) {
        let pids = self.session.host.game_pids(self.profile);
        self.any_game_running = !pids.is_empty();
        self.session.own_game_running = self
            .session
            .game_watch
            .as_ref()
            .is_some_and(|watch| !watch.pids_running(&pids).is_empty());
        let Some(watch) = self.session.game_watch.as_mut() else {
            return;
        };
        match watch.step(&pids, now_seconds) {
            GameWatchStep::Waiting | GameWatchStep::Running => {}
            GameWatchStep::Exited => {
                self.session.game_watch = None;
                self.log.push("the game closed".to_owned());
                self.mark_game_closed();
                self.upload_after_game(ctx);
            }
            GameWatchStep::NeverAppeared => {
                self.session.game_watch = None;
                self.fail_launch(format!(
                    "the game did not start within {GAME_NEVER_APPEARED_SECONDS:.0} s"
                ));
                self.mark_game_closed();
            }
        }
    }

    fn mark_game_closed(&mut self) {
        let session_up = self.session.link.state == ConnectionState::Connected;
        let host_close_in_progress = self.session.quit_fallback.take().is_some()
            || self.session.follow_notice == Some(FollowNotice::HostGameClosed);
        let already_closed = self.session.game_closed;
        self.session.game_watch = None;
        self.session.own_game_running = false;
        self.session.seat_flush_due |= self.session.link.guest;
        self.session.game_closed = true;
        self.session.lobby_started = false;
        if !self.session.link.guest {
            self.session.host_started = None;
        }
        self.session.own_readiness = GameReadiness::NotLinked;
        if already_closed {
            return;
        }
        self.session.follow_notice = own_close_notice(session_up, host_close_in_progress);
        match self.session.follow_notice {
            Some(FollowNotice::HostGameClosed) => {
                self.log
                    .push("follow: this game is closed, as the host's game closed".to_owned());
            }
            Some(FollowNotice::YourGameClosed) if self.session.link.guest => self.log.push(
                "follow: your game closed during a session, relaunch and rejoin is offered"
                    .to_owned(),
            ),
            Some(FollowNotice::YourGameClosed) => self.log.push(
                "follow: your game closed during a session, the guest's game will be closed"
                    .to_owned(),
            ),
            None => {}
        }
    }

    fn step_follow_host_game(&mut self, now_seconds: f64) {
        let host_closed = host_game_closed(HostClosedInputs {
            guest: self.session.link.guest,
            session_up: self.session.link.state == ConnectionState::Connected,
            lobby_started: self.session.lobby_started,
            waiting_for_host_game: self.session.guest_waiting.is_some(),
            own_game_closed: self.session.game_closed,
            partner_seen_linked: self.session.partner_game_seen_linked,
            partner: self.watched_game_readiness(),
            notice_shown: self.session.follow_notice.is_some(),
        });
        if host_closed {
            self.log
                .push("follow: the host's game closed, asking this game to quit".to_owned());
            self.session.follow_notice = Some(FollowNotice::HostGameClosed);
            self.session.quit_request_pending = true;
            self.session.quit_fallback = Some(QuitFallback::new(now_seconds));
        }
        let Some(fallback) = self.session.quit_fallback.as_mut() else {
            return;
        };
        if fallback.step(now_seconds) != QuitStep::EndProcesses {
            return;
        }
        let pids = self
            .session
            .game_watch
            .as_ref()
            .map(|watch| watch.pids_running(&self.session.host.game_pids(self.profile)))
            .unwrap_or_default();
        if let Some(copy) = &self.session.second_copy {
            self.log
                .push("follow: the game did not quit in time, ending the second copy".to_owned());
            copy.force_kill_tree();
        }
        if pids.is_empty() {
            if self.session.second_copy.is_none() {
                self.log.push(
                    "follow: the game did not quit in time and no watched process is left to end"
                        .to_owned(),
                );
            }
            return;
        }
        self.log.push(format!(
            "follow: the game did not quit in time, ending process {pids:?}"
        ));
        end_processes(&pids);
    }

    fn remember_launch(&mut self, role: Role, mode: u8, resolved: &ResolvedLaunch) {
        let slot = resolved
            .boot_slot
            .or(resolved.new_game.as_ref().map(|(slot, _)| *slot));
        self.session.last_launch = Some(LastLaunch {
            guest: role == Role::Guest,
            mode,
            slot,
        });
    }

    fn write_character_file(&mut self, role: Role) {
        let Some(game) = &self.game else {
            return;
        };
        let is_guest = role == Role::Guest;
        let character_id = self.own_character_id(is_guest);
        let partner_id = self.partner_character_id(is_guest);
        self.log.push(format!(
            "{}: playing as {character_id}, the other player as {} ({}), start {:?}",
            game.profile.display_name,
            partner_id.unwrap_or("not known yet"),
            role.text(),
            self.launch_start()
        ));
        if let Err(error) = write_character(
            game.profile,
            &game.game_dir,
            role.text(),
            character_id,
            partner_id,
        ) {
            self.failures
                .record(&mut self.log, plain_error("write the character", &error));
        }
        if let Err(error) = write_start(game.profile, &game.game_dir, self.launch_start()) {
            self.failures
                .record(&mut self.log, plain_error("write the start point", &error));
        }
    }

    fn write_boot_settings(&mut self, resolved: &ResolvedLaunch) {
        let Some(game) = &self.game else {
            return;
        };
        let block_saves = false;
        let coop_file = save_dir(game).and_then(|saves| coop_gamedata_path(&saves));
        self.log.push(match coop_file {
            Some(path) => format!(
                "co-op save file: {} ({})",
                path.display(),
                std::fs::metadata(&path).map_or_else(
                    |_| "missing".to_owned(),
                    |meta| format!("{} bytes", meta.len())
                )
            ),
            None => "co-op save file: no save folder found".to_owned(),
        });
        let written = match &resolved.new_game {
            Some((slot, name)) => {
                write_new_game(game.profile, &game.game_dir, *slot, name, block_saves)
            }
            None => write_boot(
                game.profile,
                &game.game_dir,
                resolved.boot_slot,
                block_saves,
            ),
        }
        .and_then(|()| {
            write_coop_save_file(
                game.profile,
                &game.game_dir,
                resolved.coop_save_file.as_deref(),
            )
        });
        if let Err(error) = written {
            self.failures.record(
                &mut self.log,
                plain_error("write the boot settings", &error),
            );
        }
    }

    fn plan_launch(&self, mode: u8) -> Option<ResolvedLaunch> {
        if mode == LOBBY_MODE_CONTINUE && self.session.link.guest && self.guest_plays_a_seat() {
            return self.seat_launch();
        }
        let new_game_name = self.name_check().ok();
        let plan = resolve_mode(mode, self.continue_slot(), new_game_name)?;
        match plan {
            LaunchMode::Continue { slot } => Some(ResolvedLaunch {
                name: slot_player_name(&self.session.slots, Some(slot))
                    .unwrap_or_else(|| self.effective_player_name()),
                boot_slot: Some(slot),
                new_game: None,
                coop_save_file: None,
            }),
            LaunchMode::NewGame { name } => Some(ResolvedLaunch {
                boot_slot: None,
                new_game: Some((new_game_slot(&self.session.slots)?, name.clone())),
                name,
                coop_save_file: None,
            }),
        }
    }

    fn continue_slot(&self) -> Option<u8> {
        // The hook of such a game picks the newest co-op save itself, so the slot is only a token.
        self.session.selected_slot.or(self
            .profile
            .support
            .hook_runs_the_campaign_start
            .then_some(0))
    }

    fn resolve_launch(&mut self, mode: u8) -> Option<ResolvedLaunch> {
        let new_game = self.plan_launch(mode)?.new_game.is_some();
        if new_game {
            if !self.any_game_running {
                self.ensure_coop_file();
            }
            self.refresh_saves();
        }
        let resolved = self.plan_launch(mode)?;
        if let Some((slot, name)) = &resolved.new_game {
            self.log.push(format!(
                "starting a new co-op game in slot {} as {name}",
                slot_label(*slot)
            ));
            self.config.game.player_name = Some(name.clone());
            self.save_config();
        }
        Some(resolved)
    }

    fn ensure_coop_file(&mut self) {
        let Some(saves) = self.game.as_ref().and_then(save_dir) else {
            return;
        };
        let Some(target) = coop_gamedata_path(&saves) else {
            return;
        };
        if target.is_file() {
            return;
        }
        let vanilla = gamedata_path(&saves).and_then(|path| std::fs::read(path).ok());
        match fresh_coop_file(vanilla.as_deref()) {
            Ok(bytes) => match std::fs::write(&target, bytes) {
                Ok(()) => self.log.push("made a fresh co-op save file".to_owned()),
                Err(error) => self.failures.record(
                    &mut self.log,
                    plain_error("write the co-op save file", &error),
                ),
            },
            Err(SlotError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                self.log
                    .push("no normal save file yet: the game makes the co-op save".to_owned());
            }
            Err(error) => self.failures.record(
                &mut self.log,
                plain_error("make a fresh co-op save file", &error),
            ),
        }
    }

    fn fail_launch(&mut self, message: String) {
        self.log.push(message);
    }

    fn write_settings_file(&mut self) {
        let Some(game) = &self.game else {
            return;
        };
        if let Err(error) = write_settings(
            game.profile,
            &game.game_dir,
            &self.player_settings(),
            &self.config.game.session_options(),
        ) {
            self.failures.record(
                &mut self.log,
                plain_error("write the game settings", &error),
            );
        }
        if offers_keyboard_mouse_fixes(game.profile)
            && let Err(error) = write_keyboard_mouse(
                game.profile,
                &game.game_dir,
                self.config.game.keyboard_mouse,
            )
        {
            self.failures.record(
                &mut self.log,
                plain_error("write the keyboard and mouse setting", &error),
            );
        }
        if let Err(error) = write_dev_switches(game.profile, &game.game_dir, crate::DEV_BUILD) {
            self.failures
                .record(&mut self.log, plain_error("write the dev switches", &error));
        }
    }

    fn launch_second_copy(&mut self, role: Role, resolved: &ResolvedLaunch) {
        if !crate::DEV_BUILD {
            self.log.push("the game is already running".to_owned());
            self.session.lobby_started = false;
            return;
        }
        let (Some(game), Some(port)) = (self.game.clone(), self.session.link_port) else {
            self.fail_second_copy(PlainError::plain(
                "no game or no link port for a second copy",
            ));
            return;
        };
        if let Some(message) =
            mod_mismatch(game.profile, &game.game_dir, self.dll_source.as_deref())
        {
            self.fail_second_copy(PlainError::plain(message));
            return;
        }
        if !lobby_picks_character_id(game.profile) {
            self.write_boot_settings(resolved);
        }
        self.write_settings_file();
        let log_path = self.start_game_log(role);
        let command = match build_command(
            &game,
            &self.settings,
            port,
            &resolved.name,
            resolved.boot_slot,
            resolved
                .new_game
                .as_ref()
                .map(|(slot, name)| (*slot, name.as_str())),
            log_path.as_deref(),
        ) {
            Ok(mut command) => {
                if lobby_picks_character_id(game.profile) {
                    command.envs.extend(character_environment(
                        role.text(),
                        self.own_character_id(role == Role::Guest),
                        self.partner_character_id(role == Role::Guest),
                    ));
                    command.envs.extend(start_environment(self.launch_start()));
                }
                command
            }
            Err(error) => {
                self.fail_second_copy(PlainError::from_text("start a second copy", &error));
                return;
            }
        };
        match start_second_copy(&command, &NIER_APP) {
            Ok(copy) => {
                self.log.push(format!(
                    "started a second game copy as the {}",
                    if role == Role::Host { "host" } else { "guest" }
                ));
                self.session.second_copy = Some(copy);
            }
            Err(error) => {
                self.fail_second_copy(PlainError::from_text("start a second copy", &error))
            }
        }
    }

    fn switch_launcher_log(&mut self, role: Role) {
        if self.session.role_log_chosen {
            return;
        }
        self.session.role_log_chosen = true;
        self.write_new_log_lines();
        let Some(dir) = self.session.host.logs_dir() else {
            return;
        };
        self.log_writer =
            LogWriter::start(&dir, launcher_log_name(role), NIER_APP.build_commit).ok();
        self.log_written = 0;
        self.write_new_log_lines();
    }

    fn start_game_log(&mut self, role: Role) -> Option<String> {
        let path = self.session.host.logs_dir()?.join(game_log_name(role));
        if let Err(error) = std::fs::create_dir_all(path.parent()?).and_then(|()| rotate_log(&path))
        {
            self.failures
                .record(&mut self.log, plain_error("rotate the game log", &error));
        }
        Some(path_as_the_game_sees_it(&path))
    }

    fn fail_second_copy(&mut self, plain: PlainError) {
        self.session.lobby_started = false;
        self.failures.record(&mut self.log, plain);
    }

    fn poll_second_copy(&mut self) {
        let Some(copy) = &self.session.second_copy else {
            return;
        };
        let output = copy.take_output();
        self.log.extend(
            output
                .lines
                .into_iter()
                .map(|line| format!("[copy] {line}")),
        );
        let Some(exit) = output.exit else {
            return;
        };
        self.session.second_copy = None;
        self.mark_game_closed();
        if exit.seconds < EARLY_EXIT_SECONDS {
            self.log.push(format!(
                "the second copy closed after {:.0} s (exit {}); see second-copy.log",
                exit.seconds,
                exit.code
                    .map_or_else(|| "none".to_owned(), |code| code.to_string())
            ));
        }
    }

    #[cfg(feature = "snapshots")]
    fn hold_campaign_card(&mut self, card: CampaignCard) {
        let mut round = GuestSeatRound::new(None, Vec::new(), std::path::PathBuf::new());
        round.on_event(
            &crate::net::StubNet,
            &LauncherEvent::CampaignCardReceived { card },
        );
        self.session.guest_round = Some(round);
    }

    #[cfg(feature = "snapshots")]
    fn hold_card_without_seat(&mut self) {
        let Some(slot) = self.selected_save().cloned() else {
            return;
        };
        let mut round = HostSeatRound::new(std::path::PathBuf::new());
        round.hold_card_without_seat(slot);
        self.session.host_round = Some(round);
    }

    fn feed_seat_rounds(&mut self, event: &LauncherEvent, net: &dyn LauncherNet) {
        let saved_on_the_host =
            !self.session.link.guest && matches!(event, LauncherEvent::GameSaved { .. });
        let seat_while_playing =
            self.session.own_game_running && matches!(event, LauncherEvent::SeatReceived { .. });
        if seat_while_playing {
            self.log.push(
                "a save from the host arrived while your game is running; it was not written to your session file"
                    .to_owned(),
            );
        }
        if !saved_on_the_host
            && !seat_while_playing
            && let Some(round) = self.session.guest_round.as_mut()
        {
            round.on_event(net, event);
        }
        let step = if self.session.link.guest {
            None
        } else {
            self.session
                .host_round
                .as_mut()
                .and_then(|round| round.on_event(net, event))
        };
        self.take_round_logs();
        if let Some(step) = step {
            self.on_start_gate(step, net);
        }
    }

    fn on_start_gate(&mut self, step: StartGateStep, net: &dyn LauncherNet) {
        let Some(mode) = self.session.pending_host_start.take() else {
            return;
        };
        match step {
            StartGateStep::Launch => {
                if self.launch(Role::Host, mode) {
                    net.start_lobby(mode);
                    self.remember_host_start(net, mode);
                }
            }
            StartGateStep::Stop(reason) => self.fail_launch(reason),
            StartGateStep::Wait => self.session.pending_host_start = Some(mode),
        }
    }

    fn send_card_for_pick(&mut self, net: &dyn LauncherNet) {
        let open = matches!(
            self.session.link.state,
            ConnectionState::Hosting | ConnectionState::Connected
        );
        if self.session.link.guest
            || !open
            || self.session.lobby_mode != LOBBY_MODE_CONTINUE
            || self.session.pending_host_start.is_some()
            || self.session.host_started.is_some()
        {
            return;
        }
        let Some(slot) = self.session.selected_slot.and_then(|picked| {
            self.session
                .slots
                .iter()
                .find(|slot| slot.index == picked && slot.used)
                .cloned()
        }) else {
            return;
        };
        if let Some(round) = self.session.host_round.as_mut()
            && round.card_slot() != Some(slot.index)
        {
            round.pick(net, &slot);
        }
    }

    fn take_round_logs(&mut self) {
        if let Some(round) = self.session.host_round.as_mut() {
            let lines = FailureLines {
                lines: std::mem::take(&mut round.log),
                details: round.failures.take_details(),
            };
            self.failures.record_lines(&mut self.log, lines);
        }
        if let Some(round) = self.session.guest_round.as_mut() {
            let lines = FailureLines {
                lines: std::mem::take(&mut round.log),
                details: round.failures.take_details(),
            };
            self.failures.record_lines(&mut self.log, lines);
        }
    }

    fn seat_launch(&self) -> Option<ResolvedLaunch> {
        let file = self
            .session
            .guest_round
            .as_ref()?
            .session_file_name()?
            .to_owned();
        let name = self
            .campaign_card()
            .and_then(|card| card.second_seat.as_ref())
            .map(|seat| seat.summary.name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.player_name());
        Some(ResolvedLaunch {
            name,
            boot_slot: Some(0),
            new_game: None,
            coop_save_file: Some(file),
        })
    }

    fn set_aside_lost_campaigns(&mut self) {
        if self.any_game_running || self.session.slots.is_empty() {
            return;
        }
        let Some(coop) = self
            .game
            .as_ref()
            .and_then(save_dir)
            .and_then(|dir| coop_gamedata_path(&dir))
        else {
            return;
        };
        match drop_lost_campaigns(&coop, &self.session.slots) {
            Ok(moved) => {
                for aside in moved {
                    self.log.push(format!(
                        "co-op slot {} no longer holds its campaign's save; the campaign and its second seat were moved aside ({})",
                        aside.host_slot,
                        aside
                            .seat
                            .or(aside.record)
                            .map_or_else(|| "nothing stored".to_owned(), |path| path.display().to_string())
                    ));
                }
            }
            Err(error) => self.failures.record(
                &mut self.log,
                plain_error("move a lost campaign aside", &error),
            ),
        }
    }

    fn ensure_seat_rounds(&mut self) {
        if !self.profile.support.saves {
            self.session.host_round = None;
            self.session.guest_round = None;
            return;
        }
        let saves = self.game.as_ref().and_then(save_dir);
        let coop = saves.as_deref().and_then(coop_gamedata_path);
        match (&coop, &self.session.host_round) {
            (Some(path), Some(round)) if round.coop_file() == path.as_path() => {}
            (Some(path), _) => self.session.host_round = Some(HostSeatRound::new(path.clone())),
            (None, _) => self.session.host_round = None,
        }
        let folder = coop
            .as_ref()
            .and_then(|path| path.parent().map(std::path::Path::to_path_buf));
        let current = self
            .session
            .guest_round
            .as_ref()
            .map(GuestSeatRound::save_folder);
        if current == Some(folder.as_deref()) {
            return;
        }
        let Some(backups) = self
            .session
            .host
            .data_dir()
            .map(|dir| seat_backups_dir(&dir))
        else {
            return;
        };
        let templates = [saves.as_deref().and_then(gamedata_path), coop.clone()]
            .into_iter()
            .flatten()
            .collect();
        self.session.guest_round = Some(GuestSeatRound::new(folder, templates, backups));
    }
}
