use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use nt_launcher::app::{JoinOffer, JoinOfferInputs, NetForms};
use nt_launcher::config::{LauncherConfig, NierSettings};
use nt_launcher::join_link::JoinLink;
use nt_launcher::net::{ConnectionReport, LauncherNet, NetError, NetState, NetStatus};

const TICKET: &str = "rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq";

#[derive(Default)]
struct CountingNet {
    joins: AtomicU32,
}

impl LauncherNet for CountingNet {
    fn host(&self) -> Result<String, NetError> {
        Err(NetError::Unavailable)
    }

    fn join(&self, _ticket: &str) -> Result<(), NetError> {
        self.joins.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn test_connection(&self, _ticket: &str, _seconds: u32) -> Result<ConnectionReport, NetError> {
        Err(NetError::Unavailable)
    }

    fn leave(&self) {}

    fn status(&self) -> NetStatus {
        NetStatus {
            state: NetState::Idle,
        }
    }
}

fn plain(ticket: &str) -> JoinLink {
    JoinLink {
        game_id: None,
        ticket: ticket.to_owned(),
    }
}

fn offer(
    session_open: bool,
    session_closing: bool,
    game_missing: bool,
    game_running: bool,
) -> JoinOffer {
    JoinOffer::from_inputs(JoinOfferInputs {
        session_open,
        session_closing,
        game_missing,
        game_running,
    })
}

#[test]
fn a_link_fills_the_ticket_and_opens_the_dialog_without_joining() {
    let net = Arc::new(CountingNet::default());
    let mut forms = NetForms::new(net.clone());
    forms.offer_join_link(&plain(TICKET));
    assert_eq!(forms.join_ticket, TICKET);
    let dialog = forms.join_dialog.as_ref().expect("dialog open");
    assert!(dialog.from_link);
    assert_eq!(dialog.refusal, None);
    assert!(!forms.joining_pending());
    assert_eq!(net.joins.load(Ordering::Relaxed), 0);
}

#[test]
fn a_link_with_a_game_keeps_it_in_the_dialog_and_the_old_form_keeps_none() {
    let mut forms = NetForms::new(Arc::new(CountingNet::default()));
    forms.offer_join_link(&JoinLink {
        game_id: Some("automata"),
        ticket: TICKET.to_owned(),
    });
    assert_eq!(
        forms.join_dialog.as_ref().and_then(|dialog| dialog.game_id),
        Some("automata")
    );
    forms.offer_join_link(&plain(TICKET));
    assert_eq!(
        forms.join_dialog.as_ref().and_then(|dialog| dialog.game_id),
        None
    );
}

#[test]
fn a_second_link_replaces_the_ticket_in_the_open_dialog() {
    let mut forms = NetForms::new(Arc::new(CountingNet::default()));
    forms.offer_join_link(&plain(
        "rcn2fxyecjpqafnpwr6oqu5o7b3sbfh7ssmmctfrxhqss46csj62b6ta",
    ));
    forms.offer_join_link(&plain(TICKET));
    assert_eq!(forms.join_ticket, TICKET);
}

#[test]
fn the_offer_is_ready_only_with_no_lobby_and_no_game() {
    assert_eq!(offer(false, false, false, false), JoinOffer::Ready);
    assert_eq!(offer(true, false, false, false), JoinOffer::LeaveFirst);
    assert_eq!(offer(true, false, false, true), JoinOffer::LeaveFirst);
    assert_eq!(offer(false, true, false, false), JoinOffer::StillClosing);
    assert_eq!(offer(false, false, false, true), JoinOffer::GameRunning);
    assert_eq!(offer(false, false, true, false), JoinOffer::GameMissing);
    assert_eq!(offer(false, false, true, true), JoinOffer::GameMissing);
}

#[test]
fn the_dialog_says_what_stands_in_the_way() {
    assert_eq!(JoinOffer::Ready.note(), "Join this lobby?");
    for kind in [
        JoinOffer::LeaveFirst,
        JoinOffer::StillClosing,
        JoinOffer::GameMissing,
        JoinOffer::GameRunning,
    ] {
        assert_ne!(kind.note(), JoinOffer::Ready.note());
    }
}

#[test]
fn joining_links_are_on_by_default_and_the_setting_survives_a_save() {
    assert!(
        LauncherConfig::<NierSettings>::default()
            .game
            .open_join_links
    );
    assert!(
        LauncherConfig::<NierSettings>::parse("")
            .game
            .open_join_links
    );
    let off = LauncherConfig::<NierSettings>::parse("open_join_links = false\n");
    assert!(!off.game.open_join_links);
    assert!(
        !LauncherConfig::<NierSettings>::parse(&off.render())
            .game
            .open_join_links
    );
    assert!(
        !LauncherConfig::<NierSettings>::default()
            .render()
            .contains("open_join_links")
    );
}
