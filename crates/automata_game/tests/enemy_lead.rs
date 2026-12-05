use automata_game::address::{ENEMY_STATE_START_FUNCTION, ENEMY_TARGET_SETTER_FUNCTION};
use automata_game::enemies::EnemyId;
use automata_game::enemy_lead::{
    BOSS_CLASS_HEALTH_FROM, BOSS_PLACE_LINES_LOGGED_PER_FIGHT, BOSS_PLACE_RULE,
    BOSS_POSE_IS_SENT_EVERY_MS, BossPlaceLog, BossStartLog,
    ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS, ENEMY_PLACE_IS_LOGGED_EVERY_MS, ENEMY_PLACE_RULE,
    ENEMY_POSES_IN_ONE_LEAD_MESSAGE, EnemyLead, EnemyPose, FollowedPlace, GuestHold,
    HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS, HookedStarts, LeadFollower, LeadTarget,
    PLACE_ERROR_SNAPPED, PlaceLog, PlaceStep, PlayerPlaces, QueuedStart, StartTally,
    boss_poses_are_due, facing_to_write, facing_to_write_by, guest_boss_place_line, guest_hold,
    guest_target_handle, host_boss_place_line, lead_parts, lead_target_of, place_line, place_step,
    place_step_by, played_start_line, sent_start_line, target_wanted_on_the_host,
};
use automata_game::exe::ExeVariant;

const HOST_HERO: u32 = 0x0001_0203;
const PARTNER_BODY: u32 = 0x0004_0506;
const GUEST_HERO: u32 = 0x0007_0809;

const LOGGED_BOSS: EnemyId = EnemyId::Placed {
    layout: 0x4599_86BB,
    entry: 0x83B9_5293,
};
const LOGGED_BOSS_BODY_HANDLE: u32 = 0x0123_4567;
const LOGGED_HOST_DEFEAT_HEARD_AT_MS: u64 = 42_130;
const LOGGED_BOSS_STARTS_HEARD: [(u64, u32, i32); 12] = [
    (96, 15, 0x3E8),
    (3_379, 16, 0x83),
    (5_897, 17, 0x83),
    (11_880, 18, 0x83),
    (11_963, 19, 0x3F0),
    (25_597, 20, 0x3E8),
    (25_614, 21, 0x83),
    (28_046, 22, 0x83),
    (33_046, 23, 0x83),
    (34_980, 24, 0xA0),
    (40_530, 25, 0x9F),
    (42_130, 26, 0xA9),
];

fn id(serial: u32) -> EnemyId {
    EnemyId::Generated {
        generator: 0x00AB_CDEF,
        serial,
    }
}

fn pose(serial: u32, starts: u32) -> EnemyPose {
    EnemyPose {
        id: id(serial),
        position: [10.0, 0.5, -4.0],
        facing: 1.0,
        state: [0x12, 3, 0, 0],
        starts,
        target: LeadTarget::HostPlayer,
    }
}

fn lead(poses: &[EnemyPose]) -> EnemyLead {
    EnemyLead {
        poses: poses.to_vec(),
        starts: Vec::new(),
    }
}

fn played_state(follower: &mut LeadFollower, id: EnemyId, now_ms: u64) -> Option<[i32; 4]> {
    follower.start_to_play(id, now_ms).map(|start| start.state)
}

fn queued(serial: u32, number: u32, state_id: i32) -> QueuedStart {
    QueuedStart {
        id: id(serial),
        number,
        state: [state_id, 0, 0, 0],
        ago_ms: 40,
    }
}

fn follower_with_a_settled_body(now_ms: u64) -> LeadFollower {
    let mut follower = LeadFollower::default();
    follower.note_body(id(1), 0x77, now_ms);
    follower
}

#[test]
fn the_state_start_and_target_setter_are_the_ones_read_from_both_exes() {
    assert_eq!(ENEMY_STATE_START_FUNCTION.rva(ExeVariant::Main), 0x63_7970);
    assert_eq!(
        ENEMY_STATE_START_FUNCTION.rva(ExeVariant::Compat),
        0x63_0820
    );
    assert_eq!(
        ENEMY_TARGET_SETTER_FUNCTION.rva(ExeVariant::Main),
        0x63_ED20
    );
    assert_eq!(
        ENEMY_TARGET_SETTER_FUNCTION.rva(ExeVariant::Compat),
        0x63_7BA0
    );
}

