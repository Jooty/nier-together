use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use automata_game::character::Character;
use automata_game::enemies::EnemyId;
use automata_game::enemy_lead::{
    BOSS_PLACE_RULE, EnemyPose, LeadFollower, LeadTarget, PlaceStep, boss_poses_are_due,
    lead_parts, place_step_by,
};
use automata_game::event_follow::{EventClockNote, EventId};
use automata_game::exe::ExeVariant;
use automata_game::load_gate::{
    LocalLoadSignal, PARTNER_LOAD_SIGNAL_STALE_MS, PartnerLoad, PlaceRelation, StoryPlace,
};
use automata_game::outfit_look::PlayerLook;
use automata_game::partner::BodySnapshot;
use automata_game::pings::PingNote;
use automata_game::travel::JumpRole;
use automata_game::watch_pause::{
    HostStopHeard, HostWorldStop, PAUSE_STATE_IDLE, PAUSE_STATE_SYSTEM_MENU, RequestGlance,
    WORLD_STOP_BIT, WatchFreeze, WatchFreezeReadings, WorldStopTold, host_world_is_stopped,
    world_stop_goes_to_the_partner, world_stop_is_told,
};
use automata_hook::net::{
    AutomataNet, HeardLoadSignal, MessageRoute, NetShared, NetSharedExt, PartnerWatch,
    ReadinessPacer, SessionModeExt, co_op_status_of, is_snapshot_without_body,
    link_not_started_status, load_role_of, local_load_signal, partner_load_of, partner_place_of,
    player_load_of, readiness_of, route_of, set_local_load_signal, set_local_story_place,
    snapshot_without_body,
};
use automata_proto::{
    CharacterHello, GameReadiness, LoadSignal, Member, Message, PROTOCOL_VERSION, PathInfo,
    PlayerState, SessionJumpOrder, TeleportRequest, Welcome,
};
use kindred_hook::net::{LinkPeer, NetState, NetThread, Player, RemotePlayer, net_clock_ms};
use kindred_net::{LoopbackNetwork, Transport};

const WAIT_LIMIT: Duration = Duration::from_secs(20);
const MIRA_SLOT: u8 = 0;
const ODO_SLOT: u8 = 1;
const BOSS_SPEED_UNITS_PER_SECOND: f32 = 10.0;
const GUEST_FRAME_MS: u64 = 16;
const PARTNER_CLOSE_RELEASES_WITHIN: Duration = Duration::from_millis(1_200);
static TESTS_THAT_SET_THE_LOCAL_STORY_PLACE: Mutex<()> = Mutex::new(());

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
fn a_published_snapshot_arrives_as_the_partners_state_and_input() {
    let (a, b) = connected_pair();
    assert!(a.wants_snapshots());
    a.publish(snapshot());
    assert!(wait_until(|| b.view().partner_state().is_some()));
    let remote = b
        .view()
        .partner_state()
        .cloned()
        .expect("the state arrived");
    assert_eq!(remote.state.to_snapshot(), snapshot());
    assert_eq!(remote.name, "Mira");
    let feed = b.update(|shared| shared.extras.remote_inputs.take_feed(MIRA_SLOT));
    assert_eq!(feed.held, 0b100);
    assert_eq!(feed.pressed, 0b101);
    assert_eq!(
        b.update(|shared| shared.extras.remote_inputs.take_feed(MIRA_SLOT).pressed),
        0
    );
}

#[test]
fn the_character_message_reaches_the_other_side_reliably() {
    let (a, b) = connected_pair();
    a.send_relayed(Message::Character(CharacterHello {
        character: Character::A2,
        exe: ExeVariant::Main,
    }));
    assert!(wait_until(|| {
        b.view().partner_watch().character == Some(Character::A2)
    }));
    assert_eq!(a.view().partner_watch().character, None);
}

#[test]
fn the_other_game_counts_as_heard_after_its_hello_or_its_first_state() {
    let (a, b) = connected_pair();
    assert!(!a.view().partner_watch().heard);
    assert!(!b.view().partner_watch().heard);
    a.send_relayed(Message::Character(CharacterHello {
        character: Character::A2,
        exe: ExeVariant::Main,
    }));
    assert!(wait_until(|| b.view().partner_watch().heard));
    b.publish(snapshot());
    assert!(wait_until(|| a.view().partner_watch().heard));
}

#[test]
fn a_teleport_request_waits_in_the_inbox_for_the_game_thread() {
    let (a, b) = connected_pair();
    let request = Message::Teleport(TeleportRequest::FollowJump { point: 8 });
    a.send_relayed(request.clone());
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken = b.take_relayed(|message| matches!(message, Message::Teleport(_)));
        !taken.is_empty()
    }));
    assert_eq!(taken, vec![request]);
    assert!(
        a.take_relayed(|message| matches!(message, Message::Teleport(_)))
            .is_empty()
    );
}

