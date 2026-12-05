use crate::app::JoinLinksExt;
use crate::app::NierLauncherExt;
use eframe::egui::{
    Align, Align2, Layout, Rect, Response, Ui, UiBuilder, pos2, text::LayoutJob, vec2,
};
use nt_launcher_core::{StartButton, StartInputs, start_allowed, start_button};

use crate::app::palette::{band, ink_muted, not_ready};
use crate::app::parts::{
    LINE_BUTTON_HEIGHT_PX, LineTone, caps_galley, command_button, copy_line, line_button,
    paint_double_rule,
};
use crate::app::style::{body_font, small_font};
use crate::app::{NetForms, NierLauncher};
use crate::join_link::invite_link;
use crate::net::NetState;

const TICKET_LEFT_PX: f32 = 24.0;
const TICKET_TOP_PX: f32 = 24.0;
const TICKET_KEY_WIDTH_PX: f32 = 70.0;
const TICKET_KEY_TO_LINE_PX: f32 = 20.0;
const TICKET_LINE_WIDTH_PX: f32 = 470.0;
const TICKET_LINE_HEIGHT_PX: f32 = 33.0;
const ACTIONS_RIGHT_PX: f32 = 29.0;
const ACTIONS_TOP_PX: f32 = 18.0;
const ACTIONS_HEIGHT_PX: f32 = 52.0;
const ACTIONS_GAP_PX: f32 = 22.0;
const COMMAND_SIZE_PX: (f32, f32) = (196.0, 52.0);
const WAITING_COMMAND_SIZE_PX: (f32, f32) = (268.0, 52.0);
const REASON_GAP_PX: f32 = 24.0;
const REASON_MIN_WIDTH_PX: f32 = 160.0;
const REASON_ABOVE_BAR_PX: f32 = 22.0;
const REASON_MAX_ROWS: usize = 2;
const TICKET_KEY: &str = "Ticket";
const CLOSE_LOBBY_LABEL: &str = "Close lobby";
const LEAVE_LABEL: &str = "Leave";
const HOME_LABEL: &str = "Home";
const TICKET_COPY_SALT: &str = "lobby-ticket";
const INVITE_COPY_SALT: &str = "lobby-invite-link";
const INVITE_LINE_LABEL: &str = "Copy invite link";
const INVITE_LINE_WIDTH_PX: f32 = 200.0;
const INVITE_LINE_MIN_WIDTH_PX: f32 = 150.0;
const TICKET_LINE_SHARED_MIN_WIDTH_PX: f32 = 140.0;
const TICKET_TO_INVITE_PX: f32 = 16.0;

enum TicketShown {
    Copy(String),
    Nothing,
}

pub(super) fn draw_lobby_bar(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
    let bar = ui.max_rect();
    ui.painter().rect_filled(bar, 0.0, band());
    paint_double_rule(ui.painter(), bar.x_range(), bar.top());
    let state = forms.net.status().state;
    let actions_left = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(actions_rect(bar))
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = ACTIONS_GAP_PX;
                draw_actions(ui, launcher, forms, &state)
            },
        )
        .inner;
    let key_left = bar.left() + TICKET_LEFT_PX;
    let shown = ticket_shown(launcher, forms, &state);
    let (line_rect, invite_rect) = if matches!(shown, TicketShown::Copy(_)) {
        copy_line_rects(bar, actions_left)
    } else {
        (ticket_line_rect(bar, actions_left), None)
    };
    let line_width = line_rect.width();
    if !matches!(shown, TicketShown::Nothing) {
        let key = caps_galley(ui.painter(), TICKET_KEY, ink_muted());
        let key_top = line_rect.center().y - key.size().y / 2.0;
        ui.painter()
            .galley(pos2(key_left, key_top), key, ink_muted());
    }
    match shown {
        TicketShown::Copy(ticket) => {
            ui.scope_builder(UiBuilder::new().max_rect(line_rect), |ui| {
                copy_line(
                    ui,
                    TICKET_COPY_SALT,
                    &ticket,
                    &ticket,
                    line_width,
                    body_font(),
                );
            });
            if let Some(invite_rect) = invite_rect {
                ui.scope_builder(UiBuilder::new().max_rect(invite_rect), |ui| {
                    copy_line(
                        ui,
                        INVITE_COPY_SALT,
                        INVITE_LINE_LABEL,
                        &invite_link(launcher.profile.game_id, &ticket),
                        invite_rect.width(),
                        body_font(),
                    );
                });
            }
        }
        TicketShown::Nothing => {}
    }
}