#[test]
fn a_round_of_poses_is_cut_into_messages_that_each_pass_the_check() {
    let poses: Vec<EnemyPose> = (0..20).map(|serial| pose(serial, 0)).collect();
    let parts = lead_parts(&poses, &[]);
    assert_eq!(parts.len(), 3);
    assert!(parts.iter().all(EnemyLead::is_valid));
    assert_eq!(parts[0].poses.len(), ENEMY_POSES_IN_ONE_LEAD_MESSAGE);
    assert_eq!(parts.iter().map(|part| part.poses.len()).sum::<usize>(), 20);
}

#[test]
fn a_pose_with_a_place_off_the_scale_is_not_sent() {
    let mut bad = pose(1, 0);
    bad.position[1] = f32::NAN;
    assert!(!bad.is_valid());
    assert!(lead_parts(&[bad], &[]).is_empty());
    let mut far = pose(2, 0);
    far.facing = 100.0;
    assert!(!lead(&[far]).is_valid());
}

#[test]
fn a_message_with_too_many_poses_fails_the_check() {
    let poses: Vec<EnemyPose> = (0..=ENEMY_POSES_IN_ONE_LEAD_MESSAGE as u32)
        .map(|serial| pose(serial, 0))
        .collect();
    assert!(!lead(&poses).is_valid());
}

#[test]
fn the_hold_lifts_one_second_after_the_hosts_stream_for_an_enemy_stops() {
    let mut follower = follower_with_a_settled_body(0);
    let heard_at = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    follower.hear(heard_at, &lead(&[pose(1, 0)]));
    assert!(follower.holds(id(1), heard_at));
    assert!(follower.holds(id(1), heard_at + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS - 1));
    assert!(!follower.holds(id(1), heard_at + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS));
    assert_eq!(
        follower.fresh_pose(id(1), heard_at + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS),
        None
    );
}

#[test]
fn a_body_new_on_this_copy_is_not_held_until_it_has_lived_here_a_while() {
    let mut follower = LeadFollower::default();
    follower.note_body(id(1), 0x77, 1_000);
    follower.hear(1_000, &lead(&[pose(1, 0)]));
    assert!(!follower.holds(id(1), 1_000));
    follower.hear(2_000, &lead(&[pose(1, 0)]));
    assert!(follower.holds(id(1), 1_000 + ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS));
}

#[test]
fn a_new_handle_for_the_same_enemy_starts_its_time_here_again() {
    let mut follower = follower_with_a_settled_body(0);
    follower.hear(5_000, &lead(&[pose(1, 0)]));
    assert!(follower.holds(id(1), 5_000));
    follower.note_body(id(1), 0x78, 5_000);
    assert!(!follower.holds(id(1), 5_000));
}

#[test]
fn an_enemy_the_host_never_told_is_never_held() {
    let follower = follower_with_a_settled_body(0);
    assert!(!follower.holds(id(1), 10_000));
}

#[test]
fn each_host_start_is_played_once_and_the_first_pose_plays_the_hosts_state() {
    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    follower.hear(now, &lead(&[pose(1, 4)]));
    assert_eq!(
        played_state(&mut follower, id(1), now),
        Some([0x12, 3, 0, 0])
    );
    assert_eq!(follower.start_to_play(id(1), now), None);
    follower.hear(now + 100, &lead(&[pose(1, 4)]));
    assert_eq!(follower.start_to_play(id(1), now + 100), None);
    follower.hear(now + 200, &lead(&[pose(1, 5)]));
    assert_eq!(
        played_state(&mut follower, id(1), now + 200),
        Some([0x12, 3, 0, 0])
    );
}

#[test]
fn no_start_is_played_once_the_hold_has_lifted() {
    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    follower.hear(now, &lead(&[pose(1, 4)]));
    assert_eq!(
        follower.start_to_play(id(1), now + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS),
        None
    );
}

