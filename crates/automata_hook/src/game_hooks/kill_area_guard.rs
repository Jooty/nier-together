use core::ffi::c_void;
use core::ptr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

use automata_game::address::KILL_AREA_AT_POSITION_FUNCTION;
use automata_game::defeat::{KILL_AREA_AT_POSITION_FUNCTION_START, KillAreaFalls};
use automata_game::partner::{BODY_POSITION_OFFSET, code_starts_with};
use kindred_hook::diagnostics::log_line;
use kindred_hook::log_stamp::unix_millis_now;

use crate::game_calls::GameCalls;
use crate::game_hooks::partner_walk_guards::body_is_held;

static ORIGINAL_KILL_AREA_AT_POSITION: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static KILL_AREA_CATCHES: AtomicU32 = AtomicU32::new(0);
static KILL_AREA_FALLS: Mutex<KillAreaFalls> = Mutex::new(KillAreaFalls::new());

const NO_KILL_AREA: usize = 0;

type KillAreaAtPosition = unsafe extern "system" fn(usize) -> usize;

/// Keeps the kill areas off every held body. The body hit loop asks this query with the body's
/// position and, on an answer, zeroes the body's health and starts its death state with no test
/// of whose body it is; the damage function never runs, so the harm guard never sees it. A held
/// body's fall belongs to its owner's game. False, with nothing hooked, when the start differs.
pub fn install_kill_area_guard(calls: GameCalls) -> bool {
    let start_matches = calls
        .read_bytes(
            KILL_AREA_AT_POSITION_FUNCTION,
            KILL_AREA_AT_POSITION_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &KILL_AREA_AT_POSITION_FUNCTION_START));
    let hooked = start_matches && {
        #[expect(
            unsafe_code,
            reason = "hooks the kill-area query; the replacement has the signature of the original"
        )]
        // SAFETY: the address is the kill-area query of the verified build (one position
        // pointer in, the kill area or null out) and its start was just checked; the
        // replacement forwards the argument and returns the original's answer or null, which
        // the game's three callers read as "no kill area here".
        unsafe {
            kindred_hook::detour::hook_address(
                "kill-area query (a held body never dies in a kill area of this game)",
                calls.address_value(KILL_AREA_AT_POSITION_FUNCTION) as usize,
                kill_area_at_position_detour as *const () as *mut c_void,
                &ORIGINAL_KILL_AREA_AT_POSITION,
            )
        }
    };
    if !hooked {
        log_line(&format!(
            "partner: the kill-area query is not the noted one or its hook failed (start bytes match: {start_matches}); a partner body that stands in a kill area here gets 0 health and this game's death state"
        ));
    }
    hooked
}

#[expect(
    unsafe_code,
    reason = "calls the original kill-area query through the trampoline MinHook built"
)]
extern "system" fn kill_area_at_position_detour(position: usize) -> usize {
    let original = ORIGINAL_KILL_AREA_AT_POSITION.load(Ordering::Acquire);
    if original.is_null() {
        return NO_KILL_AREA;
    }
    // SAFETY: the trampoline continues into the original function with the argument received.
    let area =
        unsafe { core::mem::transmute::<*mut c_void, KillAreaAtPosition>(original)(position) };
    // Only an answer costs the held-body test. The body hit loop passes the body's own position
    // field, so the body is that field's address minus its offset.
    if area == NO_KILL_AREA || !body_is_held(position.wrapping_sub(BODY_POSITION_OFFSET as usize)) {
        return area;
    }
    note_a_kill_area_kept_off();
    NO_KILL_AREA
}

fn note_a_kill_area_kept_off() {
    let catches = KILL_AREA_CATCHES.fetch_add(1, Ordering::Relaxed) + 1;
    let fall = KILL_AREA_FALLS
        .lock()
        .ok()
        .and_then(|mut falls| falls.note_catch(unix_millis_now()));
    if let Some(fall) = fall {
        log_line(&format!(
            "partner: a held body stands in a kill area of this game (fall {fall}, catch {catches}); kept off, so this game neither zeroes its health nor starts its death state (its fall is its owner's game's)"
        ));
    }
}
