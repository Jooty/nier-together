use kindred_hook::ping::{PickedTarget, PingCandidate, pick_ping_target};

use crate::enemies::EnemyId;
use crate::partner_hud::{Projected, TagCamera, project_tag};
use crate::pings::PING_ENEMY_CANDIDATES_AT_MOST;

pub fn automata_ping_target(
    camera: &TagCamera,
    screen: [f32; 2],
    player: [f32; 3],
    enemies: &[PingCandidate<EnemyId>],
) -> Option<PickedTarget<EnemyId>> {
    let (_, forward) = camera.ground_axes()?;
    let enemies = &enemies[..enemies.len().min(PING_ENEMY_CANDIDATES_AT_MOST)];
    let on_screen_at = |point: [f32; 3]| match project_tag(camera, point, screen[0], screen[1]) {
        Projected::OnScreen { x, y } => Some([x, y]),
        Projected::EdgeArrow { .. } | Projected::Invalid => None,
    };
    Some(pick_ping_target(
        enemies,
        screen,
        on_screen_at,
        player,
        forward,
    ))
}