/// The bar of a host's lobby that ended without the host asking: what happened, in warm ink, and the way
/// home.
pub(super) fn draw_ended_lobby_bar(
    ui: &mut Ui,
    launcher: &mut NierLauncher,
    forms: &mut NetForms,
    reason: &str,
) {
    let bar = ui.max_rect();
    ui.painter().rect_filled(bar, 0.0, band());
    paint_double_rule(ui.painter(), bar.x_range(), bar.top());
    let actions_left = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(actions_rect(bar))
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = ACTIONS_GAP_PX;
                let home = plain_button(ui, HOME_LABEL, true);
                if home.clicked() {
                    forms.ended_lobby = None;
                    launcher.go_home();
                }
                home.rect.left()
            },
        )
        .inner;
    paint_reason(ui, reason_slot(bar, actions_left), bar, reason);
}

fn actions_rect(bar: Rect) -> Rect {
    Rect::from_min_max(
        pos2(bar.left(), bar.top() + ACTIONS_TOP_PX),
        pos2(
            bar.right() - ACTIONS_RIGHT_PX,
            bar.top() + ACTIONS_TOP_PX + ACTIONS_HEIGHT_PX,
        ),
    )
}

fn ticket_line_rect(bar: Rect, actions_left: f32) -> Rect {
    let line_left = bar.left() + TICKET_LEFT_PX + TICKET_KEY_WIDTH_PX + TICKET_KEY_TO_LINE_PX;
    let line_width = TICKET_LINE_WIDTH_PX
        .min(actions_left - REASON_GAP_PX - line_left)
        .max(0.0);
    Rect::from_min_size(
        pos2(line_left, bar.top() + TICKET_TOP_PX),
        vec2(line_width, TICKET_LINE_HEIGHT_PX),
    )
}

fn copy_line_rects(bar: Rect, actions_left: f32) -> (Rect, Option<Rect>) {
    let whole = ticket_line_rect(bar, actions_left);
    let room_right = actions_left - REASON_GAP_PX;
    let invite_width = INVITE_LINE_WIDTH_PX
        .min(room_right - whole.left() - TICKET_LINE_SHARED_MIN_WIDTH_PX - TICKET_TO_INVITE_PX);
    if invite_width < INVITE_LINE_MIN_WIDTH_PX {
        return (whole, None);
    }
    let ticket_width =
        (room_right - whole.left() - TICKET_TO_INVITE_PX - invite_width).min(TICKET_LINE_WIDTH_PX);
    let invite_left = whole.left() + ticket_width + TICKET_TO_INVITE_PX;
    (
        Rect::from_min_size(whole.min, vec2(ticket_width, TICKET_LINE_HEIGHT_PX)),
        Some(Rect::from_min_size(
            pos2(invite_left, whole.top()),
            vec2(invite_width, TICKET_LINE_HEIGHT_PX),
        )),
    )
}

fn reason_slot(bar: Rect, actions_left: f32) -> Rect {
    let actions = actions_rect(bar);
    Rect::from_min_max(
        pos2(
            ticket_line_rect(bar, actions_left).right() + REASON_GAP_PX,
            actions.top(),
        ),
        pos2(actions_left - REASON_GAP_PX, actions.bottom()),
    )
}

fn ticket_shown(launcher: &NierLauncher, forms: &NetForms, state: &NetState) -> TicketShown {
    match state {
        NetState::Idle | NetState::Failed(_) => TicketShown::Nothing,
        NetState::Joining => TicketShown::Nothing,
        NetState::Hosting { ticket } => TicketShown::Copy(ticket.clone()),
        NetState::Connected { .. } if launcher.session.link.guest => TicketShown::Nothing,
        NetState::Connected { .. } => match &launcher.session.link.ticket {
            Some(ticket) => TicketShown::Copy(ticket.clone()),
            None if !forms.join_ticket.trim().is_empty() => {
                TicketShown::Copy(forms.join_ticket.trim().to_owned())
            }
            None => TicketShown::Nothing,
        },
    }
}

