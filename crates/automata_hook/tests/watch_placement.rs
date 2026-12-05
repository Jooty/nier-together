use std::thread;
use std::time::{Duration, Instant};

use automata_game::character::Character;
use automata_game::exe::ExeVariant;
use automata_game::partner::{BodySnapshot, PositionCorrection, PositionSample, SampleCorrector};
use automata_hook::net::AutomataNet;
use automata_proto::{Member, Message, PROTOCOL_VERSION, Welcome};
use kindred_hook::net::{LinkPeer, NetState, NetThread};
use kindred_net::{LoopbackNetwork, Transport};

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const MIRA_SLOT: u8 = 0;
const ODO_SLOT: u8 = 1;
const SAMPLE_INTERVAL_MS: u64 = 33;
const FIRST_SECONDS_MS: u64 = 2_000;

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

fn snapshot() -> BodySnapshot {
    BodySnapshot {
        held: 0b100,
        pressed: 0b001,
        speed: 1.0,
        world_facing: 1.5,
        position: [10.0, 2.0, -30.0],
        body_facing: 0.5,
        state: 0x44,
        last_start: None,
        health: 4200,
        max_health: 5000,
        free: true,
        phase_id: 0x100,
        paused: false,
        jump_pending: false,
        pod_aim: None,
        downed: Default::default(),
    }
}

#[test]
fn when_watching_ends_the_partner_body_is_placed_once_in_the_first_two_seconds() {
    let (host, guest) = connected_pair();
    let mut corrector = SampleCorrector::default();
    let mut body_position = [-89.0, 142.0, 4.0];
    let mut teleports = 0;
    let mut last_sequence = None;
    let mut now_ms = 1_000;
    while now_ms < 1_000 + FIRST_SECONDS_MS {
        let mut published = snapshot();
        published.position = [-89.0, -117.0, 4.0];
        host.publish(published);
        assert!(wait_until(|| {
            guest
                .view()
                .partner_state()
                .is_some_and(|remote| Some(remote.state.sequence) != last_sequence)
        }));
        let remote = guest.view().partner_state().cloned().expect("a state");
        last_sequence = Some(remote.state.sequence);
        let correction = corrector.correct(
            now_ms,
            body_position,
            PositionSample {
                sequence: remote.state.sequence,
                position: remote.state.position,
                input_speed: remote.state.speed,
            },
        );
        match correction {
            PositionCorrection::Leave => {}
            PositionCorrection::Nudge(position) => body_position = position,
            PositionCorrection::Teleport => {
                teleports += 1;
                body_position = corrector.target().expect("a target");
            }
        }
        now_ms += SAMPLE_INTERVAL_MS;
    }
    assert!(
        teleports <= 1,
        "{teleports} teleports in the first two seconds"
    );
}
