use crate::app::NierLauncherExt;
use crate::app::{JoinLinksExt, KeyboardMouseExt};
use eframe::egui::Ui;

use nt_launcher_core::{
    KEYBOARD_MOUSE_FIXES_HOVER_TEXT, KEYBOARD_MOUSE_FIXES_LABEL, offers_keyboard_mouse_fixes,
};

use crate::app::parts::{ControlLook, OptionNesting, option_line, section_heading};
use crate::app::{NetForms, NierLauncher};

const HEADING_TO_OPTIONS_PX: f32 = 8.0;
const JOIN_LINKS_LABEL: &str = "Open join links with Nier Together";

pub(super) fn draw_in_game_section(ui: &mut Ui, launcher: &mut NierLauncher, forms: &mut NetForms) {
    section_heading(ui, "In game", None);
    ui.add_space(HEADING_TO_OPTIONS_PX);
    let mut changed = option_line(
        ui,
        "Keep running in the background",
        &mut launcher.config.game.keep_running,
        ControlLook::Editable,
        OptionNesting::Top,
    )
    .on_hover_text("The game keeps playing when its window loses focus (always on in dev builds)")
    .changed();
    changed |= option_line(
        ui,
        "Show the event log",
        &mut launcher.config.game.event_log,
        ControlLook::Editable,
        OptionNesting::Top,
    )
    .on_hover_text("The short messages at the bottom left of the game screen")
    .changed();
    if offers_keyboard_mouse_fixes(launcher.profile) {
        let mut on = launcher.config.game.keyboard_mouse.on;
        let line = option_line(
            ui,
            KEYBOARD_MOUSE_FIXES_LABEL,
            &mut on,
            ControlLook::Editable,
            OptionNesting::Top,
        )
        .on_hover_text(KEYBOARD_MOUSE_FIXES_HOVER_TEXT);
        if line.changed() {
            launcher.set_keyboard_mouse_fixes(on);
        }
    }
    let mut open_join_links = launcher.config.game.open_join_links;
    if option_line(
        ui,
        JOIN_LINKS_LABEL,
        &mut open_join_links,
        ControlLook::Editable,
        OptionNesting::Top,
    )
    .changed()
    {
        launcher.set_open_join_links(open_join_links);
    }
    if changed {
        launcher.apply_settings();
        forms.net.set_player_settings(launcher.player_settings());
    }
}
