use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;
use kindred_hook::ping::{
    PingBoard, PingCandidate, PingRateLimit, PressEdge, WorldPing, ping_slot_colour,
};
use replicant_game::effects::read_actor_position;
use replicant_game::marker::{ProjectionMethod, read_camera_state, read_world_flags};
use replicant_game::pings::{
    PingInputs, ping_cannot_be_sent_reason, ping_cannot_be_shown_reason, ping_ray,
    replicant_ping_target,
};
use replicant_proto::{EnemyId, GameReadiness, Message, WorldPingNote};

use crate::build_gate::VerifiedBuild;
use crate::enemies::{shared_actor_of, shared_enemy_actors};
use crate::game_hooks::{game_window_is_foreground, key_down, keyboard_is_taken_by_overlay};
use crate::memory::InProcessMemory;
use crate::net::{self, NetShared, NetState, NetThread};
use crate::pings::{NAME_OF_THIS_PLAYERS_PINGS, PING_KEY_VIRTUAL_CODE};
use crate::render_camera::frame_for_marker;
use crate::stay_together::CollisionProbe;

const REFERENCE_SCREEN_WIDTH: f32 = 1920.0;
const REFERENCE_SCREEN_HEIGHT: f32 = 1080.0;

static PINGS_ENABLED: AtomicBool = AtomicBool::new(true);
static DISPLAY_SIZE: Mutex<[f32; 2]> =
    Mutex::new([REFERENCE_SCREEN_WIDTH, REFERENCE_SCREEN_HEIGHT]);

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PingView {
    pub name: String,
    pub colour: [f32; 3],
    pub point: [f32; 3],
    pub distance: f32,
    pub alpha: f32,
}

struct PingState {
    board: PingBoard<EnemyId>,
    rate: PingRateLimit,
    key: PressEdge,
    views: Vec<PingView>,
    first_heard_logged: bool,
}

static PING_STATE: Mutex<PingState> = Mutex::new(PingState {
    board: PingBoard::new(),
    rate: PingRateLimit::new(),
    key: PressEdge::new(),
    views: Vec::new(),
    first_heard_logged: false,
});

impl PingState {
    fn hear_pings(&mut self, net: &NetThread, view: &NetShared, now_ms: u64, enabled: bool) {
        let heard = net.take_relayed_from(|message| matches!(message, Message::WorldPing(_)));
        let Some(local) = view.local.as_ref() else {
            return;
        };
        for (sender, message) in heard {
            let Message::WorldPing(note) = message else {
                continue;
            };
            let from_this_game = Some(sender) == view.local_slot;
            let same_place = note.phase == local.phase;
            if !enabled || from_this_game || !same_place || note.validate().is_err() {
                continue;
            }
            if !self.rate.allow(sender, now_ms) {
                continue;
            }
            self.board.add(WorldPing {
                owner: sender,
                point: note.point,
                target: note.target,
                born_ms: now_ms,
            });
            if !std::mem::replace(&mut self.first_heard_logged, true) {
                log_line(&format!(
                    "pings: first ping heard, from slot {sender}, at {:.0},{:.0},{:.0}",
                    note.point[0], note.point[1], note.point[2]
                ));
            }
        }
    }

    fn send_ping(
        &mut self,
        net: &NetThread,
        view: &NetShared,
        build: &VerifiedBuild,
        memory: &InProcessMemory,
        now_ms: u64,
    ) {
        let (Some(local), Some(slot)) = (view.local.as_ref(), view.local_slot) else {
            return;
        };
        let camera = frame_for_marker()
            .map(|(frame, _)| frame.camera)
            .or_else(|| read_camera_state(memory).ok().flatten());
        let Some(camera) = camera else {
            log_line("pings: the game camera is not readable, no ping was sent");
            return;
        };
        if !self.rate.allow(slot, now_ms) {
            return;
        }
        let line_hit = ping_ray(&camera)
            .and_then(|ray| CollisionProbe::new(build).first_hit_between(ray.eye, ray.end()));
        let candidates = shared_enemy_candidates(memory);
        let screen = display_size();
        let Some(picked) = replicant_ping_target(
            &camera,
            ProjectionMethod::ViewProjection,
            screen,
            local.position,
            &candidates,
            line_hit,
        ) else {
            log_line("pings: the camera gives no ray, no ping was sent");
            return;
        };
        let note = WorldPingNote {
            phase: local.phase,
            point: picked.point,
            target: picked.target,
        };
        net.send_relayed(Message::WorldPing(note));
        self.board.add(WorldPing {
            owner: slot,
            point: note.point,
            target: note.target,
            born_ms: now_ms,
        });
        log_line(&format!(
            "pings: sent a ping at {:.0},{:.0},{:.0}, following {}, line query hit: {}",
            note.point[0],
            note.point[1],
            note.point[2],
            note.target.map_or_else(
                || "nothing".to_owned(),
                |id| format!("enemy {}/{}", id.group, id.ordinal)
            ),
            line_hit.is_some()
        ));
    }

