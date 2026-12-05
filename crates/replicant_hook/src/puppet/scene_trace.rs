use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use replicant_game::GameMemory;
use replicant_game::offsets::{
    ACTOR_MODEL_PACK_OFFSET, PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET, PLAYABLE_MANAGER_GLOBAL_RVA,
    PLAYABLE_MANAGER_PLAYER_OFFSET,
};

use crate::build_gate::VerifiedBuild;
use crate::cutscene_skip::event_scene_running;
use crate::diagnostics::log_line;
use crate::memory::InProcessMemory;
use crate::puppet::book_actor_address;

static TRACED_BUILD: OnceLock<VerifiedBuild> = OnceLock::new();
static LAST_BOOK_LINE_MS: AtomicU64 = AtomicU64::new(0);
const BOOK_LINE_INTERVAL_MS: u64 = 1_000;
const BOSS_ENTRANCE_SCENE_START: &str = "EID_3100_a0058_01_Start";
const BOOK_LINES_AFTER_BOSS_ENTRANCE_MS: u64 = 5_000;
const BOSS_ENTRANCE_SCENE_WAIT_MS: u64 = 10_000;

#[derive(Clone, Copy)]
enum BossEntrance {
    NotPlayed,
    PoppedAt(u64),
    Playing,
    EndedAt(u64),
}

static BOSS_ENTRANCE: Mutex<BossEntrance> = Mutex::new(BossEntrance::NotPlayed);

pub(crate) fn note_scene_start_popped(name: &str, now_ms: u64) {
    if name == BOSS_ENTRANCE_SCENE_START {
        *BOSS_ENTRANCE.lock().unwrap_or_else(PoisonError::into_inner) =
            BossEntrance::PoppedAt(now_ms);
    }
}

pub(crate) fn tick(build: &VerifiedBuild, now_ms: u64) {
    TRACED_BUILD.get_or_init(|| *build);
    let last = LAST_BOOK_LINE_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(last) < BOOK_LINE_INTERVAL_MS {
        return;
    }
    let scene_on = scene_is_on(build);
    let label = match boss_entrance_label(scene_on, now_ms) {
        Some(label) => label,
        None if scene_on => String::from("scene on"),
        None => return,
    };
    LAST_BOOK_LINE_MS.store(now_ms, Ordering::Relaxed);
    log_line(&format!("book trace: {label}, {}", book_facts(build)));
}

fn boss_entrance_label(scene_on: bool, now_ms: u64) -> Option<String> {
    let mut entrance = BOSS_ENTRANCE.lock().unwrap_or_else(PoisonError::into_inner);
    *entrance = match (*entrance, scene_on) {
        (BossEntrance::PoppedAt(_), true) => BossEntrance::Playing,
        (BossEntrance::PoppedAt(popped), false)
            if now_ms.saturating_sub(popped) > BOSS_ENTRANCE_SCENE_WAIT_MS =>
        {
            BossEntrance::NotPlayed
        }
        (BossEntrance::Playing, false) => BossEntrance::EndedAt(now_ms),
        (BossEntrance::EndedAt(ended), _)
            if now_ms.saturating_sub(ended) > BOOK_LINES_AFTER_BOSS_ENTRANCE_MS =>
        {
            BossEntrance::NotPlayed
        }
        (state, _) => state,
    };
    match *entrance {
        BossEntrance::NotPlayed => None,
        BossEntrance::PoppedAt(_) | BossEntrance::Playing => Some(String::from("a0058 playing")),
        BossEntrance::EndedAt(ended) => Some(format!(
            "a0058 ended {} ms ago",
            now_ms.saturating_sub(ended)
        )),
    }
}

pub(super) fn note_release(manager: u64, pack: u64, force: u8) {
    let Some(build) = TRACED_BUILD.get().filter(|build| scene_is_on(build)) else {
        return;
    };
    log_line(&format!(
        "book trace: ModelPackManager::Release manager 0x{manager:X} pack 0x{pack:X} force {force} while a scene is on, {}",
        book_facts(build)
    ));
}

pub(crate) fn note_destroy(who: &str, actor: u64) {
    let Some(build) = TRACED_BUILD.get().filter(|build| scene_is_on(build)) else {
        return;
    };
    log_line(&format!(
        "book trace: {who} destroys actor 0x{actor:X} while a scene is on, {}",
        book_facts(build)
    ));
}

fn scene_is_on(build: &VerifiedBuild) -> bool {
    event_scene_running(build) == Some(true)
}

fn book_facts(build: &VerifiedBuild) -> String {
    let memory = InProcessMemory::new(build);
    let global = memory.module_base() + u64::from(PLAYABLE_MANAGER_GLOBAL_RVA);
    let read = |address: u64| memory.read_u64(address).ok();
    let book = read(global + PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET);
    let book_pack = book.and_then(|book| read(book + ACTOR_MODEL_PACK_OFFSET));
    format!(
        "manager 0x{global:X} player {} book {} (live {}, its model pack {}, its first word {}), puppet book actor {}",
        hex(read(global + PLAYABLE_MANAGER_PLAYER_OFFSET)),
        hex(book),
        book.and_then(read).and_then(read).is_some(),
        hex(book_pack),
        hex(book.and_then(read)),
        hex(book_actor_address()),
    )
}

fn hex(value: Option<u64>) -> String {
    value.map_or_else(|| String::from("unreadable"), |word| format!("0x{word:X}"))
}
