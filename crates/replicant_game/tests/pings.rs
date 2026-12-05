use kindred_hook::ping::{PING_POINT_AHEAD_METRES, PingCandidate};
use replicant_game::marker::{CameraState, ProjectionMethod};
use replicant_game::offsets::{
    COLLISION_HIT_BUFFER_BYTES, COLLISION_HIT_FLAG_OFFSET, COLLISION_HIT_POINT_OFFSET,
};
use replicant_game::pings::{
    PING_LINE_QUERY_REACH_UNITS, PingInputs, ping_cannot_be_sent_reason,
    ping_cannot_be_shown_reason, ping_hit_point, ping_ray, replicant_ping_target,
};
use replicant_proto::EnemyId;

const SCREEN: [f32; 2] = [1920.0, 1080.0];
const FOV: f32 = core::f32::consts::FRAC_PI_4;
const ASPECT: f32 = 16.0 / 9.0;

const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn camera_looking_down_plus_z() -> CameraState {
    let tan_half = (FOV * 0.5).tan();
    let mut view_projection = [0.0_f32; 16];
    view_projection[0] = -1.0 / (tan_half * ASPECT);
    view_projection[5] = 1.0 / tan_half;
    view_projection[14] = 1.0;
    CameraState {
        world_matrix: IDENTITY,
        view_projection,
        vertical_fov: FOV,
        aspect: ASPECT,
        near: 0.05,
        far: 2500.0,
        active_index: 0,
    }
}

fn enemy(ordinal: u16, position: [f32; 3]) -> PingCandidate<EnemyId> {
    PingCandidate {
        id: EnemyId { group: 1, ordinal },
        position,
    }
}

fn inputs() -> PingInputs {
    PingInputs {
        enabled: true,
        connected: true,
        in_play: true,
        event_scene: false,
        world_frozen: false,
        menu_open: false,
        window_focused: true,
        overlay_has_keyboard: false,
    }
}

fn hit_buffer(flag: u8, point: [f32; 3]) -> Vec<u8> {
    let mut buffer = vec![0_u8; COLLISION_HIT_BUFFER_BYTES];
    buffer[COLLISION_HIT_FLAG_OFFSET] = flag;
    for (lane, axis) in point.iter().enumerate() {
        let at = COLLISION_HIT_POINT_OFFSET + lane * 4;
        buffer[at..at + 4].copy_from_slice(&axis.to_le_bytes());
    }
    buffer
}

#[test]
fn the_ray_starts_at_the_eye_and_runs_along_the_depth_direction() {
    let mut camera = camera_looking_down_plus_z();
    camera.world_matrix[3] = 5.0;
    camera.world_matrix[7] = 2.0;
    camera.world_matrix[11] = -4.0;
    camera.view_projection[15] = 4.0;
    let ray = ping_ray(&camera).expect("an eye on the depth plane gives a ray");
    assert_eq!(ray.eye, [5.0, 2.0, -4.0]);
    assert_eq!(ray.direction, [0.0, 0.0, 1.0]);
    assert_eq!(ray.end(), [5.0, 2.0, -4.0 + PING_LINE_QUERY_REACH_UNITS]);
    assert_eq!(ray.ground_forward(), Some([0.0, 1.0]));
}

#[test]
fn an_eye_that_is_not_on_the_depth_plane_gives_no_ray() {
    let mut camera = camera_looking_down_plus_z();
    camera.world_matrix[11] = 30.0;
    assert!(ping_ray(&camera).is_none());
}

#[test]
fn a_flat_or_unreadable_matrix_gives_no_ray() {
    let mut camera = camera_looking_down_plus_z();
    camera.view_projection[14] = 0.0;
    assert!(ping_ray(&camera).is_none());
    camera.view_projection[14] = f32::NAN;
    assert!(ping_ray(&camera).is_none());
}

#[test]
fn a_hit_record_gives_its_point_and_a_miss_gives_none() {
    assert_eq!(
        ping_hit_point(&hit_buffer(1, [1.5, -2.0, 30.0])),
        Some([1.5, -2.0, 30.0])
    );
    assert_eq!(ping_hit_point(&hit_buffer(0, [1.5, -2.0, 30.0])), None);
    assert_eq!(ping_hit_point(&hit_buffer(1, [f32::NAN, 0.0, 0.0])), None);
    assert_eq!(ping_hit_point(&[1, 2, 3]), None);
}

#[test]
fn an_enemy_near_the_centre_beats_the_line_hit() {
    let picked = replicant_ping_target(
        &camera_looking_down_plus_z(),
        ProjectionMethod::ViewProjection,
        SCREEN,
        [0.0; 3],
        &[enemy(3, [0.0, 0.0, 20.0])],
        Some([0.0, 0.0, 55.0]),
    )
    .unwrap();
    assert_eq!(
        picked.target,
        Some(EnemyId {
            group: 1,
            ordinal: 3
        })
    );
}

#[test]
fn with_no_enemy_in_reach_the_line_hit_is_the_point() {
    let picked = replicant_ping_target(
        &camera_looking_down_plus_z(),
        ProjectionMethod::ViewProjection,
        SCREEN,
        [0.0; 3],
        &[enemy(3, [0.0, 0.0, -20.0])],
        Some([1.0, 0.0, 40.0]),
    )
    .unwrap();
    assert_eq!(picked.target, None);
    assert_eq!(picked.point, [1.0, 0.0, 40.0]);
}

#[test]
fn with_no_enemy_and_no_hit_the_point_lands_ahead_of_the_player() {
    let picked = replicant_ping_target(
        &camera_looking_down_plus_z(),
        ProjectionMethod::ViewProjection,
        SCREEN,
        [2.0, 1.0, 3.0],
        &[],
        None,
    )
    .unwrap();
    assert_eq!(picked.target, None);
    assert_eq!(picked.point, [2.0, 1.0, 3.0 + PING_POINT_AHEAD_METRES]);
}

#[test]
fn a_camera_with_no_ray_gives_no_ping() {
    let mut camera = camera_looking_down_plus_z();
    camera.view_projection[14] = 0.0;
    assert!(
        replicant_ping_target(
            &camera,
            ProjectionMethod::ViewProjection,
            SCREEN,
            [0.0; 3],
            &[],
            None,
        )
        .is_none()
    );
}

#[test]
fn a_ping_is_sent_only_while_playing_with_focus_and_no_menu() {
    assert_eq!(ping_cannot_be_sent_reason(&inputs()), None);
    let cases = [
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
                event_scene: true,
                ..inputs()
            },
            "a cutscene is playing",
        ),
        (
            PingInputs {
                world_frozen: true,
                ..inputs()
            },
            "the world is frozen",
        ),
        (
            PingInputs {
                menu_open: true,
                ..inputs()
            },
            "a menu is open",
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
                overlay_has_keyboard: true,
                ..inputs()
            },
            "the mod's menu has the keyboard",
        ),
    ];
    for (changed, reason) in cases {
        assert_eq!(ping_cannot_be_sent_reason(&changed), Some(reason));
    }
}

#[test]
fn a_ping_is_shown_without_focus_but_not_in_a_cutscene_or_menu() {
    let unfocused = PingInputs {
        window_focused: false,
        overlay_has_keyboard: true,
        ..inputs()
    };
    assert_eq!(ping_cannot_be_shown_reason(&unfocused), None);
    assert!(
        ping_cannot_be_shown_reason(&PingInputs {
            event_scene: true,
            ..inputs()
        })
        .is_some()
    );
    assert!(
        ping_cannot_be_shown_reason(&PingInputs {
            menu_open: true,
            ..inputs()
        })
        .is_some()
    );
}
