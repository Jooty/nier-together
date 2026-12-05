use std::sync::{Mutex, PoisonError};

use automata_game::enemies::EnemyId;
use automata_game::partner_hud::{
    HUD_REFERENCE_SCREEN_HEIGHT, HUD_REFERENCE_SCREEN_WIDTH, shown_name,
};
use automata_game::pings::{
    PingInputs, PingNote, automata_ping_target, ping_cannot_be_sent_reason,
    ping_cannot_be_shown_reason,
};
use automata_proto::Message;
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::{NetState, NetThread, net_clock_ms};
use kindred_hook::ping::{
    PingBoard, PingCandidate, PingRateLimit, PressEdge, WorldPing, ping_slot_colour,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_XBUTTON1};

use crate::event_follow_driver::game_window_is_foreground;
use crate::game_hooks::{game_says_its_window_lost_focus, menu_is_open};
use crate::hud::install::calls;
use crate::hud::name_tag::read_camera;
use crate::hud::settings::pings_shown;
use crate::net::{self, AutomataNet, NetShared, ShownPlayersExt, local_in_play};

const NAME_OF_THIS_PLAYERS_PINGS: &str = "You";

#[derive(Debug, Clone, Copy)]
struct PingableEnemy {
    id: EnemyId,
    body: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct PingView {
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
    enemies: Vec<PingableEnemy>,
    views: Vec<PingView>,
    display_size: [f32; 2],
    first_heard_logged: bool,
}

static PING_STATE: Mutex<PingState> = Mutex::new(PingState {
    board: PingBoard::new(),
    rate: PingRateLimit::new(),
    key: PressEdge::new(),
    enemies: Vec::new(),
    views: Vec::new(),
    display_size: [HUD_REFERENCE_SCREEN_WIDTH, HUD_REFERENCE_SCREEN_HEIGHT],
    first_heard_logged: false,
});

impl PingState {
    fn hear_pings(
        &mut self,
        net: &NetThread<AutomataNet>,
        shared: &NetShared,
        now_ms: u64,
        enabled: bool,
    ) {
        let heard = net.take_relayed_from(|message| matches!(message, Message::WorldPing(_)));
        let Some(local) = shared.local.as_ref() else {
            return;
        };
        for (sender, message) in heard {
            let Message::WorldPing(note) = message else {
                continue;
            };
            let from_this_game = Some(sender) == shared.local_slot;
            let here = note.phase_id == local.phase_id;
            if !enabled || from_this_game || !here || !note.is_valid() {
                continue;
            }
            if !self.rate.allow(sender, now_ms) {
                continue;
            }
            self.board.add(WorldPing {
                owner: sender,
                point: note.point,
                target: note
                    .target
                    .filter(|id| matches!(id, EnemyId::Placed { .. })),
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

    fn send_ping(&mut self, net: &NetThread<AutomataNet>, shared: &NetShared, now_ms: u64) {
        let (Some(local), Some(slot)) = (shared.local.as_ref(), shared.local_slot) else {
            return;
        };
        let Some(camera) = read_camera() else {
            log_line("pings: the game camera is not readable, no ping was sent");
            return;
        };
        if !self.rate.allow(slot, now_ms) {
            return;
        }
        let candidates = self.candidates();
        let Some(picked) =
            automata_ping_target(&camera, self.display_size, local.position, &candidates)
        else {
            return;
        };
        let note = PingNote {
            phase_id: local.phase_id,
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
            "pings: sent a ping at {:.0},{:.0},{:.0}, following {}",
            note.point[0],
            note.point[1],
            note.point[2],
            note.target
                .map_or_else(|| "nothing".to_owned(), EnemyId::label)
        ));
    }

    fn candidates(&self) -> Vec<PingCandidate<EnemyId>> {
        self.enemies
            .iter()
            .filter_map(|enemy| {
                Some(PingCandidate {
                    id: enemy.id,
                    position: body_position(enemy.body)?,
                })
            })
            .collect()
    }

    fn follow_enemies(&mut self) {
        let Self { board, enemies, .. } = self;
        board.follow_targets(|id| {
            let enemy = enemies.iter().find(|enemy| enemy.id == id)?;
            body_position(enemy.body)
        });
    }

    fn views_at(&self, shared: &NetShared, now_ms: u64) -> Vec<PingView> {
        let Some(local) = shared.local.as_ref() else {
            return Vec::new();
        };
        let others = shared.shown_others();
        self.board
            .alive(now_ms)
            .map(|ping| {
                let name = if Some(ping.owner) == shared.local_slot {
                    NAME_OF_THIS_PLAYERS_PINGS.to_owned()
                } else {
                    others
                        .iter()
                        .find(|player| player.slot == ping.owner)
                        .map_or_else(|| shown_name(""), |player| shown_name(&player.name))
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

pub(crate) fn note_pingable_enemies(enemies: impl Iterator<Item = (EnemyId, usize)>) {
    let enemies = enemies
        .filter(|(id, _)| matches!(id, EnemyId::Placed { .. }))
        .map(|(id, body)| PingableEnemy { id, body })
        .collect();
    state().enemies = enemies;
}

pub(super) fn note_display_size(size: [f32; 2]) {
    if size[0] > 0.0 && size[1] > 0.0 {
        state().display_size = size;
    }
}

pub(super) fn ping_views() -> Vec<PingView> {
    state().views.clone()
}

/// Game thread, once a frame: hears the others' pings, sends this player's, and works out where
/// each live ping is to be drawn.
pub(crate) fn tick_pings() {
    let key_is_down = ping_key_is_down();
    let Some(net) = net::handle() else {
        return;
    };
    let shared = net.view();
    let now_ms = net_clock_ms();
    let inputs = ping_inputs(&shared);
    let mut state = state();
    let pressed = state.key.pressed_now(key_is_down);
    state.board.expire(now_ms);
    state.hear_pings(net, &shared, now_ms, inputs.enabled);
    if pressed && ping_cannot_be_sent_reason(&inputs).is_none() {
        state.send_ping(net, &shared, now_ms);
    }
    state.follow_enemies();
    state.views = if ping_cannot_be_shown_reason(&inputs).is_none() {
        state.views_at(&shared, now_ms)
    } else {
        Vec::new()
    };
}

fn state() -> std::sync::MutexGuard<'static, PingState> {
    PING_STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ping_inputs(shared: &NetShared) -> PingInputs {
    let local = shared.local.as_ref();
    PingInputs {
        enabled: pings_shown(),
        connected: shared.state == NetState::Connected,
        in_play: local.is_some() && local_in_play(),
        paused: local.is_some_and(|local| local.paused),
        free: local.is_some_and(|local| local.free),
        window_focused: game_window_is_foreground() && !game_says_its_window_lost_focus(),
        menu_open: menu_is_open(),
    }
}

fn body_position(body: usize) -> Option<[f32; 3]> {
    let position = calls()?.read_body_position(body).ok()?;
    Some([position[0], position[1], position[2]])
}

#[expect(unsafe_code, reason = "reads the mouse side button's physical state")]
fn ping_key_is_down() -> bool {
    // SAFETY: GetAsyncKeyState has no preconditions.
    let state = unsafe { GetAsyncKeyState(i32::from(VK_XBUTTON1)) };
    state < 0
}
