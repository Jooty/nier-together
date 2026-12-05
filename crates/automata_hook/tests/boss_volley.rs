use std::thread;
use std::time::{Duration, Instant};

use automata_game::boss_volley::{
    VolleyLead, VolleyLog, VolleyStep, told_volleys, volley_fired, volley_step, volleys_to_replay,
};
use automata_game::character::Character;
use automata_game::enemies::EnemyId;
use automata_game::exe::ExeVariant;
use automata_hook::net::AutomataNet;
use automata_proto::{Member, Message, PROTOCOL_VERSION, Welcome};
use kindred_hook::net::{LinkPeer, NetState, NetThread};
use kindred_net::{LoopbackNetwork, Transport};

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const MIRA_SLOT: u8 = 0;
const ODO_SLOT: u8 = 1;
const HOST_VOLLEY_TO_GUEST_REPLAY_LIMIT: Duration = Duration::from_millis(100);
const VOLLEYS_IN_A_BURST: u32 = 7;
const VOLLEY_GAP_FRAMES: f32 = 15.0;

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

fn first_boss() -> EnemyId {
    EnemyId::Placed {
        layout: 0x0F5D_BB7A,
        entry: 0x0999_05DE,
    }
}

fn heard(guest: &NetThread<AutomataNet>) -> Vec<EnemyId> {
    guest
        .take_relayed_from(|message| matches!(message, Message::BossVolley { .. }))
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::BossVolley { id } => Some(id),
            _ => None,
        })
        .collect()
}

const HOST_BOSS_BODY: usize = 0x1000;
const GUEST_BOSS_BODY: usize = 0x2000;

fn second_boss() -> EnemyId {
    EnemyId::Placed {
        layout: 0x0F5D_BB7A,
        entry: 0x0999_05DF,
    }
}

fn host_bosses() -> Vec<(usize, EnemyId)> {
    vec![(HOST_BOSS_BODY, first_boss())]
}

fn guest_led() -> Vec<(EnemyId, usize)> {
    vec![(first_boss(), GUEST_BOSS_BODY)]
}

#[test]
fn a_volley_the_host_fires_reaches_the_guests_replay_within_a_hundred_milliseconds() {
    let (host_net, guest_net) = connected_pair();
    assert_eq!(
        volley_step(VolleyLead::LedByThisCopy, false),
        VolleyStep::FireOwnAndTell
    );
    assert!(volley_fired(-1.0, VOLLEY_GAP_FRAMES));
    let fired_at = Instant::now();
    for id in told_volleys(&[HOST_BOSS_BODY], &host_bosses()) {
        host_net.send_relayed(Message::BossVolley { id });
    }
    let mut heard_ids = Vec::new();
    assert!(wait_until(|| {
        heard_ids.extend(heard(&guest_net));
        !heard_ids.is_empty()
    }));
    let replays = volleys_to_replay(&heard_ids, &guest_led(), |_| true);
    assert!(fired_at.elapsed() < HOST_VOLLEY_TO_GUEST_REPLAY_LIMIT);
    assert_eq!(replays, vec![(first_boss(), GUEST_BOSS_BODY)]);
    assert_eq!(
        volley_step(VolleyLead::FollowedFromTheHost, true),
        VolleyStep::FireOwn
    );
}

#[test]
fn a_burst_of_host_volleys_is_replayed_once_each_and_never_heard_again() {
    let (host_net, guest_net) = connected_pair();
    let mut host_log = VolleyLog::default();
    let fired = [HOST_BOSS_BODY; VOLLEYS_IN_A_BURST as usize];
    for id in told_volleys(&fired, &host_bosses()) {
        host_log.note(id);
        host_net.send_relayed(Message::BossVolley { id });
    }
    let mut heard_ids = Vec::new();
    assert!(wait_until(|| {
        heard_ids.extend(heard(&guest_net));
        heard_ids.len() == VOLLEYS_IN_A_BURST as usize
    }));
    assert!(heard(&guest_net).is_empty());
    let replays = volleys_to_replay(&heard_ids, &guest_led(), |_| true);
    assert_eq!(replays.len(), VOLLEYS_IN_A_BURST as usize);
}

#[test]
fn a_volley_of_a_boss_the_guest_cannot_fire_on_is_dropped_not_replayed_elsewhere() {
    let heard_ids = [second_boss(), first_boss(), first_boss()];
    let mut ready_checks = 0;
    let replays = volleys_to_replay(&heard_ids, &guest_led(), |_| {
        ready_checks += 1;
        ready_checks == 1
    });
    assert_eq!(replays, vec![(first_boss(), GUEST_BOSS_BODY)]);
    assert_eq!(ready_checks, 2, "the unknown boss is never asked about");
}

#[test]
fn the_guests_own_volleys_are_skipped_between_the_hosts_while_it_follows() {
    assert_eq!(
        volley_step(VolleyLead::FollowedFromTheHost, false),
        VolleyStep::Skip
    );
    assert_eq!(
        volley_step(VolleyLead::FollowedFromTheHost, true),
        VolleyStep::FireOwn
    );
}