#[test]
fn a_session_jump_order_waits_in_the_guests_inbox_for_the_game_thread() {
    let (a, b) = connected_pair();
    let order = Message::SessionJump(SessionJumpOrder { start_index: 3 });
    a.send_relayed(order.clone());
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken = b.take_relayed(|message| matches!(message, Message::SessionJump(_)));
        !taken.is_empty()
    }));
    assert_eq!(taken, vec![order]);
}

#[test]
fn the_path_report_sets_the_ping() {
    let (a, b) = connected_pair();
    a.send_to_launcher(Message::PathInfo(PathInfo {
        rtt_micros: 42_000,
        direct: true,
    }));
    assert!(wait_until(|| b.view().rtt.is_some()));
    let status = co_op_status_of(&b.view(), Character::TwoB);
    assert_eq!(status.ping_ms, Some(42));
    assert_eq!(status.link, "connected");
}

fn shared(state: NetState) -> NetShared {
    let mut shared = NetShared {
        state,
        ..NetShared::default()
    };
    shared
        .players
        .insert(ODO_SLOT, Player::joined(ODO_SLOT, "Mira".to_owned()));
    shared
}

fn partner_of(
    shared: &mut NetShared,
) -> &mut Player<PlayerState, automata_hook::net::PartnerWatch> {
    shared
        .players
        .get_mut(&ODO_SLOT)
        .expect("the partner is in the session")
}

#[test]
fn the_co_op_section_is_empty_until_a_partner_is_connected() {
    let status = co_op_status_of(&shared(NetState::LauncherLinked), Character::NineS);
    assert_eq!(status.link, "launcher linked, no other player");
    assert!(status.players.is_empty());
    assert_eq!(status.ping_ms, None);
    let off = link_not_started_status();
    assert!(off.link.starts_with("not started"));
    assert!(off.players.is_empty());
}

#[test]
fn a_connected_partner_shows_the_link_setting_until_it_names_its_character() {
    let mut connected = shared(NetState::Connected);
    let status = co_op_status_of(&connected, Character::NineS);
    assert_eq!(status.players.len(), 1);
    assert_eq!(status.players[0].name, "Mira");
    assert!(status.players[0].detail.starts_with("9S (the link setting"));
    partner_of(&mut connected).watch.character = Some(Character::A2);
    partner_of(&mut connected).latest = Some(RemotePlayer {
        name: "Mira".to_owned(),
        slot: 1,
        state: PlayerState::from_snapshot(&snapshot(), 1),
        received_at: Instant::now(),
    });
    let status = co_op_status_of(&connected, Character::NineS);
    assert_eq!(status.players[0].detail, "A2, health 4200 of 5000");
    if let Some(remote) = partner_of(&mut connected).latest.as_mut() {
        remote.state.load.without_body = true;
    }
    let status = co_op_status_of(&connected, Character::NineS);
    assert_eq!(status.players[0].detail, "A2");
}

#[test]
fn the_launcher_hears_in_play_only_once_the_start_reached_the_world() {
    assert_eq!(readiness_of(false), GameReadiness::Loading);
    assert_eq!(readiness_of(true), GameReadiness::InPlay);
}

#[test]
fn readiness_is_told_at_once_on_a_change_and_again_every_second() {
    let mut pacer = ReadinessPacer::default();
    assert!(pacer.is_due(0, GameReadiness::Loading));
    assert!(pacer.is_new(GameReadiness::Loading));
    pacer.mark_sent(0, GameReadiness::Loading);
    assert!(!pacer.is_due(500, GameReadiness::Loading));
    assert!(pacer.is_due(1_000, GameReadiness::Loading));
    assert!(!pacer.is_new(GameReadiness::Loading));
    assert!(pacer.is_due(10, GameReadiness::InPlay));
    assert!(pacer.is_new(GameReadiness::InPlay));
    pacer.mark_sent(10, GameReadiness::InPlay);
    assert!(pacer.is_due(20, GameReadiness::Loading));
    pacer.forget();
    assert!(pacer.is_due(30, GameReadiness::InPlay));
    assert!(pacer.is_new(GameReadiness::InPlay));
}

