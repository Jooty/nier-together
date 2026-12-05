use crate::app::nier_launcher_ext::NierLauncherSteps;
use crate::app::nier_state::ResolvedLaunch;
use eframe::egui::{Context, Rect, Ui};

use nt_launcher_core::{ALL_PROFILES, GameProfile, default_profile};

use crate::app::motion::page_section;
use crate::app::pages::boot_console::draw_boot_console;
use crate::app::pages::continue_game::draw_continue;
use crate::app::pages::delete_saves_menu::draw_delete_saves_menu;
use crate::app::pages::ended_lobby::draw_ended_lobby;
use crate::app::pages::game_row::draw_game_row;
use crate::app::pages::keyboard_mouse_dialog::draw_keyboard_mouse_dialog;
use crate::app::pages::lobby::session_open;
use crate::app::pages::map_dialog::draw_map_dialog;
use crate::app::pages::new_game::draw_new_game;
use crate::app::pages::nier_tabs::{
    Tab, follow_the_lobby_tab, follow_the_session_ends, on_a_lobby_tab,
};
use crate::app::pages::scale_up_dialog::draw_scale_up_dialog;
use crate::app::pages::settings_in_game::draw_in_game_section;
use crate::app::pages::settings_saves::draw_saves_section;
use crate::app::pages::settings_start::draw_start_section;
use crate::app::pages::ticket_dialog::draw_ticket_dialog;
use crate::app::window::{finish, follow_join_links, new_forms, run_frame};
use crate::app::{
    KeyboardMouseExt, NetForms, NierLauncher, NierLauncherExt, NierSession, OwnGameState, Screen,
    Session, SettingsSlot,
};
use crate::config::NierSettings;
use crate::home::GameCard;
use crate::lobby::lobby_picks_character_id;
use crate::second_copy::BOOT_SLOT_ENV;
use crate::two_copies::{adopt_host_core_in_forms, open_linked_cores};
use kindred_launcher::launcher::RestartRequest;
use kindred_launcher::pages::{draw_settings, draw_tab_bar};
use kindred_launcher::two_copies::{TwoCopiesSpec, TwoCopyPorts};

const BOOT_SLOT_ZERO_ENVS: &[(&str, &str)] = &[(BOOT_SLOT_ENV, "0")];

const NIER_TWO_COPIES_SPEC: TwoCopiesSpec = TwoCopiesSpec {
    guest_start_delay_seconds: 5.0,
    host_envs: BOOT_SLOT_ZERO_ENVS,
    guest_envs: BOOT_SLOT_ZERO_ENVS,
    ..TwoCopiesSpec::DEFAULT
};

fn prepare_both_copies(launcher: &mut NierLauncher) {
    launcher.ensure_coop_file();
    let resolved = ResolvedLaunch {
        name: launcher.effective_player_name(),
        boot_slot: Some(0),
        new_game: None,
        coop_save_file: None,
    };
    launcher.write_boot_settings(&resolved);
    launcher.write_settings_file();
}

impl Session for NierSession {
    type Game = GameProfile;
    type Settings = NierSettings;
    type Forms = NetForms;
    type PageKey = (Screen, Tab, &'static str, bool);

    fn games() -> &'static [&'static GameProfile] {
        ALL_PROFILES
    }