#[test]
fn bodies_this_copy_no_longer_holds_are_forgotten_but_fresh_poses_kept() {
    let mut follower = follower_with_a_settled_body(0);
    follower.hear(5_000, &lead(&[pose(1, 0), pose(2, 0)]));
    follower.keep_only(&[], 5_100);
    assert!(!follower.holds(id(1), 5_100));
    assert!(follower.fresh_pose(id(2), 5_100).is_some());
    follower.keep_only(&[], 5_000 + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS);
    assert_eq!(follower.heard_at_ms(id(2)), None);
}

#[test]
fn a_near_enemy_is_left_alone_a_far_one_is_put_on_the_hosts_place() {
    assert_eq!(
        place_step([1.0, 0.0, 1.0], [1.01, 0.0, 1.0]),
        PlaceStep::Leave
    );
    let host = [PLACE_ERROR_SNAPPED + 1.0, 0.0, 0.0];
    assert_eq!(place_step([0.0, 0.0, 0.0], host), PlaceStep::MoveTo(host));
}

#[test]
fn an_enemy_between_is_eased_toward_the_hosts_place() {
    let PlaceStep::MoveTo(moved) = place_step([0.0, 0.0, 0.0], [2.0, 0.0, 0.0]) else {
        panic!("an error of two units is eased");
    };
    assert!(moved[0] > 0.0 && moved[0] < 2.0);
    assert!(moved[1].abs() < f32::EPSILON && moved[2].abs() < f32::EPSILON);
}

#[test]
fn a_place_that_is_not_a_number_is_left_alone() {
    assert_eq!(
        place_step([0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0]),
        PlaceStep::Leave
    );
}

#[test]
fn facing_eases_along_the_shorter_turn_and_stays_in_one_turn() {
    assert_eq!(facing_to_write(1.0, 1.01), None);
    let eased = facing_to_write(3.0, -3.0).expect("a turn of about 0.28 radians is eased");
    assert!(
        eased > 3.0 || eased < -3.0,
        "eased the short way across pi: {eased}"
    );
    assert!((-core::f32::consts::PI..core::f32::consts::PI).contains(&eased));
}

#[test]
fn the_first_tally_counts_nothing_and_sends_what_was_read() {
    let mut tally = StartTally::default();
    assert_eq!(tally.tally(id(1), [5, 1, 0, 0], None), (0, [5, 1, 0, 0]));
}

#[test]
fn a_hooked_start_counts_with_its_own_arguments() {
    let mut tally = StartTally::default();
    let first = HookedStarts {
        count: 7,
        last: [5, 0, 0, 0],
        recent: Default::default(),
    };
    tally.tally(id(1), [5, 2, 0, 0], Some(first));
    let second = HookedStarts {
        count: 9,
        last: [0x20, 1, 2, 3],
        recent: Default::default(),
    };
    assert_eq!(
        tally.tally(id(1), [0x20, 4, 0, 0], Some(second)),
        (2, [0x20, 1, 2, 3])
    );
    assert_eq!(
        tally.tally(id(1), [0x20, 5, 0, 0], Some(second)),
        (2, [0x20, 1, 2, 3])
    );
}

#[test]
fn a_changed_state_id_without_a_hooked_start_counts_once() {
    let mut tally = StartTally::default();
    tally.tally(id(1), [5, 0, 0, 0], None);
    assert_eq!(tally.tally(id(1), [5, 9, 0, 0], None), (0, [5, 0, 0, 0]));
    assert_eq!(tally.tally(id(1), [6, 1, 0, 0], None), (1, [6, 1, 0, 0]));
    assert_eq!(tally.tally(id(1), [6, 2, 0, 0], None), (1, [6, 1, 0, 0]));
}

#[test]
fn a_tally_kept_for_an_enemy_that_left_starts_again_from_nothing() {
    let mut tally = StartTally::default();
    tally.tally(id(1), [5, 0, 0, 0], None);
    tally.tally(id(1), [6, 0, 0, 0], None);
    tally.keep_only(&[]);
    assert_eq!(tally.tally(id(1), [7, 0, 0, 0], None), (0, [7, 0, 0, 0]));
}

