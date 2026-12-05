use replicant_game::scene_follow::{
    FollowStep, InjectedCallbacks, RecentCallbacks, SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS,
    SCENE_FOLLOW_DUPLICATE_WINDOW_MS, SCENE_FOLLOW_GIVE_UP_MS, SCENE_FOLLOW_GRACE_MS,
    SCENE_FOLLOW_LOOKBACK_MS, SceneFollowWatch, scene_start_of_cut,
};
use replicant_game::ui_scenes::PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START;

const SCENE_CALLBACK: &str = "EID_0050_a0030g_End";

fn watch_with_pending(now_ms: u64) -> SceneFollowWatch {
    let mut watch = SceneFollowWatch::new();
    watch.receive(vec![SCENE_CALLBACK.to_owned()], now_ms);
    watch
}

#[test]
fn only_event_callbacks_inside_the_lookback_are_sent() {
    let mut recent = RecentCallbacks::new();
    recent.note("Impact_Effect_01", 900);
    recent.note("EID_0050_a0020_End", 1_000);
    recent.note(SCENE_CALLBACK, 5_000);
    assert_eq!(recent.names_before_scene(5_500), vec![SCENE_CALLBACK]);
    assert!(
        recent
            .names_before_scene(5_000 + SCENE_FOLLOW_LOOKBACK_MS + 1)
            .is_empty()
    );
}

#[test]
fn a_guest_that_enters_its_own_scene_in_time_is_not_forced() {
    let mut watch = watch_with_pending(10_000);
    assert_eq!(
        watch.step(false, false, false, false, 10_500),
        FollowStep::Wait
    );
    assert_eq!(
        watch.step(true, false, false, false, 11_000),
        FollowStep::Followed { waited_ms: 1_000 }
    );
    assert!(!watch.has_pending());
}

#[test]
fn a_scene_the_guest_entered_just_before_the_message_counts() {
    let mut watch = SceneFollowWatch::new();
    watch.step(false, false, false, false, 9_000);
    watch.step(true, false, false, false, 9_500);
    watch.receive(vec![SCENE_CALLBACK.to_owned()], 10_000);
    assert_eq!(
        watch.step(true, false, false, false, 10_100),
        FollowStep::Followed { waited_ms: 100 }
    );
}

#[test]
fn a_guest_that_never_enters_gets_the_callback_once_after_the_grace() {
    let mut watch = watch_with_pending(0);
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS - 1),
        FollowStep::Wait
    );
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS),
        FollowStep::Inject {
            waited_ms: SCENE_FOLLOW_GRACE_MS,
            callbacks: vec![SCENE_CALLBACK.to_owned()],
        }
    );
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS + 100),
        FollowStep::Wait
    );
}

#[test]
fn an_open_prompt_is_closed_before_the_callback_is_injected() {
    let mut watch = watch_with_pending(0);
    assert_eq!(
        watch.step(false, true, false, false, SCENE_FOLLOW_GRACE_MS),
        FollowStep::CloseDialog {
            waited_ms: SCENE_FOLLOW_GRACE_MS
        }
    );
    assert_eq!(
        watch.step(false, true, false, false, SCENE_FOLLOW_GRACE_MS + 100),
        FollowStep::Wait
    );
    let settled = SCENE_FOLLOW_GRACE_MS + SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS;
    assert!(matches!(
        watch.step(false, true, false, false, settled),
        FollowStep::Inject { .. }
    ));
}

#[test]
fn a_follow_that_never_lands_gives_up() {
    let mut watch = watch_with_pending(0);
    assert!(matches!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS),
        FollowStep::Inject { .. }
    ));
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GIVE_UP_MS),
        FollowStep::GaveUp {
            waited_ms: SCENE_FOLLOW_GIVE_UP_MS
        }
    );
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GIVE_UP_MS + 1),
        FollowStep::Idle
    );
}

#[test]
fn the_injected_callback_runs_once_and_a_late_natural_fire_is_dropped() {
    let mut injected = InjectedCallbacks::new();
    injected.add(SCENE_CALLBACK, 1_000);
    assert!(!injected.is_duplicate("Other_Callback", 1_100));
    assert!(!injected.is_duplicate(SCENE_CALLBACK, 1_200));
    assert!(injected.is_duplicate(SCENE_CALLBACK, 5_000));
    assert!(!injected.is_duplicate(SCENE_CALLBACK, 1_000 + SCENE_FOLLOW_DUPLICATE_WINDOW_MS + 1));
}