fn draw_actions(
    ui: &mut Ui,
    launcher: &mut NierLauncher,
    forms: &mut NetForms,
    state: &NetState,
) -> f32 {
    let last = match state {
        NetState::Idle | NetState::Failed(_) => return ui.max_rect().right(),
        NetState::Joining => {
            let start = start_button(true, false);
            command_button(ui, start.label(), command_size(start), true, false);
            let leave = plain_button(ui, LEAVE_LABEL, true);
            if leave.clicked() {
                launcher.leave_lobby(forms);
            }
            leave
        }
        NetState::Hosting { .. } | NetState::Connected { .. } => {
            draw_connected_actions(ui, launcher, forms)
        }
    };
    last.rect.left()
}

fn draw_connected_actions(
    ui: &mut Ui,
    launcher: &mut NierLauncher,
    forms: &mut NetForms,
) -> Response {
    let guest = launcher.session.link.guest;
    let own = launcher.own_lobby_ready();
    let others: Vec<bool> = launcher
        .session
        .link
        .members
        .iter()
        .map(|member| member.lobby.is_some_and(|lobby| lobby.ready))
        .collect();
    let enabled = !launcher.host_start_waiting()
        && start_allowed(StartInputs {
            connected: true,
            viewer_is_guest: guest,
            already_started: launcher.session.lobby_started,
            own_ready: own.ready,
            others_ready: &others,
            rules: launcher.session.link.rules,
        });
    let can_rejoin = launcher.can_relaunch_and_rejoin();
    let start_kind = start_button(guest, can_rejoin);
    let enabled = match start_kind {
        StartButton::Start => enabled,
        StartButton::WaitingForHost => false,
        StartButton::Rejoin => true,
    };
    let start = command_button(
        ui,
        start_kind.label(),
        command_size(start_kind),
        true,
        enabled,
    );
    if start.clicked() {
        match start_kind {
            StartButton::Start => {
                let now = ui.input(|input| input.time);
                launcher.press_start(&*forms.net, own.mode, now);
            }
            StartButton::Rejoin => launcher.relaunch_and_rejoin(),
            StartButton::WaitingForHost => {}
        }
    }
    let label = if guest {
        LEAVE_LABEL
    } else {
        CLOSE_LOBBY_LABEL
    };
    let leave = plain_button(ui, label, true);
    if leave.clicked() {
        launcher.leave_lobby(forms);
    }
    leave
}

fn command_size(kind: StartButton) -> (f32, f32) {
    match kind {
        StartButton::WaitingForHost => WAITING_COMMAND_SIZE_PX,
        StartButton::Start | StartButton::Rejoin => COMMAND_SIZE_PX,
    }
}

fn plain_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    line_button(
        ui,
        label,
        LineTone::Plain,
        LINE_BUTTON_HEIGHT_PX,
        None,
        enabled,
    )
}

fn paint_reason(ui: &Ui, slot: Rect, bar: Rect, reason: &str) {
    if slot.width() >= REASON_MIN_WIDTH_PX {
        let mut job = LayoutJob::simple(reason.to_owned(), small_font(), not_ready(), slot.width());
        job.wrap.max_rows = REASON_MAX_ROWS;
        let galley = ui.painter().layout_job(job);
        let top = slot.center().y - galley.size().y / 2.0;
        ui.painter()
            .galley(pos2(slot.left(), top), galley, not_ready());
        return;
    }
    // No room in the bar: the reason sits just above it, at the right.
    ui.painter().text(
        pos2(
            bar.right() - ACTIONS_RIGHT_PX,
            bar.top() - REASON_ABOVE_BAR_PX,
        ),
        Align2::RIGHT_CENTER,
        reason,
        small_font(),
        not_ready(),
    );
}
