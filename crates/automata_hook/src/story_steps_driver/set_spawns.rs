use std::sync::Mutex;

use automata_game::enemies::EnemyNote;
use automata_game::story_steps::{
    MOST_SET_SPAWN_STARTS_WAITING, SetSpawnFollow, SetSpawnStart, SetStateLook,
};
use automata_game::travel::JumpRole;
use automata_proto::Message;
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::game_calls::GameCalls;
use crate::game_hooks::run_as_ours;
use crate::net::handle;

static OWN_STARTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static FOLLOW: Mutex<Option<SetSpawnFollow>> = Mutex::new(None);

/// Called by the state change detour when this copy's own game moves an enemy set to its spawn delay.
pub fn note_enemy_set_spawn_start(action: u32) {
    if let Ok(mut starts) = OWN_STARTS.try_lock()
        && starts.len() < MOST_SET_SPAWN_STARTS_WAITING
    {
        starts.push(action);
    }
}

/// The host tells its enemy sets' spawn starts and the guest moves its own sets along; run once a
/// frame on the game thread. `active` is false for a copy that does not mirror (solo, no partner,
/// the stage not holding and applying).
pub(super) fn mirror_enemy_set_spawns(calls: &GameCalls, role: JumpRole, active: bool) {
    let own = core::mem::take(
        &mut *OWN_STARTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    let Ok(mut follow_guard) = FOLLOW.lock() else {
        return;
    };
    let follow = follow_guard.get_or_insert_with(SetSpawnFollow::default);
    let Some(net) = handle() else {
        return;
    };
    let heard: Vec<SetSpawnStart> = net
        .take_relayed_from(|message| {
            matches!(message, Message::EnemyNote(EnemyNote::SpawnStart(_)))
        })
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::EnemyNote(EnemyNote::SpawnStart(start)) => Some(start),
            _ => None,
        })
        .collect();
    if !active {
        follow.forget();
        return;
    }
    match role {
        JumpRole::Host => {
            for action in own {
                log_line(&format!(
                    "story steps: enemy set {action:#X} began to spawn here, told to the guest"
                ));
                net.send_relayed(Message::EnemyNote(EnemyNote::SpawnStart(SetSpawnStart {
                    action,
                })));
            }
        }
        JumpRole::Guest => {
            let now_ms = net_clock_ms();
            for start in &heard {
                log_line(&follow.hear(now_ms, start));
            }
            let looks: Vec<SetStateLook> = follow
                .ids_waiting()
                .into_iter()
                .map(|id| calls.look_at_story_action_state(id))
                .collect();
            let step = follow.step(now_ms, &looks);
            for line in &step.logs {
                log_line(line);
            }
            for action in step.start {
                let started = run_as_ours(|| calls.start_enemy_set_spawn(action));
                log_line(&format!(
                    "story steps: enemy set {action:#X} moved to its spawn delay here as the host's did (the game took it: {started})"
                ));
            }
        }
        JumpRole::Solo => {}
    }
}
