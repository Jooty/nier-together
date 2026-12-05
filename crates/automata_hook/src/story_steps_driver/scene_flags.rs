use std::sync::{LazyLock, Mutex, PoisonError};

use automata_game::scene_flags::{SceneFlagsMachine, SceneFlagsReadings};
use automata_game::travel::JumpRole;
use automata_proto::Message;
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::game_calls::GameCalls;
use crate::game_hooks::{run_as_ours, story_gate_is_armed};
use crate::net::{handle, local_story_place};
use crate::start_driver::link_reading;

static MACHINE: LazyLock<Mutex<SceneFlagsMachine>> =
    LazyLock::new(|| Mutex::new(SceneFlagsMachine::default()));

pub(super) fn copy_scene_flags(calls: &GameCalls) {
    let Some(net) = handle() else {
        return;
    };
    let heard: Vec<_> = net
        .take_relayed_from(|message| matches!(message, Message::SceneFlags(_)))
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::SceneFlags(part) => Some(part),
            _ => None,
        })
        .collect();
    let link = link_reading();
    let now_ms = net_clock_ms();
    let acting =
        story_gate_is_armed() && link.partner_present && local_story_place().name_is_valid();
    let readings = SceneFlagsReadings {
        now_ms,
        role: link.role,
        partner_present: acting,
        heard,
    };
    let role = if acting { link.role } else { JumpRole::Solo };
    let step = {
        let mut machine = MACHINE.lock().unwrap_or_else(PoisonError::into_inner);
        let local_names = machine
            .wants_local_names(now_ms, role)
            .then(|| calls.scene_flag_names());
        machine.step(&readings, local_names.as_deref())
    };
    for line in &step.logs {
        log_line(line);
    }
    for part in step.sends {
        net.send_relayed(Message::SceneFlags(part));
    }
    run_as_ours(|| {
        for name in &step.set {
            calls.set_scene_flag(name);
        }
        for name in &step.clear {
            calls.clear_scene_flag(name);
        }
    });
}
