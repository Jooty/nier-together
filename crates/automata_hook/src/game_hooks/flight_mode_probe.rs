use core::ffi::c_void;
use core::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

use automata_game::address::{
    GameAddress, SET_FLIGHT_MODE_FIGHTER_FUNCTION, SET_FLIGHT_MODE_ROBOT_FUNCTION,
};
use automata_game::partner::{BODY_STATE_OFFSET, code_starts_with};
use automata_game::prologue_probes::{
    FLIGHT_MODE_SETTER_FUNCTION_START, GAME_IMAGE_MOST_BYTES, flight_mode_line,
};
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::game_calls::GameCalls;

static ORIGINAL_FIGHTER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_ROBOT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PROBE_CALLS: OnceLock<GameCalls> = OnceLock::new();

type SetFlightMode = unsafe extern "system" fn(usize, i32);

/// Hooks the two flight unit mode setters to log each mode change with the code that made it;
/// changes nothing the game does. False when either setter does not start as noted.
pub fn install_flight_mode_probe(calls: GameCalls) -> bool {
    let setters = [
        (SET_FLIGHT_MODE_FIGHTER_FUNCTION, "fighter"),
        (SET_FLIGHT_MODE_ROBOT_FUNCTION, "robot"),
    ];
    let all_start_as_noted = setters.iter().all(|(function, _)| {
        calls
            .read_bytes(*function, FLIGHT_MODE_SETTER_FUNCTION_START.len())
            .is_ok_and(|found| code_starts_with(&found, &FLIGHT_MODE_SETTER_FUNCTION_START))
    });
    if !all_start_as_noted || PROBE_CALLS.set(calls).is_err() {
        log_line(
            "probe: a flight mode setter does not start as noted, mode changes are not logged",
        );
        return false;
    }
    super::story_step_hooks::hook(
        "flight mode fighter (a probe: one line per change)",
        &calls,
        SET_FLIGHT_MODE_FIGHTER_FUNCTION,
        fighter_detour as *const (),
        &ORIGINAL_FIGHTER,
    ) && super::story_step_hooks::hook(
        "flight mode robot (a probe: one line per change)",
        &calls,
        SET_FLIGHT_MODE_ROBOT_FUNCTION,
        robot_detour as *const (),
        &ORIGINAL_ROBOT,
    )
}

extern "system" fn fighter_detour(body: usize, now: i32) {
    set_mode(&ORIGINAL_FIGHTER, "fighter", body, now);
}

extern "system" fn robot_detour(body: usize, now: i32) {
    set_mode(&ORIGINAL_ROBOT, "robot", body, now);
}

#[expect(
    unsafe_code,
    reason = "calls the original mode setter through the trampoline MinHook built"
)]
fn set_mode(original: &AtomicPtr<c_void>, mode: &str, body: usize, now: i32) {
    let original = original.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    if let Some(calls) = PROBE_CALLS.get() {
        let hero_state = (body != 0)
            .then(|| {
                calls
                    .read_i32_at(calls.body_field(body, BODY_STATE_OFFSET))
                    .ok()
            })
            .flatten();
        log_line(&flight_mode_line(
            mode,
            game_caller_rva(calls),
            hero_state,
            net_clock_ms(),
        ));
    }
    // SAFETY: the trampoline continues into the original function with the game's arguments.
    unsafe { core::mem::transmute::<*mut c_void, SetFlightMode>(original)(body, now) };
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "captures the call stack of the game thread that called the hooked setter"
)]
fn game_caller_rva(calls: &GameCalls) -> Option<u32> {
    use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;

    const FRAMES_CAPTURED: usize = 6;
    let mut frames = [ptr::null_mut::<c_void>(); FRAMES_CAPTURED];
    // SAFETY: the buffer holds as many frames as are asked for and the hash is not wanted.
    let captured = unsafe {
        RtlCaptureStackBackTrace(
            0,
            FRAMES_CAPTURED as u32,
            frames.as_mut_ptr(),
            ptr::null_mut(),
        )
    };
    let base = calls.address_value(GameAddress::new(0, 0));
    frames[..usize::from(captured)].iter().find_map(|frame| {
        let rva = (*frame as u64).checked_sub(base)?;
        (rva < GAME_IMAGE_MOST_BYTES).then(|| u32::try_from(rva).ok())?
    })
}

#[cfg(not(windows))]
fn game_caller_rva(_calls: &GameCalls) -> Option<u32> {
    None
}
