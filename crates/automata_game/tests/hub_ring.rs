use core::f32::consts::PI;

use automata_game::address::{SCROLL_MOVE_MANAGER_UPDATE_FUNCTION, SCROLL_MOVE_MANAGER_VFTABLE};
use automata_game::exe::ExeVariant;
use automata_game::hub_ring::{
    HUB_RING_TURN_LINE_INTERVAL_MS, HubRing, HubRingWatch,
    SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START,
};

const PIVOT: [f32; 3] = [100.0, -20.0, 300.0];

fn matrix_from_rows(rows: [[f32; 3]; 3], translation: [f32; 3]) -> [f32; 16] {
    let mut matrix = [0.0; 16];
    for (index, row) in rows.iter().enumerate() {
        matrix[index * 4..index * 4 + 3].copy_from_slice(row);
    }
    matrix[12..15].copy_from_slice(&translation);
    matrix[15] = 1.0;
    matrix
}

fn ring_turned_about_up(angle: f32, euler: [f32; 3]) -> HubRing {
    let (sin, cos) = angle.sin_cos();
    let rows = [[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]];
    HubRing::from_object(7, matrix_from_rows(rows, PIVOT), PIVOT, euler)
        .expect("a turn about the up axis through the pivot is a ring")
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3)
}

#[test]
fn an_unturned_ring_leaves_positions_and_facings_alone() {
    let ring = ring_turned_about_up(0.0, [0.0; 3]);
    let point = [110.0, -19.0, 280.0];
    assert!(close(ring.unturned_position(point), point));
    assert!(close(ring.turned_position(point), point));
    assert!((ring.unturned_facing(1.25) - 1.25).abs() < 1.0e-6);
}

#[test]
fn turning_back_what_was_unturned_gives_the_same_point() {
    let ring = ring_turned_about_up(0.7, [0.0, 0.7, 0.0]);
    let point = [123.0, -18.5, 271.0];
    assert!(close(
        ring.turned_position(ring.unturned_position(point)),
        point
    ));
    let facing = -2.9;
    assert!((ring.turned_facing(ring.unturned_facing(facing)) - facing).abs() < 1.0e-5);
}

#[test]
fn the_same_corridor_spot_lands_on_the_same_spot_of_each_copys_ring() {
    let host = ring_turned_about_up(0.4, [0.0, 0.4, 0.0]);
    let guest = ring_turned_about_up(-1.1, [0.0, -1.1, 0.0]);
    let corridor_spot = [PIVOT[0] + 30.0, PIVOT[1], PIVOT[2] - 5.0];
    let on_the_host = host.turned_position(corridor_spot);
    let on_the_wire = host.unturned_position(on_the_host);
    assert!(close(
        guest.turned_position(on_the_wire),
        guest.turned_position(corridor_spot)
    ));
}

#[test]
fn the_distance_to_the_pivot_never_changes_with_the_turn() {
    let ring = ring_turned_about_up(2.3, [0.0, 2.3, 0.0]);
    let point = [140.0, -10.0, 260.0];
    let distance = |at: [f32; 3]| {
        at.iter()
            .zip(PIVOT)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            .sqrt()
    };
    assert!((distance(ring.unturned_position(point)) - distance(point)).abs() < 1.0e-3);
}

#[test]
fn a_scaled_ring_still_turns_without_scaling_positions() {
    let (sin, cos) = 0.5_f32.sin_cos();
    let scale = 3.0;
    let rows = [
        [cos * scale, 0.0, -sin * scale],
        [0.0, scale, 0.0],
        [sin * scale, 0.0, cos * scale],
    ];
    let ring = HubRing::from_object(7, matrix_from_rows(rows, PIVOT), PIVOT, [0.0, 0.5, 0.0])
        .expect("an evenly scaled turn is a ring");
    let point = [130.0, -20.0, 300.0];
    assert!(close(
        ring.turned_position(ring.unturned_position(point)),
        point
    ));
}

#[test]
fn a_matrix_that_is_not_a_turn_about_the_position_is_no_ring() {
    let skewed = [[1.0, 0.5, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    assert!(HubRing::from_object(7, matrix_from_rows(skewed, PIVOT), PIVOT, [0.0; 3]).is_none());
    let stretched = [[2.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    assert!(HubRing::from_object(7, matrix_from_rows(stretched, PIVOT), PIVOT, [0.0; 3]).is_none());
    let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let elsewhere = [PIVOT[0] + 10.0, PIVOT[1], PIVOT[2]];
    assert!(
        HubRing::from_object(7, matrix_from_rows(identity, elsewhere), PIVOT, [0.0; 3]).is_none()
    );
    let mut not_finite = matrix_from_rows(identity, PIVOT);
    not_finite[5] = f32::NAN;
    assert!(HubRing::from_object(7, not_finite, PIVOT, [0.0; 3]).is_none());
}

#[test]
fn a_yaw_past_a_quarter_turn_is_read_through_the_mirrored_euler() {
    assert!((ring_turned_about_up(0.5, [0.0, 0.5, 0.0]).yaw() - 0.5).abs() < 1.0e-6);
    let past_a_quarter = 2.0;
    let mirrored = [PI, PI - past_a_quarter, -PI];
    assert!((ring_turned_about_up(past_a_quarter, mirrored).yaw() - past_a_quarter).abs() < 1.0e-5);
}

#[test]
fn the_watch_logs_a_ring_when_it_appears_turns_and_goes() {
    let mut watch = HubRingWatch::new();
    assert_eq!(watch.observe(0, None), None);
    let ring = ring_turned_about_up(0.0, [0.0; 3]);
    let seen = watch
        .observe(1_000, Some(&ring))
        .expect("a new ring earns a line");
    assert!(seen.contains("is seen"));
    assert_eq!(watch.observe(1_016, Some(&ring)), None);
    let turned = ring_turned_about_up(0.3, [0.0, 0.3, 0.0]);
    assert_eq!(watch.observe(1_032, Some(&turned)), None);
    let later = 1_000 + HUB_RING_TURN_LINE_INTERVAL_MS;
    let line = watch
        .observe(later, Some(&turned))
        .expect("a turn earns a line");
    assert!(line.contains("turned"));
    assert_eq!(watch.observe(later + 16, Some(&turned)), None);
    let gone = watch
        .observe(later + 32, None)
        .expect("a gone ring earns a line");
    assert!(gone.contains("is gone"));
    assert_eq!(watch.observe(later + 48, None), None);
}

#[test]
fn the_scroll_move_manager_update_sits_in_slot_two_of_its_vftable_on_both_exes() {
    assert_eq!(
        SCROLL_MOVE_MANAGER_UPDATE_FUNCTION.rva(ExeVariant::Main),
        0x83_BF80
    );
    assert_eq!(
        SCROLL_MOVE_MANAGER_UPDATE_FUNCTION.rva(ExeVariant::Compat),
        0x83_38D0
    );
    assert_eq!(SCROLL_MOVE_MANAGER_VFTABLE.rva(ExeVariant::Main), 0xCE_5638);
    assert_eq!(
        SCROLL_MOVE_MANAGER_VFTABLE.rva(ExeVariant::Compat),
        0xCD_B620
    );
    assert!(SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START.len() >= 5);
}