#[test]
fn place_lines_come_once_per_two_second_step_of_the_wall_clock() {
    let mut log = PlaceLog::default();
    let step = ENEMY_PLACE_IS_LOGGED_EVERY_MS;
    assert!(log.round_is_due(10 * step + 1_900));
    assert!(!log.round_is_due(10 * step + 1_999));
    assert!(log.round_is_due(11 * step));
    assert!(!log.round_is_due(11 * step + 50));
    assert!(log.take_line(0).allowed);
}

#[test]
fn a_place_line_names_the_enemy_by_the_id_both_copies_share() {
    let line = place_line(
        id(3),
        [1.0, -2.5, 3.25],
        [0x12, 1, 0, 0],
        "following the host",
    );
    assert_eq!(
        line,
        "enemies: place of generator 0xABCDEF spawn 3 at 1.00 -2.50 3.25, state 0x12 1 0 0, following the host"
    );
}

#[test]
fn the_host_keeps_the_target_until_the_other_player_is_clearly_nearer() {
    let players = PlayerPlaces {
        host_player: Some([10.0, 0.0, 0.0]),
        guest_player: Some([-8.0, 0.0, 0.0]),
    };
    assert_eq!(
        target_wanted_on_the_host([0.0, 0.0, 0.0], players, LeadTarget::HostPlayer),
        Some(LeadTarget::HostPlayer)
    );
    let nearer = PlayerPlaces {
        guest_player: Some([-5.0, 0.0, 0.0]),
        ..players
    };
    assert_eq!(
        target_wanted_on_the_host([0.0, 0.0, 0.0], nearer, LeadTarget::HostPlayer),
        Some(LeadTarget::GuestPlayer)
    );
    assert_eq!(
        target_wanted_on_the_host([0.0, 0.0, 0.0], nearer, LeadTarget::GuestPlayer),
        Some(LeadTarget::GuestPlayer)
    );
}

#[test]
fn a_target_that_is_neither_player_is_left_to_the_game() {
    let players = PlayerPlaces {
        host_player: Some([1.0, 0.0, 0.0]),
        guest_player: Some([2.0, 0.0, 0.0]),
    };
    for current in [LeadTarget::Nobody, LeadTarget::SomethingElse] {
        assert_eq!(
            target_wanted_on_the_host([0.0, 0.0, 0.0], players, current),
            None
        );
    }
}

#[test]
fn without_the_guests_body_the_host_keeps_its_own_hero_as_the_target() {
    let players = PlayerPlaces {
        host_player: Some([100.0, 0.0, 0.0]),
        guest_player: None,
    };
    assert_eq!(
        target_wanted_on_the_host([0.0, 0.0, 0.0], players, LeadTarget::GuestPlayer),
        Some(LeadTarget::HostPlayer)
    );
}

#[test]
fn a_handle_is_named_by_the_player_it_belongs_to() {
    let named = |handle| lead_target_of(handle, Some(HOST_HERO), Some(PARTNER_BODY));
    assert_eq!(named(0), LeadTarget::Nobody);
    assert_eq!(named(u32::MAX), LeadTarget::Nobody);
    assert_eq!(named(HOST_HERO), LeadTarget::HostPlayer);
    assert_eq!(named(PARTNER_BODY), LeadTarget::GuestPlayer);
    assert_eq!(named(0x0099_0000), LeadTarget::SomethingElse);
}

#[test]
fn on_the_guest_the_hosts_player_is_the_partner_body_and_the_guests_is_its_own_hero() {
    let mapped = |target| guest_target_handle(target, Some(GUEST_HERO), Some(PARTNER_BODY));
    assert_eq!(mapped(LeadTarget::HostPlayer), Some(PARTNER_BODY));
    assert_eq!(mapped(LeadTarget::GuestPlayer), Some(GUEST_HERO));
    assert_eq!(mapped(LeadTarget::Nobody), None);
    assert_eq!(mapped(LeadTarget::SomethingElse), None);
}

#[test]
fn a_defeat_state_of_the_host_is_left_to_the_defeat_it_tells() {
    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    let mut defeat = pose(1, 9);
    defeat.state = [0x8E, 0, 0, 0];
    follower.hear(now, &lead(&[defeat]));
    assert_eq!(follower.start_to_play(id(1), now), None);
}

