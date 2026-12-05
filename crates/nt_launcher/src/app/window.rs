use std::sync::Arc;

use eframe::egui::{Context, ViewportCommand};
use kindred_launcher::launcher::RestartRequest;
use kindred_launcher_core::plain_error::plain_error;
use nt_launcher_core::{default_profile, iroh_factory, nier_iroh_config, profile_by_id};

use crate::app::join_links::JoinLinksExt;
use crate::app::{NetForms, NierLauncher, NierLauncherExt, Tab};
use crate::join_link::{
    JoinListener, LinkArgument, link_argument, port_file_path, system_registry,
};
use crate::lobby::character_picked_in_lobby;
use crate::net::{LauncherCore, LauncherNet, StubNet};

pub fn new_forms(launcher: &mut NierLauncher, restart: &RestartRequest) -> NetForms {
    let tab = Tab::from_restart_value(restart.tab.as_deref());
    if restart.tab.is_some() {
        launcher.open_game(default_profile());
        launcher.screen = Tab::restart_screen(restart.tab.as_deref());
    }
    let core = match LauncherCore::for_game(
        launcher.profile,
        &launcher.effective_player_name(),
        iroh_factory(nier_iroh_config()),
    ) {
        Ok(core) => Some(Arc::new(core)),
        Err(error) => {
            launcher
                .failures
                .record(&mut launcher.log, plain_error("start networking", &error));
            None
        }
    };
    start_join_links(launcher);
    launcher.session.name_sent_to_core = launcher.effective_player_name();
    launcher.session.game_id_sent_to_core = launcher.profile.game_id;
    let session_options = launcher.config.game.session_options();
    if let Some(core) = &core {
        core.set_player_settings(launcher.player_settings());
        core.set_session_options(session_options);
    }
    launcher.session.link_port = core.as_ref().map(|core| core.link_port());
    let net: Arc<dyn LauncherNet> = match &core {
        Some(core) => core.clone(),
        None => Arc::new(StubNet),
    };
    launcher.session.core = core;
    let mut forms = NetForms::new(net);
    forms.tab = tab;
    forms.session_options = session_options;
    forms
}

fn start_join_links(launcher: &mut NierLauncher) {
    launcher.session.link_registry = system_registry();
    launcher.follow_join_link_setting();
    let link = link_argument(
        std::env::args_os()
            .skip(1)
            .filter_map(|argument| argument.into_string().ok()),
    );
    launcher.session.link_waiting = match link {
        LinkArgument::Link(link) => Some(link),
        LinkArgument::Refused(reason) => {
            launcher.log.push(format!("ignored a join link: {reason}"));
            None
        }
        LinkArgument::Absent => None,
    };
    launcher.session.join_listener = port_file_path().and_then(|file| {
        JoinListener::start(&file)
            .inspect_err(|error| {
                launcher
                    .log
                    .push(format!("join links cannot reach this launcher: {error}"));
            })
            .ok()
    });
}

/// Offers the newest join link that reached this launcher, from its own command line or handed over by a
/// launcher started for the link, and brings the window to the front for it.
pub fn follow_join_links(launcher: &mut NierLauncher, forms: &mut NetForms, ctx: &Context) {
    let mut link = launcher.session.link_waiting.take();
    while let Some(next) = launcher
        .session
        .join_listener
        .as_ref()
        .and_then(JoinListener::next_link)
    {
        link = Some(next);
    }
    let Some(link) = link else {
        return;
    };
    forms.offer_join_link(&link);
    if let Some(profile) = link.game_id.and_then(profile_by_id) {
        launcher.choose_game(profile);
    }
    launcher
        .log
        .push("a join link asked to join a lobby".to_owned());
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

pub fn run_frame(launcher: &mut NierLauncher, forms: &mut NetForms, now: f64) {
    for detail in forms.poll() {
        launcher.failures.record_detail(&launcher.log, detail);
    }
    if let Some(core) = launcher.session.core.clone() {
        let name = launcher.effective_player_name();
        if name != launcher.session.name_sent_to_core {
            core.set_player_name(&name);
            launcher.session.name_sent_to_core = name;
        }
        if launcher.profile.game_id != launcher.session.game_id_sent_to_core {
            core.set_game(launcher.profile);
            launcher.session.character_sent = None;
            launcher.session.game_id_sent_to_core = launcher.profile.game_id;
        }
        let events = core.drain_events();
        launcher.note_events(&events, &*forms.net);
        if !launcher.session.link.guest {
            forms.session_options = launcher.config.game.session_options();
        }
        launcher.session.link = core.link_status();
        launcher.follow_the_hosts_kind();
    }
    if let Some(guest) = &launcher.session.guest_core {
        guest.drain_events();
    }
    launcher.step_seat_round(&*forms.net, now);
    let ready = launcher.own_lobby_ready();
    if launcher.session.lobby_sent != Some(ready) {
        forms.net.send_lobby_ready(ready);
        launcher.session.lobby_sent = Some(ready);
    }
    if launcher.session.link.guest {
        let body = launcher.own_lobby_body();
        if launcher.session.body_sent != Some(body) {
            forms.net.send_lobby_body(body);
            launcher.session.body_sent = Some(body);
        }
    }
    if character_picked_in_lobby(launcher.profile, launcher.session.link.rules)
        && let Some(index) = launcher.own_character_index(launcher.session.link.guest)
        && launcher.session.character_sent != Some(index)
    {
        forms.net.send_lobby_character(index);
        launcher.session.character_sent = Some(index);
    }
    if launcher.take_quit_request() {
        forms.net.ask_game_to_quit();
    }
}

pub fn finish(launcher: &mut NierLauncher) {
    if let Some(core) = &launcher.session.core {
        core.shutdown();
    }
    if let Some(guest) = &launcher.session.guest_core {
        guest.shutdown();
    }
    launcher.release_game_link();
}