#[test]
fn an_open_pause_menu_is_closed_at_once_without_the_grace() {
    let mut watch = watch_with_pending(0);
    assert_eq!(
        watch.step(false, false, true, false, 10),
        FollowStep::ClosePauseMenu { waited_ms: 10 }
    );
    assert_eq!(watch.step(false, false, false, false, 20), FollowStep::Wait);
    let settled = 10 + SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS;
    assert!(matches!(
        watch.step(false, false, false, false, settled),
        FollowStep::Inject { .. }
    ));
}

#[test]
fn a_pause_menu_that_stays_open_is_closed_only_twice_per_scene_start() {
    let mut watch = watch_with_pending(0);
    let mut closes = 0_u8;
    for tick in 0..20 {
        let now = tick * SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS;
        if matches!(
            watch.step(false, false, true, false, now),
            FollowStep::ClosePauseMenu { .. }
        ) {
            closes += 1;
        }
    }
    assert_eq!(closes, PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START);
}

#[test]
fn the_close_cap_is_lifted_while_the_host_is_still_in_the_scene() {
    let mut watch = watch_with_pending(0);
    watch.set_host_in_scene(true);
    let mut closes = 0_u8;
    for tick in 0..20 {
        let now = tick * SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS;
        if matches!(
            watch.step(false, false, true, false, now),
            FollowStep::ClosePauseMenu { .. }
        ) {
            closes += 1;
        }
    }
    assert!(closes > PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START);
}

#[test]
fn an_announcement_with_no_names_never_injects_but_still_closes_the_pause_menu() {
    let mut watch = SceneFollowWatch::new();
    watch.receive(Vec::new(), 0);
    assert!(watch.has_pending());
    assert_eq!(
        watch.step(false, false, true, false, 10),
        FollowStep::ClosePauseMenu { waited_ms: 10 }
    );
    for now in (1_000..SCENE_FOLLOW_GIVE_UP_MS).step_by(500) {
        assert!(!matches!(
            watch.step(false, false, false, false, now),
            FollowStep::Inject { .. }
        ));
    }
    assert!(matches!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GIVE_UP_MS),
        FollowStep::GaveUp { .. }
    ));
}

#[test]
fn an_announcement_with_no_names_closes_a_third_time_while_the_host_is_in_the_scene() {
    let mut watch = SceneFollowWatch::new();
    watch.receive(Vec::new(), 0);
    watch.set_host_in_scene(true);
    let mut closes = 0_u8;
    for tick in 0..20 {
        let now = tick * SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS;
        let step = watch.step(false, false, true, false, now);
        assert!(!matches!(step, FollowStep::Inject { .. }));
        if matches!(step, FollowStep::ClosePauseMenu { .. }) {
            closes += 1;
        }
    }
    assert!(closes > PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START);
}

const ENTRANCE_START: &str = "EID_1410_a0060_Start";
const ENTRANCE_FOLLOW_RECEIVED_MS: u64 = 51_374_973;
const ENTRANCE_END_DROPPED_MS: u64 = 51_374_974;

fn entrance_watch() -> SceneFollowWatch {
    let mut watch = SceneFollowWatch::new();
    watch.receive(vec![ENTRANCE_START.to_owned()], ENTRANCE_FOLLOW_RECEIVED_MS);
    watch
}

#[test]
fn a_follow_that_loaded_the_hosts_cut_starts_again_as_soon_as_its_copy_ended_unplayed() {
    let mut watch = entrance_watch();
    watch.note_cut_load_queued();
    watch.note_start_ended_unplayed(ENTRANCE_END_DROPPED_MS);
    assert_eq!(
        watch.step(false, false, false, false, ENTRANCE_FOLLOW_RECEIVED_MS + 17),
        FollowStep::Restart {
            waited_ms: 17,
            callbacks: vec![ENTRANCE_START.to_owned()]
        }
    );
    assert_eq!(
        watch.step(
            false,
            false,
            false,
            false,
            ENTRANCE_FOLLOW_RECEIVED_MS + 1_000
        ),
        FollowStep::Wait
    );
    assert_eq!(
        watch.step(
            true,
            false,
            false,
            false,
            ENTRANCE_FOLLOW_RECEIVED_MS + 1_500
        ),
        FollowStep::Followed { waited_ms: 1_500 }
    );
}