#[test]
fn a_state_without_a_body_tells_of_the_loading_screen_and_moves_no_partner() {
    let (a, b) = connected_pair();
    set_local_load_signal(LocalLoadSignal {
        without_body: false,
        waiting: true,
        release_at_ms: Some(net_clock_ms() + 500),
    });
    a.publish(snapshot_without_body());
    assert!(wait_until(|| b.view().partner_watch().load.is_some()));
    set_local_load_signal(LocalLoadSignal::default());
    let view = b.view();
    let heard = view.partner_watch().load.expect("the word arrived");
    assert!(heard.signal.without_body);
    assert!(heard.signal.waiting);
    let release_in_ms = heard
        .signal
        .release_in_ms
        .expect("a release moment was named");
    assert!((0..=500).contains(&release_in_ms));
    assert!(view.partner_watch().heard);
    assert!(view.partner_state().is_none());
    assert_eq!(
        b.update(|shared| shared.extras.remote_inputs.take_feed(MIRA_SLOT).held),
        0
    );
    assert_eq!(local_load_signal(), LoadSignal::default());
}

#[test]
fn a_state_with_a_body_says_the_partner_is_past_its_loading_screen() {
    let (a, b) = connected_pair();
    a.publish(snapshot());
    assert!(wait_until(|| b.view().partner_state().is_some()));
    let heard = b.view().partner_watch().load.expect("the word arrived");
    assert!(!heard.signal.without_body);
    assert!(!is_snapshot_without_body(&snapshot()));
    assert!(is_snapshot_without_body(&snapshot_without_body()));
}

#[test]
fn the_partners_word_counts_as_waiting_or_in_play_only_while_it_is_fresh() {
    let mut linked = shared(NetState::Connected);
    assert_eq!(
        partner_load_of(&linked, 5_000),
        PartnerLoad {
            never_heard: true,
            ..PartnerLoad::default()
        }
    );
    linked.rtt = Some(Duration::from_millis(80));
    partner_of(&mut linked).watch.load = Some(HeardLoadSignal {
        signal: LoadSignal {
            without_body: true,
            waiting: true,
            release_in_ms: None,
        },
        heard_at_ms: 5_000,
    });
    let fresh = partner_load_of(&linked, 5_000 + PARTNER_LOAD_SIGNAL_STALE_MS);
    assert!(fresh.waiting);
    assert!(!fresh.in_play);
    assert_eq!(fresh.round_trip_ms, Some(80));
    let stale = partner_load_of(&linked, 5_001 + PARTNER_LOAD_SIGNAL_STALE_MS);
    assert!(!stale.waiting);
    partner_of(&mut linked).watch.load = Some(HeardLoadSignal {
        signal: LoadSignal {
            without_body: false,
            waiting: false,
            release_in_ms: Some(77),
        },
        heard_at_ms: 6_000,
    });
    assert!(partner_load_of(&linked, 6_100).in_play);
    let long_after = partner_load_of(&linked, 600_000);
    assert!(!long_after.in_play);
    // A named release time stays known however old the message is.
    assert_eq!(long_after.release_in_ms, Some(77));
    assert_eq!(long_after.heard_at_ms, 6_000);
}

#[test]
fn a_partner_who_leaves_takes_their_character_and_state_along() {
    let (a, b) = connected_pair();
    a.send_relayed(Message::Character(CharacterHello {
        character: Character::A2,
        exe: ExeVariant::Main,
    }));
    a.publish(snapshot());
    assert!(wait_until(|| {
        let view = b.view();
        view.partner_watch().character == Some(Character::A2) && view.partner_state().is_some()
    }));
    a.send_to_launcher(Message::MemberLeft { slot: MIRA_SLOT });
    assert!(wait_until(|| b.view().partner().is_none()));
    let view = b.view();
    assert_eq!(view.state, NetState::LauncherLinked);
    assert_eq!(view.partner_watch(), Default::default());
    assert!(view.partner_state().is_none());
    assert_eq!(co_op_status_of(&view, Character::TwoB).players, Vec::new());
}

#[test]
fn a_leaving_player_resets_only_its_own_extras() {
    use automata_game::enemy_lead::EnemyLead;
    use automata_hook::net::AutomataLinkState;

    let heard = BodySnapshot {
        held: 1,
        pressed: 1,
        speed: 2.0,
        ..BodySnapshot::default()
    };
    let lead = EnemyLead {
        poses: Vec::new(),
        starts: Vec::new(),
    };
    let mut extras = AutomataLinkState::default();
    extras.remote_inputs.receive(2, &heard);
    extras.remote_inputs.receive(3, &heard);
    extras.enemy_leads.push_back((2, lead.clone()));
    extras.enemy_leads.push_back((3, lead));
    extras.player_left(2);
    assert!(!extras.remote_inputs.holds_input_of(2));
    assert!(extras.remote_inputs.holds_input_of(3));
    assert_eq!(extras.remote_inputs.take_feed(3).held, 1);
    assert_eq!(extras.enemy_leads.len(), 1);
    assert_eq!(extras.enemy_leads[0].0, 3);
    extras.remote_inputs.receive(3, &heard);
    extras.player_joined(4);
    assert!(extras.remote_inputs.holds_input_of(3));
    extras.player_joined(3);
    assert!(!extras.remote_inputs.holds_input_of(3));
    assert!(extras.enemy_leads.is_empty());
}