    fn views_at(&self, view: &NetShared, now_ms: u64) -> Vec<PingView> {
        let Some(local) = view.local.as_ref() else {
            return Vec::new();
        };
        self.board
            .alive(now_ms)
            .map(|ping| {
                let name = if Some(ping.owner) == view.local_slot {
                    NAME_OF_THIS_PLAYERS_PINGS.to_owned()
                } else {
                    view.player(ping.owner)
                        .map_or_else(|| "Partner".to_owned(), |player| player.name.clone())
                };
                let squared: f32 = ping
                    .point
                    .iter()
                    .zip(local.position)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum();
                PingView {
                    name,
                    colour: ping_slot_colour(ping.owner),
                    point: ping.point,
                    distance: squared.sqrt(),
                    alpha: ping.alpha(now_ms),
                }
            })
            .filter(|view| view.distance.is_finite())
            .collect()
    }
}

pub(crate) fn pings_enabled() -> bool {
    PINGS_ENABLED.load(Ordering::Relaxed)
}

pub(crate) fn set_pings_enabled(enabled: bool) {
    PINGS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub(crate) fn note_display_size(size: [f32; 2]) {
    if size[0] > 0.0 && size[1] > 0.0 {
        *DISPLAY_SIZE.lock().unwrap_or_else(PoisonError::into_inner) = size;
    }
}

pub(crate) fn ping_views() -> Vec<PingView> {
    state().views.clone()
}

/// Game thread, once a frame: hears the others' pings, sends this player's, and works out where
/// each live ping is to be drawn.
pub(crate) fn tick_pings(build: &VerifiedBuild) {
    let pressed = state().key.pressed_now(key_down(PING_KEY_VIRTUAL_CODE));
    let Some(net) = net::handle() else {
        return;
    };
    let view = net.view();
    let memory = InProcessMemory::new(build);
    let inputs = ping_inputs(&view, &memory);
    let now_ms = net_clock_ms();
    let mut state = state();
    state.board.expire(now_ms);
    state.hear_pings(net, &view, now_ms, inputs.enabled);
    if pressed && ping_cannot_be_sent_reason(&inputs).is_none() {
        state.send_ping(net, &view, build, &memory, now_ms);
    }
    state
        .board
        .follow_targets(|id| position_of_shared_enemy(&memory, id));
    state.views = if ping_cannot_be_shown_reason(&inputs).is_none() {
        state.views_at(&view, now_ms)
    } else {
        Vec::new()
    };
}

fn state() -> MutexGuard<'static, PingState> {
    PING_STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ping_inputs(view: &NetShared, memory: &InProcessMemory) -> PingInputs {
    let flags = read_world_flags(memory).ok();
    PingInputs {
        enabled: pings_enabled(),
        connected: view.state == NetState::Connected,
        in_play: view.local.is_some()
            && view.effective_local_readiness() == GameReadiness::InPlay
            && flags.is_some(),
        event_scene: flags.is_some_and(|flags| flags.event_scene),
        world_frozen: flags.is_some_and(|flags| flags.world_frozen()),
        menu_open: flags.is_some_and(|flags| flags.main_menu_open || flags.talk_window_open),
        window_focused: game_window_is_foreground(),
        overlay_has_keyboard: keyboard_is_taken_by_overlay(),
    }
}

fn shared_enemy_candidates(memory: &InProcessMemory) -> Vec<PingCandidate<EnemyId>> {
    shared_enemy_actors()
        .actors
        .into_iter()
        .filter(|(_, id)| !id.is_companion())
        .filter_map(|(actor, id)| {
            Some(PingCandidate {
                id,
                position: read_actor_position(memory, actor).ok()?,
            })
        })
        .collect()
}

fn position_of_shared_enemy(memory: &InProcessMemory, id: EnemyId) -> Option<[f32; 3]> {
    read_actor_position(memory, shared_actor_of(id)?).ok()
}

fn display_size() -> [f32; 2] {
    *DISPLAY_SIZE.lock().unwrap_or_else(PoisonError::into_inner)
}
