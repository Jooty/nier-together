use core::ffi::c_void;
use core::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use automata_game::address::{
    BODY_UPDATE_FUNCTION, BODY_UPDATE_INPUT_MODE_COPY, CONTROLLER_UPDATE_FUNCTION,
    KEYBOARD_AND_MOUSE_INPUT_MODE_VALUE,
};
use automata_game::exe::ExeVariant;
use automata_game::partner::{
    BODY_CONTROLLER_OFFSET, BODY_UPDATE_FUNCTION_START, BODY_UPDATE_INPUT_MODE_COPY_LEN,
    CONTROLLER_MOUSE_ENABLE_OFFSET, CONTROLLER_PAD_ENABLE_OFFSET, CONTROLLER_UPDATE_FUNCTION_START,
    SourceEnables, body_update_copies_the_input_mode, code_starts_with,
};
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::held_body_update_mark::while_a_held_body_update_runs;
use crate::game_hooks::partner_walk_guards::body_is_held;
use crate::look_driver::with_partner_hair;

static ORIGINAL_BODY_UPDATE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_CONTROLLER_UPDATE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static OWN_INPUT_CALLS: OnceLock<GameCalls> = OnceLock::new();
static FIRST_SOURCES_SWITCHED_OFF_LOGGED: AtomicBool = AtomicBool::new(false);

type BodyUpdate = unsafe extern "system" fn(usize) -> usize;
type ControllerUpdate = unsafe extern "system" fn(usize, usize, f32, f32);

/// Keeps the local keyboard and mouse from every held body's controller: its enables are switched off
/// right before its update reads them. False, with nothing hooked, when the code differs from
/// the noted one.
pub fn install_own_input_guard(calls: GameCalls, variant: ExeVariant) -> bool {
    let body_start_matches = calls
        .read_bytes(BODY_UPDATE_FUNCTION, BODY_UPDATE_FUNCTION_START.len())
        .is_ok_and(|found| code_starts_with(&found, &BODY_UPDATE_FUNCTION_START));
    let controller_start_matches = calls
        .read_bytes(
            CONTROLLER_UPDATE_FUNCTION,
            CONTROLLER_UPDATE_FUNCTION_START.len(),
        )
        .is_ok_and(|found| code_starts_with(&found, &CONTROLLER_UPDATE_FUNCTION_START));
    let copy_matches = calls
        .read_bytes(BODY_UPDATE_INPUT_MODE_COPY, BODY_UPDATE_INPUT_MODE_COPY_LEN)
        .ok()
        .and_then(|bytes| <[u8; BODY_UPDATE_INPUT_MODE_COPY_LEN]>::try_from(bytes).ok())
        .is_some_and(|found| {
            body_update_copies_the_input_mode(
                &found,
                BODY_UPDATE_INPUT_MODE_COPY.rva(variant),
                KEYBOARD_AND_MOUSE_INPUT_MODE_VALUE.rva(variant),
            )
        });
    let code_matches = body_start_matches && controller_start_matches && copy_matches;
    let hooked = code_matches
        && OWN_INPUT_CALLS.set(calls).is_ok()
        && {
            #[expect(
                unsafe_code,
                reason = "hooks the body's update and the controller's update; each replacement has the signature of its original"
            )]
            // SAFETY: both addresses are functions of the verified build whose starts and the input
            // mode copy were just checked, and each replacement forwards its arguments and result.
            unsafe {
                let controller_hooked = kindred_hook::detour::hook_address(
                    "controller update (switches a held body's keyboard and mouse off)",
                    calls.address_value(CONTROLLER_UPDATE_FUNCTION) as usize,
                    controller_update_detour as *const () as *mut c_void,
                    &ORIGINAL_CONTROLLER_UPDATE,
                );
                controller_hooked
                    && kindred_hook::detour::hook_address(
                        "player body update (held body mark and hair)",
                        calls.address_value(BODY_UPDATE_FUNCTION) as usize,
                        body_update_detour as *const () as *mut c_void,
                        &ORIGINAL_BODY_UPDATE,
                    )
            }
        };
    if !hooked {
        log_line(&format!(
            "own input: the body's or the controller's update is not the noted one or a hook failed (body start matches: {body_start_matches}, controller start matches: {controller_start_matches}, input mode copy matches: {copy_matches}); with keyboard and mouse the partner body also acts on the local player's keys"
        ));
    }
    hooked
}

#[expect(
    unsafe_code,
    reason = "calls the original body update through the trampoline MinHook built"
)]
extern "system" fn body_update_detour(body: usize) -> usize {
    let original = ORIGINAL_BODY_UPDATE.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    // SAFETY: the trampoline continues into the original function with the argument received.
    let update = || unsafe { core::mem::transmute::<*mut c_void, BodyUpdate>(original)(body) };
    if body_is_held(body) {
        while_a_held_body_update_runs(|| with_partner_hair(body, update))
    } else {
        update()
    }
}

#[expect(
    unsafe_code,
    reason = "calls the original controller update through the trampoline MinHook built"
)]
extern "system" fn controller_update_detour(
    controller: usize,
    reference: usize,
    seconds: f32,
    frame_seconds: f32,
) {
    let original = ORIGINAL_CONTROLLER_UPDATE.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    if body_is_held(controller.wrapping_sub(BODY_CONTROLLER_OFFSET as usize)) {
        switch_the_keyboard_and_mouse_off(controller);
    }
    // SAFETY: the trampoline continues into the original function with the arguments received.
    unsafe {
        core::mem::transmute::<*mut c_void, ControllerUpdate>(original)(
            controller,
            reference,
            seconds,
            frame_seconds,
        );
    }
}

fn switch_the_keyboard_and_mouse_off(controller: usize) {
    let Some(calls) = OWN_INPUT_CALLS.get() else {
        return;
    };
    let enables_address = controller as u64 + u64::from(CONTROLLER_PAD_ENABLE_OFFSET);
    let Ok(words) = calls.read_u32s_at::<3>(enables_address) else {
        return;
    };
    let found = SourceEnables::from_words(words);
    let wanted = found.for_the_update(true);
    if wanted == found {
        return;
    }
    let mouse_address = controller as u64 + u64::from(CONTROLLER_MOUSE_ENABLE_OFFSET);
    let written = calls.write_u32s_at(mouse_address, &[wanted.mouse, wanted.keyboard]);
    if !FIRST_SOURCES_SWITCHED_OFF_LOGGED.swap(true, Ordering::Relaxed) {
        log_line(&format!(
            "own input: a held body's controller had mouse and keyboard enables ({}, {}) before its update and are now off (written {}); the hero's controller and the input mode are not touched",
            found.mouse,
            found.keyboard,
            written.is_ok()
        ));
    }
}