#[test]
fn a_players_watch_and_load_are_read_by_slot() {
    let (a, b) = connected_pair();
    a.publish(snapshot());
    assert!(wait_until(|| b.view().player_watch(MIRA_SLOT).heard));
    let view = b.view();
    assert!(view.player_watch(MIRA_SLOT).load.is_some());
    assert_eq!(view.player_watch(ODO_SLOT), Default::default());
    assert!(!player_load_of(&view, ODO_SLOT, net_clock_ms()).in_play);
    assert!(player_load_of(&view, MIRA_SLOT, net_clock_ms()).in_play);
}

#[test]
fn relayed_messages_keep_going_to_a_silent_player() {
    use kindred_hook::net::NetGame;

    let silent = PartnerWatch {
        heard: true,
        load: Some(HeardLoadSignal {
            signal: local_load_signal(),
            heard_at_ms: 0,
        }),
        ..PartnerWatch::default()
    };
    assert!(<AutomataNet as NetGame>::player_in_play(&silent));
    assert!(<AutomataNet as NetGame>::player_in_play(
        &PartnerWatch::default()
    ));
}

#[test]
fn the_story_place_rides_every_state_and_is_compared_with_this_games_own() {
    let _one_at_a_time = TESTS_THAT_SET_THE_LOCAL_STORY_PLACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let here = StoryPlace::new(0x100, "00_30_A_Place");
    let there = StoryPlace::new(0x200, "10_00_B_Place");
    set_local_story_place(here);
    let (a, b) = connected_pair();
    a.publish(snapshot());
    assert!(wait_until(|| b.view().partner_watch().place == here));
    set_local_story_place(there);
    a.publish(snapshot_without_body());
    assert!(wait_until(|| {
        let watch = b.view().partner_watch();
        watch.place == there && watch.load.is_some_and(|heard| heard.signal.without_body)
    }));

    let mut linked = shared(NetState::Connected);
    set_local_story_place(here);
    partner_of(&mut linked).watch.place = here;
    assert_eq!(partner_load_of(&linked, 0).place, PlaceRelation::Same);
    partner_of(&mut linked).watch.place = there;
    assert_eq!(partner_load_of(&linked, 0).place, PlaceRelation::Other);
    partner_of(&mut linked).watch.place = StoryPlace::default();
    assert_eq!(partner_load_of(&linked, 0).place, PlaceRelation::Unknown);
    set_local_story_place(StoryPlace::default());
    partner_of(&mut linked).watch.place = there;
    assert_eq!(partner_load_of(&linked, 0).place, PlaceRelation::Unknown);
}

const FREE_ROAM_SEATS: u8 = 4;
const THIRD_SLOT: u8 = 2;

fn free_roam_shared(local_slot: u8) -> NetShared {
    let mut linked = shared(NetState::Connected);
    linked.rules = kindred_wire::SessionRules {
        mode: automata_game::mode::FREE_ROAM_MODE,
        max_players: FREE_ROAM_SEATS,
        map: 0,
    };
    linked.local_slot = Some(local_slot);
    linked
}

fn hears_a_load_word(shared: &mut NetShared, slot: u8, waiting: bool, heard_at_ms: u64) {
    shared
        .players
        .get_mut(&slot)
        .expect("the player joined")
        .watch = PartnerWatch {
        load: Some(HeardLoadSignal {
            signal: LoadSignal {
                without_body: true,
                waiting,
                release_in_ms: None,
            },
            heard_at_ms,
        }),
        place: StoryPlace::new(0x100, "30_AB_Ruined_City_ForcedLanding"),
        heard: true,
        ..PartnerWatch::default()
    };
}

