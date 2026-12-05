use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::{SCROLL_MOVE_MANAGER_UPDATE_FUNCTION, SCROLL_MOVE_MANAGER_VFTABLE};
use automata_game::hub_ring::{
    ENTITY_OBJECT_POINTER_OFFSET, HubRing, HubRingWatch, OBJECT_EULER_OFFSET, OBJECT_MATRIX_OFFSET,
    SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START, SCROLL_MOVE_MANAGER_UPDATE_VFTABLE_OFFSET,
    SCROLL_MOVED_HANDLE_COUNT_OFFSET, SCROLL_MOVED_HANDLE_LEN, SCROLL_MOVED_HANDLES_POINTER_OFFSET,
    SCROLL_MOVED_HANDLES_READ_AT_MOST,
};
use automata_game::partner::{BODY_POSITION_OFFSET, code_starts_with};
use kindred_hook::diagnostics::log_line;
use kindred_hook::log_stamp::unix_millis_now;

use crate::game_calls::GameCalls;

static ORIGINAL_SCROLL_MOVE_MANAGER_UPDATE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static RING_CALLS: OnceLock<GameCalls> = OnceLock::new();
static LAST_UPDATED_SCROLL_MOVE_MANAGER: AtomicUsize = AtomicUsize::new(0);
static RING_WATCH: Mutex<HubRingWatch> = Mutex::new(HubRingWatch::new());
static FIRST_MANAGER_WITHOUT_A_RING_LOGGED: AtomicBool = AtomicBool::new(false);

const NO_SCROLL_MOVE_MANAGER: usize = 0;

type ScrollMoveManagerUpdate = unsafe extern "system" fn(usize);

/// Notes the scroll move manager the game updates, the one that turns the hub's ring under the
/// hero. False, with nothing hooked, when the update or its vftable slot is not the noted one.
pub fn install_hub_ring_watch(calls: GameCalls) -> bool {
    let function = calls.address_value(SCROLL_MOVE_MANAGER_UPDATE_FUNCTION);
    let start_matches = calls
        .read_bytes(
            SCROLL_MOVE_MANAGER_UPDATE_FUNCTION,
            SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START));
    let slot = calls.address_value(SCROLL_MOVE_MANAGER_VFTABLE)
        + u64::from(SCROLL_MOVE_MANAGER_UPDATE_VFTABLE_OFFSET);
    let slot_matches = calls.read_u64_at(slot).is_ok_and(|held| held == function);
    let hooked = start_matches
        && slot_matches
        && RING_CALLS.set(calls).is_ok()
        && {
            #[expect(
                unsafe_code,
                reason = "hooks the scroll move manager's update; the replacement has the signature of the original"
            )]
            // SAFETY: the address is ScrollMoveManagerImplement's update (vftable slot 2) of the
            // verified build, its start and its slot were just checked; the replacement only
            // notes the manager and forwards the one argument.
            unsafe {
                kindred_hook::detour::hook_address(
                    "scroll move manager update (the hub ring's turn for partner positions)",
                    function as usize,
                    scroll_move_manager_update_detour as *const () as *mut c_void,
                    &ORIGINAL_SCROLL_MOVE_MANAGER_UPDATE,
                )
            }
        };
    if !hooked {
        log_line(&format!(
            "hub ring: the scroll move manager's update is not the noted one or its hook failed (start bytes match: {start_matches}, vftable slot matches: {slot_matches}); in the hub, partner positions stay plain world positions"
        ));
    }
    hooked
}

/// This copy's hub ring now, read from the manager the game last updated; None outside the hub.
/// Logs when the ring appears, turns and goes. Game thread only.
pub fn hub_ring_now() -> Option<HubRing> {
    let calls = RING_CALLS.get()?;
    let manager = LAST_UPDATED_SCROLL_MOVE_MANAGER.load(Ordering::Relaxed);
    let ring = read_hub_ring(calls, manager);
    if ring.is_none() && manager != NO_SCROLL_MOVE_MANAGER {
        if !FIRST_MANAGER_WITHOUT_A_RING_LOGGED.swap(true, Ordering::Relaxed) {
            log_line(
                "hub ring: the scroll move manager the game last updated gives no ring (it is gone, or none of its objects reads as a turn about its own position); partner positions stay plain world positions (logged once)",
            );
        }
        // A manager that no longer reads as one is gone; the next update notes a live one again.
        let _ = LAST_UPDATED_SCROLL_MOVE_MANAGER.compare_exchange(
            manager,
            NO_SCROLL_MOVE_MANAGER,
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
    }
    if let Ok(mut watch) = RING_WATCH.lock()
        && let Some(line) = watch.observe(unix_millis_now(), ring.as_ref())
    {
        log_line(&line);
    }
    ring
}

#[expect(
    unsafe_code,
    reason = "calls the original scroll move manager update through the trampoline MinHook built"
)]
extern "system" fn scroll_move_manager_update_detour(manager: usize) {
    LAST_UPDATED_SCROLL_MOVE_MANAGER.store(manager, Ordering::Relaxed);
    let original = ORIGINAL_SCROLL_MOVE_MANAGER_UPDATE.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    // SAFETY: the trampoline continues into the original function with the argument received.
    unsafe { core::mem::transmute::<*mut c_void, ScrollMoveManagerUpdate>(original)(manager) };
}

fn read_hub_ring(calls: &GameCalls, manager: usize) -> Option<HubRing> {
    if manager == NO_SCROLL_MOVE_MANAGER {
        return None;
    }
    let manager = manager as u64;
    // The manager may have been freed since its last update; its vftable and the handles' own
    // generation checks tell a live one.
    let vftable = calls.read_u64_at(manager).ok()?;
    if vftable != calls.address_value(SCROLL_MOVE_MANAGER_VFTABLE) {
        return None;
    }
    let handles = calls
        .read_u64_at(manager + SCROLL_MOVED_HANDLES_POINTER_OFFSET)
        .ok()?;
    let count = calls
        .read_u64_at(manager + SCROLL_MOVED_HANDLE_COUNT_OFFSET)
        .ok()?;
    (0..count.min(SCROLL_MOVED_HANDLES_READ_AT_MOST)).find_map(|index| {
        let handle = calls
            .read_u32_at(handles + index * SCROLL_MOVED_HANDLE_LEN)
            .ok()?;
        let entity = calls.entity_of_handle(handle);
        if entity == 0 {
            return None;
        }
        let object = calls
            .read_u64_at(entity as u64 + ENTITY_OBJECT_POINTER_OFFSET)
            .ok()
            .filter(|object| *object != 0)?;
        HubRing::from_object(
            handle,
            calls
                .read_f32s_at::<16>(object + OBJECT_MATRIX_OFFSET)
                .ok()?,
            calls
                .read_f32s_at::<3>(object + u64::from(BODY_POSITION_OFFSET))
                .ok()?,
            calls.read_f32s_at::<3>(object + OBJECT_EULER_OFFSET).ok()?,
        )
    })
}
