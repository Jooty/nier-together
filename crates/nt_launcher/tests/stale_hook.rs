use std::sync::Mutex;

use kindred_launcher_core::install::ModStatus;
use nt_launcher::app::{KeyboardMouseExt, NierLauncher, NierLauncherExt};
use nt_launcher::config::LauncherConfig as SavedConfig;
use nt_launcher::net::{
    ConnectionReport, LauncherEvent, LauncherNet, NetError, NetState, NetStatus,
};

struct IdleNet {
    state: Mutex<NetState>,
}

impl LauncherNet for IdleNet {
    fn host(&self) -> Result<String, NetError> {
        Err(NetError::Unavailable)
    }

    fn join(&self, _ticket: &str) -> Result<(), NetError> {
        Err(NetError::Unavailable)
    }

    fn test_connection(&self, _ticket: &str, _seconds: u32) -> Result<ConnectionReport, NetError> {
        Err(NetError::Unavailable)
    }

    fn leave(&self) {}

    fn status(&self) -> NetStatus {
        NetStatus {
            state: self.state.lock().expect("state").clone(),
        }
    }
}

fn idle_net() -> IdleNet {
    IdleNet {
        state: Mutex::new(NetState::Idle),
    }
}

#[test]
fn a_game_on_another_protocol_than_the_launcher_marks_the_mod_outdated() {
    let mut launcher = NierLauncher::with_config(SavedConfig::default());
    launcher.mod_status = ModStatus::Current;
    let differ = LauncherEvent::BuildsDiffer {
        text: "the game speaks protocol 1042, this launcher 1043".to_owned(),
    };
    launcher.note_events(&[differ], &idle_net());
    assert_eq!(launcher.mod_status, ModStatus::Outdated);
    assert!(
        launcher
            .log
            .iter()
            .any(|line| line.contains("from another build than this launcher"))
    );
}