#[test]
fn every_start_inside_one_send_is_queued_in_order_and_defeat_states_are_left_out_on_the_guest() {
    let mut tally = StartTally::default();
    let before = HookedStarts::first([0x10, 0, 0, 0], 1_000);
    tally.tally(id(1), [0x10, 0, 0, 0], Some(before));
    let after = before
        .with_start([0x8E, 1, 0, 0], 1_020)
        .with_start([0xAC, 2, 0, 0], 1_050)
        .with_start([0x30, 3, 0, 0], 1_080);
    let (starts, sent) = tally.tally(id(1), [0x30, 3, 0, 0], Some(after));
    assert_eq!((starts, sent), (3, [0x30, 3, 0, 0]));
    let queued = tally.take_queued(id(1), 1_100);
    assert_eq!(
        queued.iter().map(|start| start.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert_eq!(
        queued
            .iter()
            .map(|start| start.state[0])
            .collect::<Vec<_>>(),
        [0x8E, 0xAC, 0x30]
    );
    assert_eq!(
        queued.iter().map(|start| start.ago_ms).collect::<Vec<_>>(),
        [80, 50, 20]
    );
    assert!(tally.take_queued(id(1), 1_200).is_empty());

    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    let mut message = lead(&[pose(1, 3)]);
    message.starts = queued;
    follower.hear(now, &message);
    let mut played = Vec::new();
    while let Some(start) = follower.start_to_play(id(1), now) {
        played.push((start.number, start.state[0]));
    }
    assert_eq!(played, [(Some(3), 0x30)]);
    assert_eq!(follower.start_to_play(id(1), now), None);
}

#[test]
fn queued_starts_that_are_not_defeat_states_are_all_played() {
    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    let mut message = lead(&[pose(1, 3)]);
    message.starts = vec![queued(1, 1, 0x20), queued(1, 2, 0x21), queued(1, 3, 0x22)];
    follower.hear(now, &message);
    let mut played = Vec::new();
    while let Some(start) = follower.start_to_play(id(1), now) {
        played.push(start.state[0]);
    }
    assert_eq!(played, [0x20, 0x21, 0x22]);
    assert_eq!(follower.start_to_play(id(1), now), None);
}

#[test]
fn a_queued_start_heard_twice_or_out_of_date_is_played_once() {
    let mut follower = follower_with_a_settled_body(0);
    let now = ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
    let mut first = lead(&[pose(1, 2)]);
    first.starts = vec![queued(1, 1, 0x20), queued(1, 2, 0x21)];
    follower.hear(now, &first);
    let mut overlap = lead(&[pose(1, 3)]);
    overlap.starts = vec![queued(1, 2, 0x21), queued(1, 3, 0x22)];
    follower.hear(now + 100, &overlap);
    let mut played = Vec::new();
    while let Some(start) = follower.start_to_play(id(1), now + 100) {
        played.push(start.state[0]);
    }
    assert_eq!(played, [0x20, 0x21, 0x22]);
}

#[test]
fn starts_heard_before_the_hold_begins_are_dropped_and_the_latest_pose_plays_instead() {
    let mut follower = LeadFollower::default();
    follower.note_body(id(1), 0x77, 1_000);
    let mut message = lead(&[pose(1, 3)]);
    message.starts = vec![queued(1, 2, 0x21), queued(1, 3, 0x22)];
    follower.hear(1_000, &message);
    assert!(follower.start_to_play(id(1), 1_000).is_none());
    follower.hear(2_600, &lead(&[pose(1, 3)]));
    let start = follower
        .start_to_play(id(1), 2_600)
        .expect("the latest pose plays");
    assert_eq!((start.number, start.state), (None, [0x12, 3, 0, 0]));
}

#[test]
fn the_host_remembers_at_most_the_most_recent_starts_of_an_enemy() {
    let mut tally = StartTally::default();
    let mut hooked = HookedStarts::first([1, 0, 0, 0], 10);
    tally.tally(id(1), [1, 0, 0, 0], Some(hooked));
    for state_id in 2..=10 {
        hooked = hooked.with_start([state_id, 0, 0, 0], 10 * i64::from(state_id) as u64);
    }
    tally.tally(id(1), [10, 0, 0, 0], Some(hooked));
    let numbers: Vec<u32> = tally
        .take_queued(id(1), 200)
        .iter()
        .map(|start| start.number)
        .collect();
    assert_eq!(numbers, [6, 7, 8, 9]);
}

#[test]
fn starts_wait_for_a_paused_host_and_a_lead_cuts_them_by_enemy() {
    let mut tally = StartTally::default();
    let before = HookedStarts::first([1, 0, 0, 0], 10);
    tally.tally(id(1), [1, 0, 0, 0], Some(before));
    tally.tally(
        id(1),
        [2, 0, 0, 0],
        Some(before.with_start([2, 0, 0, 0], 20)),
    );
    let waiting = tally.take_queued(id(1), 30);
    assert_eq!(waiting.len(), 1);
    let parts = lead_parts(&[pose(1, 1)], &waiting);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[1].starts, waiting);
    assert!(parts.iter().all(EnemyLead::is_valid));
    assert_eq!(lead_parts(&[pose(2, 0)], &waiting).len(), 1);
}

#[test]
fn only_enemies_that_showed_boss_health_get_start_lines() {
    let mut log = BossStartLog::default();
    log.note_health(id(1), BOSS_CLASS_HEALTH_FROM);
    log.note_health(id(2), BOSS_CLASS_HEALTH_FROM - 1);
    assert!(log.is_boss(id(1)));
    assert!(!log.is_boss(id(2)));
    let sent = sent_start_line(id(1), 7, [0x8E, 1, 2, 3], 40);
    assert!(sent.contains("start 7") && sent.contains("0x8E 1 2 3") && sent.contains("40 ms"));
    let played = played_start_line(id(1), None, [0x20, 0, 0, 0], 0, true);
    assert!(played.contains("latest pose") && played.contains("started: true"));
}

#[test]
fn a_normal_enemy_keeps_its_six_unit_snap_and_quarter_ease() {
    let local = [0.0, 0.0, 0.0];
    assert_eq!(ENEMY_PLACE_RULE.snapped, PLACE_ERROR_SNAPPED);
    assert_eq!(
        place_step(local, [5.0, 0.0, 0.0]),
        PlaceStep::MoveTo([1.25, 0.0, 0.0])
    );
    assert_eq!(
        place_step(local, [5.0, 0.0, 0.0]),
        place_step_by(&ENEMY_PLACE_RULE, local, [5.0, 0.0, 0.0])
    );
    assert_eq!(
        place_step(local, [7.0, 0.0, 0.0]),
        PlaceStep::MoveTo([7.0, 0.0, 0.0])
    );
    assert_eq!(
        facing_to_write(0.0, 1.0),
        facing_to_write_by(&ENEMY_PLACE_RULE, 0.0, 1.0)
    );
}

#[test]
fn a_boss_is_put_on_the_hosts_place_from_one_and_a_half_units_and_eased_by_half_below() {
    let local = [0.0, 0.0, 0.0];
    assert_eq!(
        place_step_by(&BOSS_PLACE_RULE, local, [2.0, 0.0, 0.0]),
        PlaceStep::MoveTo([2.0, 0.0, 0.0])
    );
    assert_eq!(
        place_step_by(&BOSS_PLACE_RULE, local, [1.0, 0.0, 0.0]),
        PlaceStep::MoveTo([0.5, 0.0, 0.0])
    );
    assert_eq!(
        place_step_by(&BOSS_PLACE_RULE, local, [0.01, 0.0, 0.0]),
        PlaceStep::Leave
    );
    assert_eq!(
        place_step(local, [2.0, 0.0, 0.0]),
        PlaceStep::MoveTo([0.5, 0.0, 0.0])
    );
    let facing = facing_to_write_by(&BOSS_PLACE_RULE, 0.0, 1.0).expect("turns");
    assert!((facing - 0.5).abs() < 1e-6);
}

#[test]
fn a_boss_is_led_between_the_two_newest_poses_one_interval_behind() {
    let mut follower = LeadFollower::default();
    let mut first = pose(1, 0);
    first.position = [0.0, 0.0, 0.0];
    first.facing = 0.0;
    let mut second = first;
    second.position = [1.0, 0.0, 0.0];
    second.facing = 1.0;
    follower.hear(1_000, &lead(&[first]));
    follower.hear(1_000 + BOSS_POSE_IS_SENT_EVERY_MS, &lead(&[second]));
    let newest_heard_ms = 1_000 + BOSS_POSE_IS_SENT_EVERY_MS;
    let at_the_newest = follower
        .interpolated_place(id(1), newest_heard_ms)
        .expect("a fresh pose");
    assert_eq!(at_the_newest.position, [0.0, 0.0, 0.0]);
    let halfway_ms = newest_heard_ms + BOSS_POSE_IS_SENT_EVERY_MS / 2;
    let halfway = follower
        .interpolated_place(id(1), halfway_ms)
        .expect("a fresh pose");
    let expected = (BOSS_POSE_IS_SENT_EVERY_MS / 2) as f32 / BOSS_POSE_IS_SENT_EVERY_MS as f32;
    assert!((halfway.position[0] - expected).abs() < 1e-4);
    assert!((halfway.facing - expected).abs() < 1e-4);
    let late = follower
        .interpolated_place(id(1), newest_heard_ms + 500)
        .expect("a fresh pose");
    assert_eq!(late.position, FollowedPlace::of(&second).position);
    assert!((late.facing - second.facing).abs() < 1e-5);
}

#[test]
fn two_poses_heard_in_one_frame_keep_the_older_one_to_interpolate_from() {
    let mut follower = LeadFollower::default();
    let mut first = pose(1, 0);
    first.position = [0.0, 0.0, 0.0];
    let mut repeated = first;
    repeated.position = [0.5, 0.0, 0.0];
    let mut newest = first;
    newest.position = [1.0, 0.0, 0.0];
    follower.hear(1_000, &lead(&[first]));
    follower.hear(1_100, &lead(&[repeated]));
    follower.hear(1_100, &lead(&[newest]));
    let place = follower
        .interpolated_place(id(1), 1_100)
        .expect("a fresh pose");
    let from_the_first = (100 - BOSS_POSE_IS_SENT_EVERY_MS) as f32 / 100.0;
    assert!((place.position[0] - from_the_first).abs() < 1e-4);
}

#[test]
fn boss_poses_go_again_once_per_boss_pose_interval() {
    assert!(boss_poses_are_due(None, 0));
    assert!(!boss_poses_are_due(
        Some(1_000),
        1_000 + BOSS_POSE_IS_SENT_EVERY_MS - 1
    ));
    assert!(boss_poses_are_due(
        Some(1_000),
        1_000 + BOSS_POSE_IS_SENT_EVERY_MS
    ));
}

#[test]
fn a_boss_place_line_comes_once_a_second_until_the_fight_has_had_its_lines() {
    let mut log = BossPlaceLog::default();
    assert!(log.line_is_due(LOGGED_BOSS, 10_000));
    assert!(!log.line_is_due(LOGGED_BOSS, 10_999));
    assert!(log.line_is_due(id(1), 10_999));
    assert!(log.line_is_due(LOGGED_BOSS, 11_000));
    let lines = (12..)
        .take(2 * BOSS_PLACE_LINES_LOGGED_PER_FIGHT as usize)
        .filter(|second| log.line_is_due(LOGGED_BOSS, second * 1_000))
        .count();
    assert_eq!(lines, BOSS_PLACE_LINES_LOGGED_PER_FIGHT as usize - 2);
    log.keep_only(&[id(1)]);
    assert!(log.line_is_due(LOGGED_BOSS, 5_000_000));
}

#[test]
fn boss_place_lines_carry_both_places_the_states_and_the_gap() {
    assert_eq!(
        host_boss_place_line(LOGGED_BOSS, [-549.44, -68.44, 1020.8], [0xA9, 1, 0, 0]),
        "boss place: layout 0x459986BB entry 0x83B95293: host at -549.44 -68.44 1020.80, state 0xA9 1, led by this copy (host)"
    );
    assert_eq!(
        guest_boss_place_line(
            LOGGED_BOSS,
            [-564.44, -68.44, 1020.8],
            [0xAC, 1, 0, 0],
            Some(([-549.44, -68.44, 1020.8], [0xA9, 1, 0, 0])),
            GuestHold::DefeatToldByTheHost.note(),
        ),
        "boss place: layout 0x459986BB entry 0x83B95293: guest at -564.44 -68.44 1020.80, state 0xAC 1, host at -549.44 -68.44 1020.80, state 0xA9 1, gap 15.00, not held (the host told its defeat), on its own"
    );
}

#[test]
fn the_logged_boss_fight_stays_held_until_the_host_tells_its_defeat() {
    // Guest clock from 06:08:00; the starts and the defeat as the guest heard them.
    let mut follower = LeadFollower::default();
    follower.note_body(LOGGED_BOSS, LOGGED_BOSS_BODY_HANDLE, 0);
    let mut played = Vec::new();
    let mut newest = (14, 0x3EF);
    for clock_ms in (0..70_000).step_by(16) {
        let now_ms = clock_ms + ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS;
        let starts: Vec<QueuedStart> = LOGGED_BOSS_STARTS_HEARD
            .iter()
            .filter(|(heard_ms, _, _)| (clock_ms.saturating_sub(16)..clock_ms).contains(heard_ms))
            .map(|&(_, number, state_id)| QueuedStart {
                id: LOGGED_BOSS,
                number,
                state: [state_id, 0, 0, 0],
                ago_ms: 50,
            })
            .collect();
        if let Some(last) = starts.last() {
            newest = (last.number, last.state[0]);
        }
        let host_pose = EnemyPose {
            id: LOGGED_BOSS,
            position: [-462.0 - clock_ms as f32 / 400.0, -68.44, 1041.0],
            facing: 0.0,
            state: [newest.1, 1, 0, 0],
            starts: newest.0,
            target: LeadTarget::HostPlayer,
        };
        follower.hear(
            now_ms,
            &EnemyLead {
                poses: vec![host_pose],
                starts,
            },
        );
        follower.note_body(LOGGED_BOSS, LOGGED_BOSS_BODY_HANDLE, now_ms);
        let defeat_told = clock_ms >= LOGGED_HOST_DEFEAT_HEARD_AT_MS;
        let hold = guest_hold(&follower, LOGGED_BOSS, now_ms, false, defeat_told);
        let expected = if defeat_told {
            GuestHold::DefeatToldByTheHost
        } else {
            GuestHold::Following
        };
        assert_eq!(hold, expected, "at {clock_ms} ms after 06:08:00");
        if hold.is_held()
            && let Some(start) = follower.start_to_play(LOGGED_BOSS, now_ms)
            && start.number.is_some()
        {
            played.push(start.state[0]);
        }
    }
    let heard_before_the_defeat: Vec<i32> = LOGGED_BOSS_STARTS_HEARD
        .iter()
        .filter(|(heard_ms, _, _)| *heard_ms < LOGGED_HOST_DEFEAT_HEARD_AT_MS)
        .map(|&(_, _, state_id)| state_id)
        .collect();
    assert_eq!(played, heard_before_the_defeat);
}

#[test]
fn a_paused_copy_or_a_silent_host_lets_the_boss_go_and_says_why() {
    let mut follower = LeadFollower::default();
    follower.note_body(LOGGED_BOSS, LOGGED_BOSS_BODY_HANDLE, 0);
    let mut boss_pose = pose(1, 0);
    boss_pose.id = LOGGED_BOSS;
    follower.hear(2_000, &lead(&[boss_pose]));
    assert_eq!(
        guest_hold(&follower, LOGGED_BOSS, 2_000, true, false),
        GuestHold::Paused
    );
    assert_eq!(
        guest_hold(
            &follower,
            LOGGED_BOSS,
            2_000 + HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS,
            false,
            false
        ),
        GuestHold::NoFreshPose
    );
    follower.note_body(LOGGED_BOSS, LOGGED_BOSS_BODY_HANDLE + 1, 2_000);
    assert_eq!(
        guest_hold(&follower, LOGGED_BOSS, 2_100, false, false),
        GuestHold::NewHere
    );
}
