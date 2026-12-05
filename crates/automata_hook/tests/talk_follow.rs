use std::thread;
use std::time::{Duration, Instant};

use automata_game::character::Character;
use automata_game::exe::ExeVariant;
use automata_game::talk_follow::{TalkFrame, TalkRole, TalkState};
use automata_hook::net::AutomataNet;
use automata_proto::{Member, Message, PROTOCOL_VERSION, Welcome};
use kindred_hook::net::{LinkPeer, NetState, NetThread};
use kindred_net::{LoopbackNetwork, Transport};

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const MIRA_SLOT: u8 = 0;
const ODO_SLOT: u8 = 1;
const FRAME_MS: u64 = 16;

fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + WAIT_LIMIT;
    while Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(2));
    }
    false
}

fn welcome(slot: u8, host_name: &str) -> Message {
    Message::Welcome(Welcome {
        version: PROTOCOL_VERSION,
        slot,
        host_name: host_name.to_owned(),
        rules: kindred_wire::SessionRules {
            mode: automata_game::mode::STORY_MODE,
            max_players: 2,
            map: 0,
        },
    })
}

fn member(slot: u8, name: &str) -> Message {
    Message::Member(Member {
        slot,
        name: name.to_owned(),
    })
}

fn connected_pair() -> (NetThread<AutomataNet>, NetThread<AutomataNet>) {
    let network = LoopbackNetwork::new();
    let a_transport = network.endpoint();
    let mut b_transport = network.endpoint();
    let a_peer = a_transport.local_peer();
    let b_peer = b_transport.local_peer();
    let b_invite = b_transport.host().expect("b hosts");
    let a = NetThread::spawn(
        AutomataNet::new(Character::NineS, ExeVariant::Main),
        a_transport,
        LinkPeer {
            invite: Some(b_invite),
            peer: b_peer,
            port: 1,
        },
    )
    .expect("a starts");
    let b = NetThread::spawn(
        AutomataNet::new(Character::TwoB, ExeVariant::Compat),
        b_transport,
        LinkPeer {
            invite: None,
            peer: a_peer,
            port: 2,
        },
    )
    .expect("b starts");
    assert!(wait_until(|| {
        a.view().state == NetState::LauncherLinked && b.view().state == NetState::LauncherLinked
    }));
    a.send_to_launcher(welcome(ODO_SLOT, "Mira"));
    a.send_to_launcher(member(MIRA_SLOT, "Mira"));
    b.send_to_launcher(welcome(MIRA_SLOT, "Odo"));
    b.send_to_launcher(member(ODO_SLOT, "Odo"));
    assert!(wait_until(|| {
        a.view().state == NetState::Connected
            && b.view().state == NetState::Connected
            && a.view().partner().is_some()
            && b.view().partner().is_some()
    }));
    (a, b)
}

fn heard(guest: &NetThread<AutomataNet>) -> Vec<u32> {
    guest
        .take_relayed_from(|message| matches!(message, Message::TalkAdvance { .. }))
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::TalkAdvance { count } => Some(count),
            _ => None,
        })
        .collect()
}

fn guest_frame<'a>(
    now_ms: u64,
    advance_seen: bool,
    told: &'a [u32],
    mode_word: i32,
) -> TalkFrame<'a> {
    TalkFrame {
        role: TalkRole::Guest,
        now_ms,
        advance_seen,
        told,
        watching: true,
        mode_word,
    }
}

#[test]
fn three_host_advances_over_the_link_make_three_one_frame_presses_on_the_guest() {
    let (host_net, guest_net) = connected_pair();
    let mut host = TalkState::default();
    let mut guest = TalkState::default();
    for frame in 0..3 {
        let sent = host.frame(TalkFrame {
            role: TalkRole::HostWithPartner,
            now_ms: frame * FRAME_MS,
            advance_seen: true,
            told: &[],
            watching: false,
            mode_word: 4,
        });
        let count = sent.tell_advance.expect("an advance is counted");
        host_net.send_relayed(Message::TalkAdvance { count });
    }
    let mut counts = Vec::new();
    assert!(wait_until(|| {
        counts.extend(heard(&guest_net));
        counts.len() == 3
    }));
    assert_eq!(counts, vec![1, 2, 3]);
    let mut presses = 0;
    let mut press_in_flight = false;
    for frame in 0..10 {
        let told: &[u32] = if frame == 0 { &counts } else { &[] };
        let step = guest.frame(guest_frame(frame * FRAME_MS, press_in_flight, told, 4));
        press_in_flight = step.press_next_frame;
        presses += u32::from(step.press_next_frame);
    }
    assert_eq!(presses, 3);
}

#[test]
fn the_guest_presses_nothing_for_advances_while_no_talk_is_open_on_its_copy() {
    let (host_net, guest_net) = connected_pair();
    let mut guest = TalkState::default();
    host_net.send_relayed(Message::TalkAdvance { count: 1 });
    let mut counts = Vec::new();
    assert!(wait_until(|| {
        counts.extend(heard(&guest_net));
        !counts.is_empty()
    }));
    let pressed = (0..10).any(|frame| {
        let told: &[u32] = if frame == 0 { &counts } else { &[] };
        guest
            .frame(guest_frame(frame * FRAME_MS, false, told, 0))
            .press_next_frame
    });
    assert!(!pressed);
}
