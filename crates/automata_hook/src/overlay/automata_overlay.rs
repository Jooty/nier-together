use hudhook::RenderContext;
use hudhook::imgui::{Context, Io, Ui};
use kindred_hook::overlay::OverlayGame;
use kindred_ui_style::Theme;
use nt_theme::NIER_THEME;

use crate::game_hooks::set_menu_open;
use crate::hud;
use crate::look_driver::draw_look_panel;
use crate::menu::{AutomataMenu, LOOK_PANEL_ID};
use crate::overlay::downed_prompt::draw_downed_prompt;
use crate::overlay::skip_vote_prompt::draw_skip_vote_prompt;

impl OverlayGame for AutomataMenu {
    fn theme(&self) -> &'static Theme {
        &NIER_THEME
    }

    fn initialize(&mut self, _context: &mut Context, render: &mut dyn RenderContext) {
        hud::load_look(render);
    }

    fn prepare_input(&mut self, _io: &mut Io, menu_visible: bool) -> bool {
        set_menu_open(menu_visible);
        false
    }

    fn observe_window_message(&self, _message: u32, _wparam: usize, _lparam: isize) -> bool {
        false
    }

    fn on_frame(&mut self, _ui: &Ui) {}

    fn on_visible_frame(&mut self, _ui: &Ui) {}

    fn draw_hud(&mut self, ui: &Ui) {
        hud::draw_name_tag(ui);
        hud::draw_pings(ui);
        hud::draw_minimap_dot(ui);
        hud::draw_overlay_log(ui);
        draw_downed_prompt(ui);
        draw_skip_vote_prompt(ui);
    }

    fn draw_settings(&mut self, ui: &Ui) {
        hud::draw_hud_settings(ui);
    }

    fn draw_extra_panel(&mut self, ui: &Ui, panel_id: u32, open: &mut bool) {
        if panel_id == LOOK_PANEL_ID {
            draw_look_panel(ui, open);
        }
    }
}
