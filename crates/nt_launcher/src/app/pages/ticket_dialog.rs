use crate::app::JoinLinksExt;
use eframe::egui::{Align, Key, Layout, Rect, Ui, UiBuilder, pos2};
use nt_launcher_core::{profile_by_id, ticket_check};

use crate::app::pages::dialog_frame::show_dialog;
use crate::app::pages::lobby::session_open;
use crate::app::pages::ticket_field::ticket_field;
use crate::app::palette::{ink, ink_muted, not_ready};
use crate::app::parts::{caps_galley, command_button};
use crate::app::style::small_font;
use crate::app::{JoinOffer, JoinOfferInputs, NetForms, NierLauncher, game_look};
use crate::net::LOBBY_MODE_NEW_GAME;
use kindred_launcher::pages::game_title_job;
use kindred_launcher::theme::theme;

const DIALOG_SIZE_PX: (f32, f32) = (520.0, 248.0);
const DIALOG_PADDING_PX: f32 = 28.0;
const TITLE_GARAMOND_PX: f32 = 30.0;
const TITLE_CAPS_PX: f32 = 22.0;
const TITLE_TO_TICKET_PX: f32 = 26.0;
const TICKET_KEY_WIDTH_PX: f32 = 70.0;
const TICKET_LINE_HEIGHT_PX: f32 = 33.0;
const TICKET_TO_REFUSAL_PX: f32 = 8.0;
const REFUSAL_LINE_HEIGHT_PX: f32 = 18.0;
const COMMAND_SIZE_PX: (f32, f32) = (176.0, 48.0);
const DIALOG_LAYER: &str = "join-dialog";
const TICKET_KEY: &str = "Ticket";
const JOIN_LABEL: &str = "Join";
const LEAVE_LABEL: &str = "Leave";

pub(super) fn draw_ticket_dialog(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
    follow_the_links_game(launcher, forms);
    let close = show_dialog(ui, DIALOG_SIZE_PX, DIALOG_LAYER, |ui, dialog| {
        draw_dialog(ui, dialog, launcher, forms);
    });
    if close {
        forms.join_dialog = None;
    }
}

fn join_offer(launcher: &NierLauncher, forms: &NetForms) -> JoinOffer {
    let game_id = forms
        .join_dialog
        .as_ref()
        .and_then(|dialog| dialog.game_id)
        .unwrap_or(launcher.profile.game_id);
    let found = launcher.cards.iter().any(|card| {
        card.profile.game_id == game_id
            && card
                .install
                .as_ref()
                .is_some_and(|install| install.exe_present())
    });
    JoinOffer::from_inputs(JoinOfferInputs {
        session_open: session_open(forms),
        session_closing: forms.closing_session(),
        game_missing: !found,
        game_running: launcher.session.own_game_running,
    })
}

fn follow_the_links_game(launcher: &mut NierLauncher, forms: &NetForms) {
    let Some(profile) = forms
        .join_dialog
        .as_ref()
        .and_then(|dialog| dialog.game_id)
        .and_then(profile_by_id)
    else {
        return;
    };
    let may_switch = matches!(
        join_offer(launcher, forms),
        JoinOffer::Ready | JoinOffer::GameMissing
    );
    if profile.game_id != launcher.profile.game_id && may_switch {
        launcher.choose_game(profile);
    }
}

fn draw_dialog(ui: &mut Ui, dialog: Rect, launcher: &mut NierLauncher, forms: &mut NetForms) {
    let painter = ui.painter().clone();
    let inner = dialog.shrink(DIALOG_PADDING_PX);
    let title = painter.layout_job(game_title_job(
        launcher.profile.display_name,
        game_look(launcher.profile).title_face,
        TITLE_GARAMOND_PX,
        TITLE_CAPS_PX,
        ink(),
        theme().title_extra_letter_spacing_px,
    ));
    let title_height = title.size().y;
    painter.galley(inner.min, title, ink());
    let line_top = inner.top() + title_height + TITLE_TO_TICKET_PX;
    let key = caps_galley(&painter, TICKET_KEY, ink_muted());
    let key_top = line_top + (TICKET_LINE_HEIGHT_PX - key.size().y) / 2.0;
    painter.galley(pos2(inner.left(), key_top), key, ink_muted());
    let line = Rect::from_min_max(
        pos2(inner.left() + TICKET_KEY_WIDTH_PX, line_top),
        pos2(inner.right(), line_top + TICKET_LINE_HEIGHT_PX),
    );
    let before = forms.join_ticket.clone();
    let field = ticket_field(ui, line, &mut forms.join_ticket);
    let changed = forms.join_ticket != before;
    let from_link = forms
        .join_dialog
        .as_ref()
        .is_some_and(|dialog| dialog.from_link);
    let offer = if from_link {
        join_offer(launcher, forms)
    } else {
        JoinOffer::Ready
    };
    let Some(state) = forms.join_dialog.as_mut() else {
        return;
    };
    if !state.focused_once {
        field.request_focus();
        state.focused_once = true;
    }
    if changed {
        state.refusal = None;
    }
    let note = match (state.refusal, from_link) {
        (Some(refusal), _) => Some((refusal, not_ready())),
        (None, true) if offer == JoinOffer::Ready => Some((offer.note(), ink())),
        (None, true) => Some((offer.note(), not_ready())),
        (None, false) => None,
    };
    if let Some((text, ink)) = note {
        let note_top = line.bottom() + TICKET_TO_REFUSAL_PX;
        let galley = painter.layout_no_wrap(text.to_owned(), small_font(), ink);
        let top = note_top + (REFUSAL_LINE_HEIGHT_PX - galley.size().y) / 2.0;
        painter.galley(pos2(line.left(), top), galley, ink);
    }
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    let has_ticket = !forms.join_ticket.trim().is_empty();
    let can_press = has_ticket && matches!(offer, JoinOffer::Ready | JoinOffer::LeaveFirst);
    let label = if offer == JoinOffer::LeaveFirst {
        LEAVE_LABEL
    } else {
        JOIN_LABEL
    };
    let command_row = Rect::from_min_max(
        pos2(inner.left(), inner.bottom() - COMMAND_SIZE_PX.1),
        inner.right_bottom(),
    );
    let pressed = ui
        .scope_builder(
            UiBuilder::new()
                .max_rect(command_row)
                .layout(Layout::right_to_left(Align::Center)),
            |ui| command_button(ui, label, COMMAND_SIZE_PX, true, can_press).clicked(),
        )
        .inner;
    if !(pressed || entered) || !can_press {
        return;
    }
    if offer == JoinOffer::LeaveFirst {
        launcher.leave_lobby(forms);
        ui.ctx().request_repaint();
        return;
    }
    match ticket_check(&forms.join_ticket) {
        Err(refusal) => {
            if let Some(state) = forms.join_dialog.as_mut() {
                state.refusal = Some(refusal);
            }
            field.request_focus();
        }
        Ok(()) => {
            let now_ms = ui.input(|input| input.time) * 1000.0;
            launcher.session.lobby_mode = LOBBY_MODE_NEW_GAME;
            forms.start_join(ui.ctx(), now_ms);
        }
    }
    ui.ctx().request_repaint();
}