    fn default_game() -> &'static GameProfile {
        default_profile()
    }

    fn new_forms(launcher: &mut NierLauncher, restart: &RestartRequest) -> NetForms {
        new_forms(launcher, restart)
    }

    fn frame(launcher: &mut NierLauncher, forms: &mut NetForms, now_seconds: f64) {
        run_frame(launcher, forms, now_seconds);
    }

    fn on_exit(launcher: &mut NierLauncher, _forms: &mut NetForms) {
        finish(launcher);
    }

    fn player_name(launcher: &NierLauncher) -> String {
        launcher.effective_player_name()
    }

    fn own_game_state(launcher: &NierLauncher) -> OwnGameState {
        OwnGameState {
            running: launcher.session.own_game_running,
            linked: launcher.session.link.game_linked,
        }
    }

    fn apply_settings(launcher: &mut NierLauncher) {
        launcher.apply_settings();
    }

    fn has_settings_extra(slot: SettingsSlot, launcher: &NierLauncher) -> bool {
        match slot {
            SettingsSlot::LeftEnd => true,
            SettingsSlot::RightMiddle => lobby_picks_character_id(launcher.profile),
            SettingsSlot::RightEnd => launcher.profile.support.saves,
        }
    }

    fn draw_settings_extra(
        slot: SettingsSlot,
        ui: &mut Ui,
        launcher: &mut NierLauncher,
        forms: &mut NetForms,
    ) {
        match slot {
            SettingsSlot::LeftEnd => {
                page_section(ui, 2, |ui| draw_in_game_section(ui, launcher, forms));
            }
            SettingsSlot::RightMiddle => {
                page_section(ui, 3, |ui| draw_start_section(ui, launcher));
            }
            SettingsSlot::RightEnd => {
                page_section(ui, 5, |ui| draw_saves_section(ui, launcher));
            }
        }
    }

    fn two_copies_spec() -> Option<TwoCopiesSpec> {
        Some(NIER_TWO_COPIES_SPEC)
    }

    fn open_two_copy_links(launcher: &mut NierLauncher) -> Result<TwoCopyPorts, String> {
        let ports = open_linked_cores(launcher, &NIER_TWO_COPIES_SPEC)?;
        prepare_both_copies(launcher);
        Ok(ports)
    }

    fn two_copies_started(launcher: &mut NierLauncher, forms: &mut NetForms) {
        adopt_host_core_in_forms(launcher, forms);
    }

    fn game_switch_allowed(&self) -> bool {
        !self.lobby_started && self.game_watch.is_none()
    }

    fn refresh(launcher: &mut NierLauncher) {
        launcher.follow_refreshed_cards();
    }

    fn poll_background(launcher: &mut NierLauncher) {
        launcher.poll_second_copy();
    }

    fn tick(launcher: &mut NierLauncher, now_seconds: f64, ctx: &Context) {
        if now_seconds - launcher.session.last_game_poll >= crate::app::GAME_POLL_SECONDS {
            launcher.session.last_game_poll = now_seconds;
            launcher.poll_game_process(now_seconds, ctx);
        }
        launcher.step_guest_launch(now_seconds);
        launcher.step_follow_host_game(now_seconds);
    }

    fn before_page(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) -> bool {
        follow_join_links(launcher, forms, ui.ctx());
        follow_the_session_ends(forms.tab, launcher, forms);
        if forms.console.is_some() {
            draw_boot_console(ui, launcher, forms);
            return true;
        }
        follow_the_lobby_tab(&mut forms.tab, launcher);
        forms.lobby_open = session_open(forms);
        if forms.lobby_open || launcher.screen != Screen::Game {
            forms.ended_lobby = None;
        }
        forms.ended = forms.ended_lobby.is_some() && on_a_lobby_tab(forms.tab);
        if !forms.lobby_open
            && !forms.ended
            && on_a_lobby_tab(forms.tab)
            && launcher.screen == Screen::Game
        {
            launcher.screen = Screen::Home;
        }
        false
    }

    fn page_key(launcher: &NierLauncher, forms: &NetForms) -> Self::PageKey {
        (
            launcher.screen,
            forms.tab,
            launcher.profile.game_id,
            forms.lobby_open || forms.ended,
        )
    }

    fn draw_game_bar(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
        if forms.ended {
            draw_tab_bar(ui, &mut forms.tab, launcher, &[]);
        } else {
            draw_tab_bar(ui, &mut forms.tab, launcher, Tab::shown(forms.lobby_open));
        }
    }

    fn draw_game_page(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
        match forms.tab {
            _ if forms.ended => draw_ended_lobby(ui, launcher, forms),
            Tab::NewGame => draw_new_game(ui, launcher, forms),
            Tab::Continue => draw_continue(ui, launcher, forms),
            Tab::Settings => draw_settings(ui, launcher, forms),
        }
    }

    fn home_switch_locked(launcher: &NierLauncher, forms: &NetForms) -> bool {
        !launcher.can_switch_game() || session_open(forms)
    }

    fn draw_home_row(
        ui: &mut Ui,
        rect: Rect,
        launcher: &mut NierLauncher,
        forms: &mut NetForms,
        card: &GameCard,
        switch_locked: bool,
    ) {
        draw_game_row(ui, rect, launcher, forms, card, switch_locked);
    }

    fn draw_overlays(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
        let ended = forms.ended;
        let link_dialog_open = forms
            .join_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.from_link);
        if forms.join_dialog.is_some() && (launcher.screen == Screen::Home || link_dialog_open) {
            draw_ticket_dialog(ui, launcher, forms);
        }
        if forms.map_dialog_open {
            if launcher.screen == Screen::Game && forms.tab == Tab::NewGame && !ended {
                draw_map_dialog(ui, launcher, forms);
            } else {
                forms.map_dialog_open = false;
            }
        }
        if launcher.screen == Screen::Game
            && forms.tab == Tab::Continue
            && !ended
            && launcher.scale_up_offered()
        {
            draw_scale_up_dialog(ui, launcher, forms);
        }
        if launcher.screen == Screen::Game {
            if on_a_lobby_tab(forms.tab)
                && !ended
                && forms.console.is_none()
                && !forms.map_dialog_open
                && !launcher.scale_up_offered()
                && launcher.keyboard_mouse_offer_due()
            {
                draw_keyboard_mouse_dialog(ui, launcher);
            }
        } else {
            launcher.forget_controller_check();
        }
        if launcher.screen == Screen::Home {
            draw_delete_saves_menu(ui, launcher, forms);
        } else {
            launcher.session.coop_save_menu = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_copies_boot_slot_zero_and_the_guest_starts_within_ten_seconds() {
        let boot_slot_zero = [("NIERTOGETHER_BOOT_SLOT", "0")];
        assert_eq!(NIER_TWO_COPIES_SPEC.host_envs, boot_slot_zero);
        assert_eq!(NIER_TWO_COPIES_SPEC.guest_envs, boot_slot_zero);
        const { assert!(NIER_TWO_COPIES_SPEC.guest_start_delay_seconds < 10.0) };
    }

    #[test]
    fn opening_the_links_writes_the_settings_dev_switches_and_default_coop_save() {
        let config = crate::nier_app::nier_config();
        config.install();
        let game_dir = std::env::temp_dir().join(format!("nt-two-copies-{}", std::process::id()));
        std::fs::create_dir_all(&game_dir).unwrap();
        let mut launcher = NierLauncher::from_parts(
            &config,
            crate::config::LauncherConfig::<NierSettings>::default(),
            None,
        );
        launcher.profile = &nt_launcher_core::REPLICANT;
        launcher.game = Some(crate::home::GameInstall {
            profile: &nt_launcher_core::REPLICANT,
            game_dir: game_dir.clone(),
            steamapps_dir: "steamapps".into(),
            proton_prefix: None,
        });
        let link_file = game_dir.join(nt_launcher_core::REPLICANT.link_file_name);
        std::fs::write(&link_file, "coop_save_file = \"stale\"\n").unwrap();
        NierSession::open_two_copy_links(&mut launcher).unwrap();
        let written = std::fs::read_to_string(&link_file).unwrap();
        std::fs::remove_dir_all(&game_dir).unwrap();
        assert!(written.contains("keep_running = true"), "{written}");
        assert!(
            written.contains("dev_no_focus_menu = true") == crate::DEV_BUILD,
            "{written}"
        );
        assert!(!written.contains("stale"), "{written}");
        assert!(written.contains("boot_slot = 0"), "{written}");
    }
}
