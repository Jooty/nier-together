use automata_game::enemies::EnemyId;
use automata_game::partner_hud::TagCamera;
use automata_game::pings::{
    PingInputs, PingNote, automata_ping_target, ping_cannot_be_sent_reason,
    ping_cannot_be_shown_reason,
};
use kindred_hook::ping::{PING_POINT_AHEAD_METRES, PingCandidate};

const SCREEN: [f32; 2] = [1600.0, 900.0];

fn camera_at_the_origin() -> TagCamera {
    let mut view = [0.0_f32; 16];
    view[0] = 1.0;
    view[5] = 1.0;
    view[10] = 1.0;
    view[15] = 1.0;
    let mut projection = [0.0_f32; 16];
    projection[0] = 1.0;
    projection[5] = 2.0;
    projection[10] = -1.0;
    projection[11] = -1.0;
    projection[14] = -0.1;
    TagCamera { view, projection }
}

fn enemy(entry: u32, position: [f32; 3]) -> PingCandidate<EnemyId> {
    PingCandidate {
        id: EnemyId::Placed { layout: 1, entry },
        position,
    }
}

fn inputs() -> PingInputs {
    PingInputs {
        enabled: true,
        connected: true,
        in_play: true,
        paused: false,
        free: true,
        window_focused: true,
        menu_open: false,
    }
}

#[test]
fn an_enemy_at_the_screen_centre_is_the_target() {
    let picked = automata_ping_target(
        &camera_at_the_origin(),
        SCREEN,
        [0.0; 3],
        &[enemy(1, [0.0, 0.0, -10.0]), enemy(2, [3.0, 0.0, -10.0])],
    )
    .unwrap();
    assert_eq!(
        picked.target,
        Some(EnemyId::Placed {
            layout: 1,
            entry: 1
        })
    );
}

#[test]
fn an_enemy_behind_the_camera_is_not_picked_and_the_point_lands_ahead() {
    let picked = automata_ping_target(
        &camera_at_the_origin(),
        SCREEN,
        [5.0, 1.0, 5.0],
        &[enemy(1, [0.0, 0.0, 10.0])],
    )
    .unwrap();
    assert_eq!(picked.target, None);
    assert_eq!(picked.point, [5.0, 1.0, 5.0 - PING_POINT_AHEAD_METRES]);
}

#[test]
fn no_enemy_gives_the_point_ahead_along_the_cameras_ground_forward() {
    let picked = automata_ping_target(&camera_at_the_origin(), SCREEN, [0.0; 3], &[]).unwrap();
    assert_eq!(picked.target, None);
    assert_eq!(picked.point, [0.0, 0.0, -PING_POINT_AHEAD_METRES]);
}

#[test]
fn a_camera_with_no_ground_forward_gives_no_ping() {
    let camera = TagCamera {
        view: [0.0; 16],
        projection: [0.0; 16],
    };
    assert!(automata_ping_target(&camera, SCREEN, [0.0; 3], &[]).is_none());
}

#[test]
fn a_note_needs_a_finite_point_in_range() {
    let note = PingNote {
        phase_id: 3,
        point: [1.0, 2.0, 3.0],
        target: None,
    };
    assert!(note.is_valid());
    assert!(
        !PingNote {
            point: [f32::NAN, 0.0, 0.0],
            ..note
        }
        .is_valid()
    );
    assert!(
        !PingNote {
            point: [0.0, 5.0e8, 0.0],
            ..note
        }
        .is_valid()
    );
}

#[test]
fn a_ping_is_sent_only_while_playing_with_focus_and_no_menu() {
    assert_eq!(ping_cannot_be_sent_reason(&inputs()), None);
    for (changed, reason) in [
        (
            PingInputs {
                enabled: false,
                ..inputs()
            },
            "turned off",
        ),
        (
            PingInputs {
                connected: false,
                ..inputs()
            },
            "no partner linked",
        ),
        (
            PingInputs {
                in_play: false,
                ..inputs()
            },
            "this game is not in play",
        ),
        (
            PingInputs {
                paused: true,
                ..inputs()
            },
            "this game is paused or in a menu",
        ),
        (
            PingInputs {
                free: false,
                ..inputs()
            },
            "a scene holds this player",
        ),
        (
            PingInputs {
                window_focused: false,
                ..inputs()
            },
            "the game window has no focus",
        ),
        (
            PingInputs {
                menu_open: true,
                ..inputs()
            },
            "the mod's menu is open",
        ),
    ] {
        assert_eq!(ping_cannot_be_sent_reason(&changed), Some(reason));
    }
}

#[test]
fn a_ping_is_shown_even_without_focus_but_not_in_a_pause_or_a_scene() {
    let unfocused = PingInputs {
        window_focused: false,
        menu_open: true,
        ..inputs()
    };
    assert_eq!(ping_cannot_be_shown_reason(&unfocused), None);
    assert!(
        ping_cannot_be_shown_reason(&PingInputs {
            paused: true,
            ..inputs()
        })
        .is_some()
    );
    assert!(
        ping_cannot_be_shown_reason(&PingInputs {
            free: false,
            ..inputs()
        })
        .is_some()
    );
}