#[test]
fn an_unplayed_copy_that_ended_just_before_the_hosts_follow_arrived_still_restarts() {
    let mut watch = SceneFollowWatch::new();
    watch.note_start_ended_unplayed(ENTRANCE_FOLLOW_RECEIVED_MS - 5);
    watch.receive(vec![ENTRANCE_START.to_owned()], ENTRANCE_FOLLOW_RECEIVED_MS);
    watch.note_cut_load_queued();
    assert!(matches!(
        watch.step(false, false, false, false, ENTRANCE_FOLLOW_RECEIVED_MS + 16),
        FollowStep::Restart { .. }
    ));
}

#[test]
fn without_a_cut_load_an_unplayed_copy_waits_for_the_grace_as_before() {
    let mut watch = entrance_watch();
    watch.note_start_ended_unplayed(ENTRANCE_END_DROPPED_MS);
    assert_eq!(
        watch.step(false, false, false, false, ENTRANCE_FOLLOW_RECEIVED_MS + 17),
        FollowStep::Wait
    );
    assert!(matches!(
        watch.step(
            false,
            false,
            false,
            false,
            ENTRANCE_FOLLOW_RECEIVED_MS + SCENE_FOLLOW_GRACE_MS
        ),
        FollowStep::Inject { .. }
    ));
}

#[test]
fn a_cut_load_alone_does_not_start_the_scene_before_the_grace() {
    let mut watch = entrance_watch();
    watch.note_cut_load_queued();
    assert_eq!(
        watch.step(false, false, false, false, ENTRANCE_FOLLOW_RECEIVED_MS + 17),
        FollowStep::Wait
    );
}

#[test]
fn a_pending_follow_is_dropped_when_the_host_scene_ends_before_the_guest_enters() {
    let mut watch = watch_with_pending(15_597);
    watch.set_host_in_scene(true);
    assert_eq!(
        watch.step(false, false, false, false, 15_630),
        FollowStep::Wait
    );
    watch.set_host_in_scene(false);
    assert_eq!(
        watch.step(false, false, false, false, 17_598),
        FollowStep::HostSceneEnded { waited_ms: 2_001 }
    );
    assert!(!watch.has_pending());
    assert_eq!(
        watch.step(false, false, false, false, 18_598),
        FollowStep::Idle
    );
}

#[test]
fn l51_replay_never_injects_after_the_host_left_the_scene() {
    let mut watch = watch_with_pending(15_597);
    let mut injected = false;
    for now in (15_600..19_000).step_by(50) {
        watch.set_host_in_scene((15_630..17_598).contains(&now));
        injected |= matches!(
            watch.step(false, false, false, false, now),
            FollowStep::Inject { .. }
        );
    }
    assert!(!injected);
}

#[test]
fn a_host_that_never_showed_in_a_scene_does_not_drop_the_follow() {
    let mut watch = watch_with_pending(1_000);
    watch.set_host_in_scene(false);
    assert_eq!(
        watch.step(false, false, false, false, 1_500),
        FollowStep::Wait
    );
    assert!(matches!(
        watch.step(false, false, false, false, 1_000 + SCENE_FOLLOW_GRACE_MS),
        FollowStep::Inject { .. }
    ));
}

#[test]
fn an_injected_follow_is_not_dropped_by_the_host_leaving() {
    let mut watch = watch_with_pending(1_000);
    watch.set_host_in_scene(true);
    assert!(matches!(
        watch.step(false, false, false, false, 1_000 + SCENE_FOLLOW_GRACE_MS),
        FollowStep::Inject { .. }
    ));
    watch.set_host_in_scene(false);
    assert_eq!(
        watch.step(false, false, false, false, 4_100),
        FollowStep::Wait
    );
}

const CUT_EVENT: &str = "EID_1100_a0075";
const CUT_SCENE_START: &str = "EID_1100_a0075_01_Start";
const CUT_LOADED_AFTER_MS: u64 = 300;

