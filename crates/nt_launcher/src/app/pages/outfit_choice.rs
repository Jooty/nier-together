use crate::app::OutfitMemoryExt;
use eframe::egui::{Label, RichText, Ui};

use crate::app::NierLauncher;
use crate::app::pages::seat_ledger::look_key;
use crate::app::palette::ink_muted;
use crate::app::parts::{StepDirection, section_heading, stepper_line};
use crate::app::style::small_font;
use crate::outfits::OutfitChoice;

const LOOK_HEADING: &str = "Your look";
const HEADING_TO_LOOKS_GAP_PX: f32 = 0.0;
const LOOK_ROW_OVERLAP_PX: f32 = 8.0;
const NOTE_TOP_GAP_PX: f32 = 0.0;

pub(super) fn draw_look_choices(ui: &mut Ui, launcher: &mut NierLauncher, viewer_is_guest: bool) {
    let choices = launcher.look_choices(viewer_is_guest);
    if choices.is_empty() {
        return;
    }
    section_heading(ui, LOOK_HEADING, None);
    ui.add_space(HEADING_TO_LOOKS_GAP_PX);
    let mut stepped: Option<(&OutfitChoice, StepDirection)> = None;
    ui.spacing_mut().item_spacing.y = -LOOK_ROW_OVERLAP_PX;
    for choice in &choices {
        let label = look_key(choice.kind);
        if let Some(direction) = stepper_line(ui, label, choice.selected_label(), choice.usable()) {
            stepped = Some((choice, direction));
        }
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(LOOK_ROW_OVERLAP_PX);
    for note in launcher.look_notes(&choices, viewer_is_guest) {
        ui.add_space(NOTE_TOP_GAP_PX);
        ui.add(Label::new(RichText::new(note).font(small_font()).color(ink_muted())).wrap());
    }
    if let Some((choice, direction)) = stepped {
        let wanted = choice.neighbour(direction == StepDirection::Forward).value;
        launcher.choose_look(choice.slot, choice.kind, wanted);
    }
}
