use crate::app::{NetForms, NierLauncher, NierLauncherExt, Screen};
use crate::join_link::follow_link_setting;

pub trait JoinLinksExt {
    fn follow_join_link_setting(&mut self);

    fn set_open_join_links(&mut self, on: bool);

    fn leave_lobby(&mut self, forms: &mut NetForms);
}

impl JoinLinksExt for NierLauncher {
    fn follow_join_link_setting(&mut self) {
        let Some(registry) = self.session.link_registry.as_deref() else {
            return;
        };
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if let Some(line) = follow_link_setting(self.config.game.open_join_links, registry, &exe) {
            self.log.push(line);
        }
    }

    fn set_open_join_links(&mut self, on: bool) {
        self.config.game.open_join_links = on;
        self.save_config();
        self.follow_join_link_setting();
    }

    fn leave_lobby(&mut self, forms: &mut NetForms) {
        self.before_leaving(&*forms.net);
        forms.leave();
        self.session.lobby_started = false;
        self.screen = Screen::Home;
    }
}