fn watch_for_a_scene_with_no_callback(now_ms: u64) -> SceneFollowWatch {
    let mut watch = SceneFollowWatch::new();
    watch.receive(Vec::new(), now_ms);
    watch.note_cut_scene(CUT_EVENT.to_owned(), CUT_SCENE_START.to_owned());
    watch.note_cut_load_queued();
    watch
}

#[test]
fn a_scene_with_no_callback_and_no_cut_scene_waits_until_it_gives_up() {
    let mut watch = SceneFollowWatch::new();
    watch.receive(Vec::new(), 0);
    watch.set_cut_loaded_here(true);
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS),
        FollowStep::Wait
    );
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GIVE_UP_MS),
        FollowStep::GaveUp {
            waited_ms: SCENE_FOLLOW_GIVE_UP_MS
        }
    );
}

#[test]
fn a_scene_with_no_callback_starts_once_the_cut_is_loaded_after_the_grace() {
    let mut watch = watch_for_a_scene_with_no_callback(0);
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS - 1),
        FollowStep::Wait
    );
    assert_eq!(
        watch.step(false, false, false, false, SCENE_FOLLOW_GRACE_MS),
        FollowStep::Wait,
        "the cut is not loaded here yet"
    );
    watch.set_cut_loaded_here(true);
    assert_eq!(
        watch.step(
            false,
            false,
            false,
            false,
            SCENE_FOLLOW_GRACE_MS + CUT_LOADED_AFTER_MS
        ),
        FollowStep::StartLoadedCut {
            waited_ms: SCENE_FOLLOW_GRACE_MS + CUT_LOADED_AFTER_MS,
            start: CUT_SCENE_START.to_owned(),
        }
    );
    assert_eq!(
        watch.step(
            false,
            false,
            false,
            false,
            SCENE_FOLLOW_GRACE_MS + 2 * CUT_LOADED_AFTER_MS
        ),
        FollowStep::Wait,
        "the start runs once"
    );
}

#[test]
fn a_scene_with_no_callback_that_the_guest_enters_itself_is_not_started() {
    let mut watch = watch_for_a_scene_with_no_callback(0);
    watch.set_cut_loaded_here(true);
    assert_eq!(
        watch.step(true, false, false, false, 1_000),
        FollowStep::Followed { waited_ms: 1_000 }
    );
}

#[test]
fn the_pending_cut_event_is_the_cut_the_start_belongs_to() {
    let watch = watch_for_a_scene_with_no_callback(0);
    assert_eq!(watch.pending_cut_event(), Some(CUT_EVENT));
}

#[test]
fn a_cut_names_its_scene_start_from_the_fight_windows() {
    assert_eq!(scene_start_of_cut(CUT_EVENT), Some(CUT_SCENE_START));
    assert_eq!(scene_start_of_cut("EID_9999_a9999"), None);
    assert_eq!(scene_start_of_cut("EID_1100_a007"), None);
}

#[test]
fn inside_a_host_led_stretch_the_follow_starts_at_once() {
    let mut watch = watch_with_pending(10_000);
    assert_eq!(
        watch.step(false, false, false, true, 10_050),
        FollowStep::Inject {
            waited_ms: 50,
            callbacks: vec![SCENE_CALLBACK.to_owned()],
        }
    );
}

#[test]
fn a_cut_only_start_inside_a_stretch_keeps_the_grace() {
    let mut watch = watch_for_a_scene_with_no_callback(10_000);
    assert_eq!(
        watch.step(false, false, false, true, 10_050),
        FollowStep::Wait
    );
    watch.set_cut_loaded_here(true);
    assert_eq!(
        watch.step(false, false, false, true, 10_000 + SCENE_FOLLOW_GRACE_MS),
        FollowStep::StartLoadedCut {
            waited_ms: SCENE_FOLLOW_GRACE_MS,
            start: CUT_SCENE_START.to_owned(),
        }
    );
}

#[test]
fn outside_a_stretch_the_follow_still_waits_out_the_grace() {
    let mut watch = watch_with_pending(10_000);
    assert_eq!(
        watch.step(false, false, false, false, 10_050),
        FollowStep::Wait
    );
}
