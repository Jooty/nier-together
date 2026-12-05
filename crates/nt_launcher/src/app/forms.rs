use std::sync::Arc;
use std::time::Instant;

use eframe::egui::Context;
use kindred_launcher_core::plain_error::PlainError;
use nt_launcher_core::{ConsoleClock, ConsoleTask};

use crate::app::{ConsoleRun, EndedLobby, JoinDialog, LobbyFailure, Tab, Task};
use crate::join_link::JoinLink;
use crate::net::{LauncherNet, NetError, NetState, SessionOptions};

pub struct NetForms {
    pub net: Arc<dyn LauncherNet>,
    pub join_ticket: String,
    pub join_dialog: Option<JoinDialog>,
    pub map_dialog_open: bool,
    pub console: Option<ConsoleRun>,
    pub lobby_failure: Option<LobbyFailure>,
    pub ended_lobby: Option<EndedLobby>,
    pub session_options: SessionOptions,
    pub tab: Tab,
    pub(super) lobby_open: bool,
    pub(super) ended: bool,
    pub host_result: Option<Result<String, NetError>>,
    pub join_result: Option<Result<(), NetError>>,
    host_task: Option<Task<Result<String, NetError>>>,
    join_task: Option<Task<Result<(), NetError>>>,
    abandoned: bool,
    closing: bool,
}

impl NetForms {
    pub fn new(net: Arc<dyn LauncherNet>) -> Self {
        Self {
            net,
            join_ticket: String::new(),
            join_dialog: None,
            map_dialog_open: false,
            console: None,
            lobby_failure: None,
            ended_lobby: None,
            session_options: SessionOptions::default(),
            tab: Tab::NewGame,
            lobby_open: false,
            ended: false,
            host_result: None,
            join_result: None,
            host_task: None,
            join_task: None,
            abandoned: false,
            closing: false,
        }
    }

    pub fn poll(&mut self) -> Vec<String> {
        let mut failures = Vec::new();
        if let Some(result) = self.host_task.as_ref().and_then(Task::try_take) {
            self.host_task = None;
            self.host_result = Some(plain_net_result("start hosting", result, &mut failures));
            // The network answers in order, so the session asked to close before this host is gone.
            self.closing = false;
        }
        if let Some(result) = self.join_task.as_ref().and_then(Task::try_take) {
            self.join_task = None;
            self.join_result = Some(plain_net_result("join the game", result, &mut failures));
            self.closing = false;
        }
        if self.closing
            && matches!(
                self.net.status().state,
                NetState::Idle | NetState::Failed(_)
            )
        {
            self.closing = false;
        }
        // A host or join given up on may still open a session when its call returns; close it then.
        if self.abandoned && !self.hosting_pending() && !self.joining_pending() {
            self.abandoned = false;
            self.give_up();
        }
        failures
    }

    /// Whether a session this launcher asked to close may still report itself open: the network can take
    /// seconds to let go of it.
    pub fn closing_session(&self) -> bool {
        self.closing
    }

    pub fn hosting_pending(&self) -> bool {
        self.host_task.is_some()
    }

    pub fn joining_pending(&self) -> bool {
        self.join_task.is_some()
    }

    pub fn start_host(&mut self, ctx: &Context, now_ms: f64) {
        let started_at = Instant::now();
        let net = Arc::clone(&self.net);
        self.host_result = None;
        self.lobby_failure = None;
        self.ended_lobby = None;
        self.net.set_session_options(self.session_options);
        self.host_task = Some(Task::spawn(move || net.host(), ctx.clone()));
        self.console = Some(ConsoleRun {
            task: ConsoleTask::Hosting,
            clock: ConsoleClock::new(now_ms),
            started_at,
        });
    }

    pub fn offer_join_link(&mut self, link: &JoinLink) {
        self.join_ticket = link.ticket.clone();
        self.join_dialog = Some(JoinDialog {
            from_link: true,
            game_id: link.game_id,
            ..JoinDialog::default()
        });
    }

    pub fn push_session_options(&self) {
        self.net.set_session_options(self.session_options);
    }

    pub fn start_join(&mut self, ctx: &Context, now_ms: f64) {
        let started_at = Instant::now();
        let net = Arc::clone(&self.net);
        let ticket = self.join_ticket.trim().to_owned();
        self.join_result = None;
        self.lobby_failure = None;
        self.ended_lobby = None;
        self.join_dialog = None;
        self.join_task = Some(Task::spawn(move || net.join(&ticket), ctx.clone()));
        self.console = Some(ConsoleRun {
            task: ConsoleTask::Joining,
            clock: ConsoleClock::new(now_ms),
            started_at,
        });
    }

    /// Drops a host or a join still under way, or one that failed, and the console that covered it.
    pub fn abandon(&mut self) {
        self.console = None;
        self.abandoned = self.hosting_pending() || self.joining_pending();
        self.give_up();
    }

    pub fn leave(&mut self) {
        self.net.leave();
        self.closing = true;
        self.host_result = None;
        self.join_result = None;
    }

    fn give_up(&mut self) {
        self.net.give_up();
        self.closing = true;
        self.host_result = None;
        self.join_result = None;
    }
}

fn plain_net_result<T>(
    what: &str,
    result: Result<T, NetError>,
    details: &mut Vec<String>,
) -> Result<T, NetError> {
    match result {
        Err(NetError::Failed(text)) => {
            let plain = PlainError::from_text(what, &text);
            details.push(plain.detail);
            Err(NetError::Failed(plain.player))
        }
        other => other,
    }
}
