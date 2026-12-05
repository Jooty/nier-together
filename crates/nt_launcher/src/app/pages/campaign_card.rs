use crate::app::LateSeatExt;
use crate::app::NierLauncherExt;
use eframe::egui::{Label, RichText, Ui};
use replicant_proto::{GUEST_BODY, SaveSummary};

use crate::app::NierLauncher;
use crate::app::palette::{ink, ink_muted};
use crate::app::parts::{ValueLettering, section_heading, value_line};
use crate::app::style::small_font;
use crate::lobby::body_label;
use crate::saves::play_time_short;

const CAMPAIGN_HEADING: &str = "Campaign";
const HEADING_TO_LINES_GAP_PX: f32 = 10.0;
const LINES_TO_NOTE_GAP_PX: f32 = 8.0;
const WAITING_FOR_CARD: &str = "Waiting for the host to pick a save";
const HOST_SAVE_LABEL: &str = "Host's save";
const OWN_SAVE_LABEL: &str = "Your save";
const OWN_BODY_LABEL: &str = "Your character";
const NO_SEAT_YET: &str = "None yet";
const WAITING_FOR_HOST_DECISION: &str = "Waiting for the host to decide";
const SEAT_KEPT_NOTE: &str =
    "The host keeps this save. It is sent to you at the start and back after every save.";

pub(super) fn draw_campaign_card(ui: &mut Ui, launcher: &NierLauncher) {
    section_heading(ui, CAMPAIGN_HEADING, None);
    ui.add_space(HEADING_TO_LINES_GAP_PX);
    let line_inks = (ink(), ink());
    let Some(card) = launcher.campaign_card() else {
        value_line(
            ui,
            WAITING_FOR_CARD,
            "",
            ValueLettering::Body,
            (ink_muted(), ink()),
        );
        return;
    };
    value_line(
        ui,
        HOST_SAVE_LABEL,
        &save_text(&card.host),
        ValueLettering::Body,
        line_inks,
    );
    match &card.second_seat {
        Some(seat) => {
            value_line(
                ui,
                OWN_SAVE_LABEL,
                &save_text(&seat.summary),
                ValueLettering::Body,
                line_inks,
            );
            value_line(
                ui,
                OWN_BODY_LABEL,
                body_label(GUEST_BODY),
                ValueLettering::Body,
                line_inks,
            );
            ui.add_space(LINES_TO_NOTE_GAP_PX);
            ui.add(
                Label::new(
                    RichText::new(SEAT_KEPT_NOTE)
                        .font(small_font())
                        .color(ink_muted()),
                )
                .wrap(),
            );
        }
        None => {
            let shown = if launcher.guest_waits_for_the_hosts_decision() {
                WAITING_FOR_HOST_DECISION
            } else {
                NO_SEAT_YET
            };
            value_line(
                ui,
                OWN_SAVE_LABEL,
                shown,
                ValueLettering::Body,
                (ink(), ink_muted()),
            );
        }
    }
}

fn save_text(summary: &SaveSummary) -> String {
    format!(
        "{}  Lv {}  {}",
        summary.name.trim(),
        summary.level,
        play_time_short(summary.play_seconds)
    )
}