#[test]
fn in_free_roam_the_load_gate_hears_the_other_players_body_less_state() {
    let _one_at_a_time = TESTS_THAT_SET_THE_LOCAL_STORY_PLACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut linked = free_roam_shared(0);
    set_local_story_place(StoryPlace::new(0x100, "30_AB_Ruined_City_ForcedLanding"));
    assert!(linked.campaign_partner().is_none());
    assert!(partner_load_of(&linked, 9_000).never_heard);
    hears_a_load_word(&mut linked, ODO_SLOT, false, 9_000);
    let heard = partner_load_of(&linked, 9_029);
    assert!(!heard.never_heard);
    assert!(!heard.waiting);
    assert!(!heard.in_play);
    assert_eq!(heard.place, PlaceRelation::Same);
    assert_eq!(heard.heard_at_ms, 9_000);
    assert_eq!(
        partner_place_of(&linked).describe(),
        StoryPlace::new(0x100, "30_AB_Ruined_City_ForcedLanding").describe()
    );
    set_local_story_place(StoryPlace::default());
}

#[test]
fn in_free_roam_the_load_gate_has_a_host_and_a_guest_not_a_solo_player() {
    assert_eq!(load_role_of(&free_roam_shared(0)), JumpRole::Host);
    assert_eq!(load_role_of(&free_roam_shared(ODO_SLOT)), JumpRole::Guest);
    let mut alone = free_roam_shared(0);
    alone.players.clear();
    assert_eq!(load_role_of(&alone), JumpRole::Solo);
    let mut down = free_roam_shared(0);
    down.state = NetState::LauncherLinked;
    assert_eq!(load_role_of(&down), JumpRole::Solo);
    assert_eq!(load_role_of(&shared(NetState::Connected)), JumpRole::Guest);
}

#[test]
fn in_free_roam_the_load_gate_follows_the_lowest_other_slot() {
    let mut linked = free_roam_shared(0);
    linked
        .players
        .insert(THIRD_SLOT, Player::joined(THIRD_SLOT, "Odo".to_owned()));
    hears_a_load_word(&mut linked, THIRD_SLOT, true, 5_000);
    assert!(partner_load_of(&linked, 5_100).never_heard);
    hears_a_load_word(&mut linked, ODO_SLOT, true, 5_000);
    assert!(partner_load_of(&linked, 5_100).waiting);
}

#[test]
fn the_free_roam_load_of_the_run_with_the_hang_is_released_together() {
    use automata_game::load_gate::{GateInputs, LoadGate, Release};

    let _one_at_a_time = TESTS_THAT_SET_THE_LOCAL_STORY_PLACE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    set_local_story_place(StoryPlace::new(0x100, "30_AB_Ruined_City_ForcedLanding"));
    let mut host_view = free_roam_shared(0);
    let (mut gate, _) = LoadGate::new(true, false, true, true);
    gate.load_done(1_000);
    let mut released_at = None;
    for now_ms in (1_000..=60_000_u64).step_by(1_000) {
        let heard_at_ms = now_ms.saturating_sub(29);
        hears_a_load_word(&mut host_view, ODO_SLOT, now_ms >= 8_000, heard_at_ms);
        let step = gate.step(&GateInputs {
            now_ms,
            role: load_role_of(&host_view),
            loading_screen_ready: now_ms >= 8_000,
            partner: partner_load_of(&host_view, now_ms),
        });
        if step.release {
            released_at = Some(now_ms);
            break;
        }
    }
    let released_at = released_at.expect("the gate lets the load go");
    assert!(released_at < 15_000, "released at {released_at} ms");
    assert!(matches!(gate.release(), Some(Release::Together { .. })));
    set_local_story_place(StoryPlace::default());
}

#[test]
fn a_look_reaches_the_other_side_and_is_kept_with_that_player() {
    let (a, b) = connected_pair();
    let look = PlayerLook {
        outfit_variant: 2,
        accessory_code: 11,
        hair_colour: 5,
        pod_skin: 1,
        gun_skin: 255,
    };
    a.send_relayed(Message::Look(look));
    assert!(wait_until(|| b.view().partner_watch().look == Some(look)));
    assert_eq!(a.view().partner_watch().look, None);
    a.send_to_launcher(Message::MemberLeft { slot: MIRA_SLOT });
    assert!(wait_until(|| b.view().partner().is_none()));
    assert_eq!(b.view().partner_watch().look, None);
}

#[test]
fn the_hosts_rule_decides_the_campaign_looks_and_never_free_roam() {
    let (host, guest) = connected_pair();
    assert!(!guest.view().looks_allowed());
    host.send_to_launcher(Message::LookRule {
        any_look_allowed: true,
    });
    assert!(wait_until(|| guest.view().looks_allowed()));
    host.send_to_launcher(Message::LookRule {
        any_look_allowed: false,
    });
    assert!(wait_until(|| !guest.view().looks_allowed()));
    assert!(free_roam_shared(0).looks_allowed());
}

