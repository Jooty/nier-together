use nt_launcher_core::{ControllerCheck, offers_keyboard_mouse_fixes};

use crate::app::{NierLauncher, NierLauncherExt};
use crate::config::LauncherConfig;
use crate::nier_app::nier_config;

struct KnownControllers(bool);

impl ControllerCheck for KnownControllers {
    fn controller_connected(&self) -> bool {
        self.0
    }
}

pub trait KeyboardMouseExt {
    fn with_config(config: LauncherConfig) -> Self;

    fn keyboard_mouse_offer_due(&mut self) -> bool;

    fn forget_controller_check(&mut self);

    fn answer_keyboard_mouse_offer(&mut self, turn_on: bool);

    fn set_keyboard_mouse_fixes(&mut self, on: bool);
}

impl KeyboardMouseExt for NierLauncher {
    fn with_config(config: LauncherConfig) -> Self {
        Self::from_parts(&nier_config(), config, None)
    }

    fn keyboard_mouse_offer_due(&mut self) -> bool {
        if !offers_keyboard_mouse_fixes(self.profile) || self.config.game.keyboard_mouse.asked {
            return false;
        }
        let connected = match self.session.controller_seen {
            Some(connected) => connected,
            None => {
                let connected = self.session.controller_check.controller_connected();
                self.session.controller_seen = Some(connected);
                connected
            }
        };
        self.config
            .game
            .keyboard_mouse
            .offer_due(&KnownControllers(connected))
    }

    fn forget_controller_check(&mut self) {
        self.session.controller_seen = None;
    }

    fn answer_keyboard_mouse_offer(&mut self, turn_on: bool) {
        self.config.game.keyboard_mouse.answer_offer(turn_on);
        self.apply_settings();
    }

    fn set_keyboard_mouse_fixes(&mut self, on: bool) {
        if self.config.game.keyboard_mouse.on == on && self.config.game.keyboard_mouse.asked {
            return;
        }
        self.config.game.keyboard_mouse.set_in_settings(on);
        self.apply_settings();
    }
}
