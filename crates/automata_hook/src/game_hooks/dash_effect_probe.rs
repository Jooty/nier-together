use core::ffi::c_void;
use core::ptr;
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use automata_game::address::{
    DIRECTIONAL_BLUR_BUFFER_FACTORY_FUNCTION, EFFECT_START_BY_IDS_FUNCTION, GameAddress,
    RADIAL_BLUR_BUFFER_FACTORY_FUNCTION,
};
use automata_game::minute_line_budget::MinuteLineBudget;
use automata_game::partner::{
    BLUR_BUFFER_FACTORY_START, BlurBufferMade, BlurKind, EFFECT_START_BY_IDS_FUNCTION_START,
    PartnerDashStart, blur_buffer_line, code_starts_with, millis_since, partner_body_effect_line,
    partner_dash_start_line,
};
use kindred_hook::diagnostics::log_line;
use kindred_hook::log_stamp::unix_millis_now;

use crate::budgeted_log::log_within;
use crate::game_calls::GameCalls;
use crate::game_hooks::held_body_update_mark::a_held_body_update_runs;

const NO_DASH_SEEN_YET: u64 = 0;
const PARTNER_DASH_LINES_PER_MINUTE: u32 = 20;
const BLUR_LINES_PER_MINUTE: u32 = 20;
const PARTNER_BODY_EFFECT_LINES_PER_MINUTE: u32 = 30;

static ORIGINAL_EFFECT_START: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_RADIAL_FACTORY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_DIRECTIONAL_FACTORY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static PROBE_IS_INSTALLED: OnceLock<()> = OnceLock::new();
static LAST_PARTNER_DASH_MILLIS: AtomicU64 = AtomicU64::new(NO_DASH_SEEN_YET);
static LAST_OWN_DASH_MILLIS: AtomicU64 = AtomicU64::new(NO_DASH_SEEN_YET);
static PARTNER_DASH_LINES_LOGGED: AtomicU32 = AtomicU32::new(0);
static BLUR_LINES_LOGGED: AtomicU32 = AtomicU32::new(0);
static PARTNER_BODY_EFFECT_LINES_LOGGED: AtomicU32 = AtomicU32::new(0);
static PARTNER_DASH_LINES: Mutex<MinuteLineBudget> =
    Mutex::new(MinuteLineBudget::new(PARTNER_DASH_LINES_PER_MINUTE));
static BLUR_LINES: Mutex<MinuteLineBudget> =
    Mutex::new(MinuteLineBudget::new(BLUR_LINES_PER_MINUTE));
static PARTNER_BODY_EFFECT_LINES: Mutex<MinuteLineBudget> =
    Mutex::new(MinuteLineBudget::new(PARTNER_BODY_EFFECT_LINES_PER_MINUTE));

type EffectStart = unsafe extern "system" fn(usize, usize, usize, usize) -> usize;
type BlurBufferFactory = unsafe extern "system" fn(usize) -> usize;

/// Logs the effects and blur buffers the game makes around a partner body's dash; false, with
/// nothing hooked, when a function start differs. Diagnostic only, nothing is dropped.
pub fn install_dash_effect_probe(calls: GameCalls) -> bool {
    if PROBE_IS_INSTALLED.set(()).is_err() {
        return false;
    }
    let effect_start = hook_when_the_start_matches(
        &calls,
        "effect start by ids (logs what a partner body's update starts)",
        EFFECT_START_BY_IDS_FUNCTION,
        &EFFECT_START_BY_IDS_FUNCTION_START,
        effect_start_detour as *const () as *mut c_void,
        &ORIGINAL_EFFECT_START,
    );
    let radial = hook_when_the_start_matches(
        &calls,
        "radial blur buffer factory (logs when one is made)",
        RADIAL_BLUR_BUFFER_FACTORY_FUNCTION,
        &BLUR_BUFFER_FACTORY_START,
        radial_factory_detour as *const () as *mut c_void,
        &ORIGINAL_RADIAL_FACTORY,
    );
    let directional = hook_when_the_start_matches(
        &calls,
        "directional blur buffer factory (logs when one is made)",
        DIRECTIONAL_BLUR_BUFFER_FACTORY_FUNCTION,
        &BLUR_BUFFER_FACTORY_START,
        directional_factory_detour as *const () as *mut c_void,
        &ORIGINAL_DIRECTIONAL_FACTORY,
    );
    log_line(&format!(
        "partner dash: probe hooked (effect start: {effect_start}, radial blur buffer: {radial}, directional blur buffer: {directional}); it only logs, the dash's blur on the screen is not dropped yet because what makes it is not proven"
    ));
    effect_start && radial && directional
}