#[test]
fn a_rule_that_does_not_come_from_the_host_is_ignored() {
    let (host, guest) = connected_pair();
    guest.send_to_launcher(Message::LookRule {
        any_look_allowed: true,
    });
    guest.send_relayed(Message::Look(PlayerLook::UNPICKED));
    assert!(wait_until(|| host.view().partner_watch().look.is_some()));
    assert!(!host.view().looks_allowed());
}

fn host_world_stop() -> Message {
    Message::WorldStop(HostWorldStop {
        stopped: true,
        total_ms: 1_500,
    })
}

fn clock_note() -> Message {
    Message::EventClock(EventClockNote {
        id: EventId {
            kind: 0,
            id: 0x123,
            sub: -1,
        },
        seq: 7,
        sent_ms: 123_456,
        frame: 1234,
        paused: false,
        echo_sent_ms: 123_000,
        echo_held_ms: 30,
    })
}

#[test]
fn a_world_stop_from_the_host_waits_in_the_guests_inbox_for_the_game_thread() {
    let (host, guest) = connected_pair();
    host.send_relayed(host_world_stop());
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken = guest.take_relayed(|message| matches!(message, Message::WorldStop(_)));
        !taken.is_empty()
    }));
    assert_eq!(taken, vec![host_world_stop()]);
}

struct PauseCopy {
    role: JumpRole,
    watches: bool,
    told: WorldStopTold,
    heard: HostStopHeard,
    freeze: WatchFreeze,
    menu_open: bool,
    bit: bool,
    clock_stopped: bool,
}

impl PauseCopy {
    fn new(role: JumpRole, watches: bool) -> Self {
        Self {
            role,
            watches,
            told: WorldStopTold::default(),
            heard: HostStopHeard::default(),
            freeze: WatchFreeze::default(),
            menu_open: false,
            bit: false,
            clock_stopped: false,
        }
    }

    fn open_the_menu(&mut self) {
        self.menu_open = true;
        self.bit = true;
    }

    fn close_the_menu(&mut self) {
        // The game's own close clears bit 31, whoever set it.
        self.menu_open = false;
        self.bit = false;
    }

    fn tick(&mut self, net: &NetThread<AutomataNet>) {
        let now_ms = net_clock_ms();
        let pause_state = if self.menu_open {
            PAUSE_STATE_SYSTEM_MENU
        } else {
            PAUSE_STATE_IDLE
        };
        let word = if self.bit { WORLD_STOP_BIT } else { 0 };
        let linked = world_stop_goes_to_the_partner(self.role, true);
        let stopped = world_stop_is_told(
            host_world_is_stopped(Some(word), Some(pause_state), Some(0)),
            false,
        );
        if let Some(told) = self.told.step(linked, stopped, now_ms) {
            net.send_relayed(Message::WorldStop(told));
        }
        let heard: Vec<HostWorldStop> = net
            .take_relayed(|message| matches!(message, Message::WorldStop(_)))
            .into_iter()
            .filter_map(|message| match message {
                Message::WorldStop(stop) => Some(stop),
                _ => None,
            })
            .collect();
        let partner_stop = self.heard.step(linked, &heard);
        let step = self.freeze.step(&WatchFreezeReadings {
            now_ms,
            partner_is_linked: linked,
            watches: self.watches,
            host_stop: partner_stop,
            host_state_age_ms: Some(0),
            a_cutscene_plays_here: false,
            event_pause_holds_the_clock: false,
            in_play: true,
            a_load_is_asked: false,
            request: RequestGlance::default(),
            own_pause_state: Some(pause_state),
            bit_is_set: self.bit,
            clock_is_stopped: self.clock_stopped,
        });
        if let Some(set) = step.write_bit {
            self.bit = set;
        }
        if let Some(stopped) = step.stop_clock {
            self.clock_stopped = stopped;
        }
    }

    fn is_frozen(&self) -> bool {
        self.freeze.is_frozen() && self.bit && self.clock_stopped
    }

    fn runs(&self) -> bool {
        !self.menu_open && !self.bit && !self.clock_stopped && !self.freeze.holds_anything()
    }
}

fn tick_both_until(
    host: (&mut PauseCopy, &NetThread<AutomataNet>),
    guest: (&mut PauseCopy, &NetThread<AutomataNet>),
    mut done: impl FnMut(&PauseCopy, &PauseCopy) -> bool,
) -> Option<Duration> {
    let started = Instant::now();
    while started.elapsed() < WAIT_LIMIT {
        host.0.tick(host.1);
        guest.0.tick(guest.1);
        if done(host.0, guest.0) {
            return Some(started.elapsed());
        }
        thread::sleep(Duration::from_millis(2));
    }
    None
}

