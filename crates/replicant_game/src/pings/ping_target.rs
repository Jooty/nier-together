use kindred_hook::ping::{PickedTarget, PingCandidate, pick_ping_target};
use replicant_proto::EnemyId;

use crate::marker::{CameraState, Projected, ProjectionMethod, project};
use crate::pings::{PING_ENEMY_CANDIDATES_AT_MOST, ping_ray};

pub fn replicant_ping_target(
    camera: &CameraState,
    method: ProjectionMethod,
    screen: [f32; 2],
    player: [f32; 3],
    enemies: &[PingCandidate<EnemyId>],
    line_hit: Option<[f32; 3]>,
) -> Option<PickedTarget<EnemyId>> {
    let forward = ping_ray(camera)?.ground_forward()?;
    let enemies = &enemies[..enemies.len().min(PING_ENEMY_CANDIDATES_AT_MOST)];
    let on_screen_at = |point: [f32; 3]| match project(camera, method, point, screen[0], screen[1])
    {
        Projected::OnScreen { x, y } => Some([x, y]),
        Projected::EdgeArrow { .. } | Projected::Invalid => None,
    };
    let picked = pick_ping_target(enemies, screen, on_screen_at, player, forward);
    Some(match (picked.target, line_hit) {
        (None, Some(point)) => PickedTarget {
            point,
            target: None,
        },
        _ => picked,
    })
}