pub fn note_own_dash_start() {
    LAST_OWN_DASH_MILLIS.store(unix_millis_now(), Ordering::Relaxed);
}

pub fn note_partner_dash_start(start: PartnerDashStart) {
    LAST_PARTNER_DASH_MILLIS.store(unix_millis_now(), Ordering::Relaxed);
    let number = PARTNER_DASH_LINES_LOGGED.fetch_add(1, Ordering::Relaxed) + 1;
    log_within(&PARTNER_DASH_LINES, "partner dash", || {
        partner_dash_start_line(&start, number, PARTNER_DASH_LINES_PER_MINUTE)
    });
}

fn hook_when_the_start_matches(
    calls: &GameCalls,
    name: &str,
    function: GameAddress,
    expected_start: &[u8],
    detour: *mut c_void,
    original: &AtomicPtr<c_void>,
) -> bool {
    let start_matches = calls
        .read_bytes(function, expected_start.len())
        .is_ok_and(|found| code_starts_with(&found, expected_start));
    if !start_matches {
        log_line(&format!(
            "partner dash: {name} is not hooked, the function start is not the noted one"
        ));
        return false;
    }
    #[expect(
        unsafe_code,
        reason = "hooks a game function whose start was just checked; each replacement forwards its arguments and result"
    )]
    // SAFETY: the address is the verified build's function, its start was just compared, and the
    // replacement has the same register arguments as the original and forwards them all.
    unsafe {
        kindred_hook::detour::hook_address(
            name,
            calls.address_value(function) as usize,
            detour,
            original,
        )
    }
}

#[expect(
    unsafe_code,
    reason = "calls the original effect start through the trampoline MinHook built"
)]
extern "system" fn effect_start_detour(
    group: usize,
    index: usize,
    descriptor: usize,
    fourth: usize,
) -> usize {
    let original = ORIGINAL_EFFECT_START.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    if a_held_body_update_runs() {
        let number = PARTNER_BODY_EFFECT_LINES_LOGGED.fetch_add(1, Ordering::Relaxed) + 1;
        log_within(&PARTNER_BODY_EFFECT_LINES, "partner body effect", || {
            partner_body_effect_line(
                group as u32,
                index as u32,
                number,
                PARTNER_BODY_EFFECT_LINES_PER_MINUTE,
            )
        });
    }
    // SAFETY: the trampoline continues into the original function with the arguments received.
    unsafe {
        core::mem::transmute::<*mut c_void, EffectStart>(original)(group, index, descriptor, fourth)
    }
}

#[expect(
    unsafe_code,
    reason = "calls the original blur buffer factory through the trampoline MinHook built"
)]
extern "system" fn radial_factory_detour(context: usize) -> usize {
    let original = ORIGINAL_RADIAL_FACTORY.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    log_blur_buffer_made(BlurKind::Radial);
    // SAFETY: the trampoline continues into the original function with the argument received.
    unsafe { core::mem::transmute::<*mut c_void, BlurBufferFactory>(original)(context) }
}

#[expect(
    unsafe_code,
    reason = "calls the original blur buffer factory through the trampoline MinHook built"
)]
extern "system" fn directional_factory_detour(context: usize) -> usize {
    let original = ORIGINAL_DIRECTIONAL_FACTORY.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    log_blur_buffer_made(BlurKind::Directional);
    // SAFETY: the trampoline continues into the original function with the argument received.
    unsafe { core::mem::transmute::<*mut c_void, BlurBufferFactory>(original)(context) }
}

fn log_blur_buffer_made(kind: BlurKind) {
    let now = unix_millis_now();
    let seen_at = |stored: &AtomicU64| {
        let at = stored.load(Ordering::Relaxed);
        (at != NO_DASH_SEEN_YET).then_some(at)
    };
    let made = BlurBufferMade {
        kind,
        millis_since_partner_dash: millis_since(now, seen_at(&LAST_PARTNER_DASH_MILLIS)),
        millis_since_own_dash: millis_since(now, seen_at(&LAST_OWN_DASH_MILLIS)),
        inside_a_held_body_update: a_held_body_update_runs(),
    };
    let number = BLUR_LINES_LOGGED.fetch_add(1, Ordering::Relaxed) + 1;
    log_within(&BLUR_LINES, "blur buffer", || {
        blur_buffer_line(&made, number, BLUR_LINES_PER_MINUTE)
    });
}