fn tick_both_for(
    host: (&mut PauseCopy, &NetThread<AutomataNet>),
    guest: (&mut PauseCopy, &NetThread<AutomataNet>),
    ticks: usize,
) {
    for _ in 0..ticks {
        host.0.tick(host.1);
        guest.0.tick(guest.1);
        thread::sleep(Duration::from_millis(2));
    }
}

fn a_pause_freezes_the_other_copy_and_its_close_releases_it(
    pausing_is_the_host: bool,
    guest_watches: bool,
) {
    let (host_net, guest_net) = connected_pair();
    let mut host = PauseCopy::new(JumpRole::Host, false);
    let mut guest = PauseCopy::new(JumpRole::Guest, guest_watches);
    let other_is_frozen = |host: &PauseCopy, guest: &PauseCopy| {
        if pausing_is_the_host {
            guest.is_frozen() && !host.freeze.is_frozen()
        } else {
            host.is_frozen() && !guest.freeze.is_frozen()
        }
    };
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 5);
    if pausing_is_the_host {
        host.open_the_menu();
    } else {
        guest.open_the_menu();
    }
    let froze = tick_both_until(
        (&mut host, &host_net),
        (&mut guest, &guest_net),
        other_is_frozen,
    );
    assert!(froze.is_some(), "the other copy never froze");
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 20);
    assert!(
        other_is_frozen(&host, &guest),
        "the freeze holds while the menu is open, and never echoes back"
    );
    if pausing_is_the_host {
        host.close_the_menu();
    } else {
        guest.close_the_menu();
    }
    let released = tick_both_until(
        (&mut host, &host_net),
        (&mut guest, &guest_net),
        |host, guest| host.runs() && guest.runs(),
    );
    assert!(
        released.is_some_and(|took| took < PARTNER_CLOSE_RELEASES_WITHIN),
        "released after {released:?}"
    );
}

#[test]
fn the_guest_pausing_with_no_cutscene_while_it_watches_in_robotm_prologue_stg2_freezes_the_host() {
    a_pause_freezes_the_other_copy_and_its_close_releases_it(false, true);
}

#[test]
fn the_guest_pausing_while_it_plays_freezes_the_host_until_its_close() {
    a_pause_freezes_the_other_copy_and_its_close_releases_it(false, false);
}

#[test]
fn the_host_pausing_while_the_guest_plays_freezes_the_guest_until_its_close() {
    a_pause_freezes_the_other_copy_and_its_close_releases_it(true, false);
}

#[test]
fn both_pausing_and_one_closing_first_freezes_that_one_until_the_other_closes() {
    let (host_net, guest_net) = connected_pair();
    let mut host = PauseCopy::new(JumpRole::Host, false);
    let mut guest = PauseCopy::new(JumpRole::Guest, false);
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 5);
    host.open_the_menu();
    guest.open_the_menu();
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 20);
    assert!(!host.freeze.is_frozen() && !guest.freeze.is_frozen());
    host.close_the_menu();
    let host_freezes = tick_both_until(
        (&mut host, &host_net),
        (&mut guest, &guest_net),
        |host, _| host.is_frozen(),
    );
    assert!(
        host_freezes.is_some(),
        "the host must wait for the guest's menu"
    );
    guest.close_the_menu();
    let released = tick_both_until(
        (&mut host, &host_net),
        (&mut guest, &guest_net),
        |host, guest| host.runs() && guest.runs(),
    );
    assert!(
        released.is_some_and(|took| took < PARTNER_CLOSE_RELEASES_WITHIN),
        "released after {released:?}"
    );
}

#[test]
fn pause_spam_on_both_sides_ends_with_both_games_running() {
    let (host_net, guest_net) = connected_pair();
    let mut host = PauseCopy::new(JumpRole::Host, false);
    let mut guest = PauseCopy::new(JumpRole::Guest, true);
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 5);
    for press in 0..60_usize {
        if press % 3 == 0 {
            if host.menu_open {
                host.close_the_menu();
            } else {
                host.open_the_menu();
            }
        }
        if press % 4 == 1 || press % 7 == 0 {
            if guest.menu_open {
                guest.close_the_menu();
            } else {
                guest.open_the_menu();
            }
        }
        tick_both_for(
            (&mut host, &host_net),
            (&mut guest, &guest_net),
            1 + press % 3,
        );
    }
    if host.menu_open {
        host.close_the_menu();
    }
    if guest.menu_open {
        guest.close_the_menu();
    }
    let released = tick_both_until(
        (&mut host, &host_net),
        (&mut guest, &guest_net),
        |host, guest| host.runs() && guest.runs(),
    );
    assert!(
        released.is_some_and(|took| took < PARTNER_CLOSE_RELEASES_WITHIN),
        "released after {released:?}"
    );
    tick_both_for((&mut host, &host_net), (&mut guest, &guest_net), 50);
    assert!(
        host.runs() && guest.runs(),
        "a copy froze again with no menu open"
    );
}

#[test]
fn an_event_clock_note_waits_in_the_inbox_for_the_game_thread() {
    let (host, guest) = connected_pair();
    host.send_relayed(clock_note());
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken = guest.take_relayed_from(|message| matches!(message, Message::EventClock(_)));
        !taken.is_empty()
    }));
    assert_eq!(taken, vec![(MIRA_SLOT, clock_note())]);
}

#[test]
fn the_routing_sends_the_pause_messages_to_the_inbox_and_the_link_ones_nowhere() {
    assert_eq!(route_of(&host_world_stop()), MessageRoute::Inbox);
    assert_eq!(route_of(&clock_note()), MessageRoute::Inbox);
    assert!(host_world_stop().is_relayed() && clock_note().is_relayed());
    assert_eq!(route_of(&Message::Bye), MessageRoute::Ignored);
    assert_eq!(
        route_of(&Message::LookRule {
            any_look_allowed: true
        }),
        MessageRoute::OwnHandler
    );
}

fn a_world_ping() -> Message {
    Message::WorldPing(PingNote {
        phase_id: 0x100,
        point: [1.5, -2.0, 3.25],
        target: None,
    })
}

#[test]
fn a_world_ping_waits_in_the_inbox_with_its_sender_for_the_game_thread() {
    let (host, guest) = connected_pair();
    host.send_relayed(a_world_ping());
    let mut taken = Vec::new();
    assert!(wait_until(|| {
        taken = guest.take_relayed_from(|message| matches!(message, Message::WorldPing(_)));
        !taken.is_empty()
    }));
    assert_eq!(taken, vec![(MIRA_SLOT, a_world_ping())]);
    assert_eq!(route_of(&a_world_ping()), MessageRoute::Inbox);
}

fn boss_pose_at(now_ms: u64) -> EnemyPose {
    EnemyPose {
        id: EnemyId::Placed {
            layout: 0x4599_86BB,
            entry: 0x83B9_5293,
        },
        position: [
            BOSS_SPEED_UNITS_PER_SECOND * now_ms as f32 / 1_000.0,
            -68.44,
            1_000.0,
        ],
        facing: 0.5,
        state: [0x83, 1, 0, 0],
        starts: 3,
        target: LeadTarget::HostPlayer,
    }
}

#[test]
fn a_boss_moving_ten_units_a_second_on_the_host_stays_within_one_unit_on_the_guest() {
    // The host holds slot 0; the clock is the test's own, frame by frame.
    let (host, guest) = connected_pair();
    let boss = boss_pose_at(0).id;
    let mut follower = LeadFollower::default();
    follower.note_body(boss, 0x77, 0);
    let mut sent_ms = None;
    let mut local = boss_pose_at(0).position;
    let mut largest_gap: f32 = 0.0;
    let settled_from_ms = 500;
    for now_ms in (0..3_000).step_by(GUEST_FRAME_MS as usize) {
        if boss_poses_are_due(sent_ms, now_ms) {
            sent_ms = Some(now_ms);
            for part in lead_parts(&[boss_pose_at(now_ms)], &[]) {
                host.send_relayed(Message::EnemyLead(part));
            }
            let mut heard = Vec::new();
            assert!(wait_until(|| {
                heard
                    .extend(guest.update(|shared| core::mem::take(&mut shared.extras.enemy_leads)));
                !heard.is_empty()
            }));
            for (sender, lead) in heard {
                assert_eq!(sender, MIRA_SLOT);
                follower.hear(now_ms, &lead);
            }
        }
        let place = follower
            .interpolated_place(boss, now_ms)
            .expect("the host's pose is fresh");
        if let PlaceStep::MoveTo(written) = place_step_by(&BOSS_PLACE_RULE, local, place.position) {
            local = written;
        }
        if now_ms >= settled_from_ms {
            let host_place = boss_pose_at(now_ms).position;
            let gap = host_place
                .iter()
                .zip(local)
                .map(|(host_axis, axis)| (host_axis - axis) * (host_axis - axis))
                .sum::<f32>()
                .sqrt();
            largest_gap = largest_gap.max(gap);
        }
    }
    assert!(
        largest_gap <= 1.0,
        "the guest's boss fell {largest_gap} behind"
    );
    assert!(largest_gap > 0.0);
}
