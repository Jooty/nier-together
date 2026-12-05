use core::ffi::c_void;
use core::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, AtomicU64, Ordering};

use replicant_game::GameMemory;
use replicant_game::book_slot::{
    ACTOR_BOOK_VTABLE_RVA, BookCallVerdict, SlotAfterDestroy, book_call_verdict, slot_after_destroy,
};
use replicant_game::crash_probe::BOOK_COMPANION_CALL_FUNCTION_START_RVA;
use replicant_game::offsets::{
    ACTOR_DESTROY_FUNCTION_RVA, PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET, PLAYABLE_MANAGER_GLOBAL_RVA,
};
use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;

use crate::build_gate::VerifiedBuild;
use crate::diagnostics::log_line;
use crate::memory::InProcessMemory;
use kindred_hook::detour::hook_address;

static HOOKED_BUILD: OnceLock<VerifiedBuild> = OnceLock::new();
static ORIGINAL_DESTROY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_BOOK_CALL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static LOGGED_DESTROYED_BOOK: AtomicU64 = AtomicU64::new(0);
static LOGGED_STALE_BOOK: AtomicU64 = AtomicU64::new(0);
const CALLER_FRAME_COUNT: usize = 4;

type Destroy = unsafe extern "system" fn(*mut c_void, u8);
type BookCall = unsafe extern "system" fn(*mut c_void) -> u64;

pub(super) fn install(build: VerifiedBuild) {
    let _ = HOOKED_BUILD.set(build);
    let base = build.module_base();
    #[expect(
        unsafe_code,
        reason = "hooks CActor::Destroy and the book call by address"
    )]
    // SAFETY: the RVAs start CActor::Destroy (actor, force) and the manager's book call (manager)
    // in the verified build, and each replacement has the same signature.
    unsafe {
        hook_address(
            "CActor::Destroy (book slot)",
            (base + u64::from(ACTOR_DESTROY_FUNCTION_RVA)) as usize,
            destroy_detour as *const () as *mut c_void,
            &ORIGINAL_DESTROY,
        );
        hook_address(
            "PlayableManager book call",
            (base + BOOK_COMPANION_CALL_FUNCTION_START_RVA) as usize,
            book_call_detour as *const () as *mut c_void,
            &ORIGINAL_BOOK_CALL,
        );
    }
}

fn slot_address(build: &VerifiedBuild) -> u64 {
    build.module_base()
        + u64::from(PLAYABLE_MANAGER_GLOBAL_RVA)
        + PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET
}

fn clear_slot(build: &VerifiedBuild) {
    let _ = InProcessMemory::new(build).write(slot_address(build), &0_u64.to_le_bytes());
}

#[expect(unsafe_code, reason = "calls the original CActor::Destroy")]
extern "system" fn destroy_detour(actor: *mut c_void, force: u8) {
    let original = ORIGINAL_DESTROY.load(Ordering::Acquire);
    if original.is_null() {
        return;
    }
    // SAFETY: the trampoline continues into the original Destroy, which has this signature.
    unsafe { core::mem::transmute::<*mut c_void, Destroy>(original)(actor, force) };
    let mut frames = [ptr::null_mut::<c_void>(); CALLER_FRAME_COUNT];
    let Some(build) = HOOKED_BUILD.get() else {
        return;
    };
    let Ok(slot) = InProcessMemory::new(build).read_u64(slot_address(build)) else {
        return;
    };
    let destroyed = actor as usize as u64;
    if slot_after_destroy(slot, destroyed) == SlotAfterDestroy::Keep {
        return;
    }
    clear_slot(build);
    if LOGGED_DESTROYED_BOOK.swap(slot, Ordering::AcqRel) == slot {
        return;
    }
    // SAFETY: the buffer holds CALLER_FRAME_COUNT pointers and the hash pointer may be null.
    let captured = unsafe {
        RtlCaptureStackBackTrace(
            1,
            CALLER_FRAME_COUNT as u32,
            frames.as_mut_ptr(),
            ptr::null_mut(),
        )
    };
    let base = build.module_base();
    let callers: Vec<String> = frames
        .iter()
        .take(usize::from(captured))
        .map(|frame| format!("0x{:X}", (*frame as usize as u64).wrapping_sub(base)))
        .collect();
    log_line(&format!(
        "book slot: the game destroyed the manager's book 0x{destroyed:X} (force {force}), slot cleared; caller exe rvas [{}]",
        callers.join(", ")
    ));
}

#[expect(unsafe_code, reason = "calls the original book call")]
extern "system" fn book_call_detour(manager: *mut c_void) -> u64 {
    if dropped_stale_slot() {
        return 0;
    }
    let original = ORIGINAL_BOOK_CALL.load(Ordering::Acquire);
    if original.is_null() {
        return 0;
    }
    // SAFETY: the trampoline continues into the original book call, which has this signature.
    unsafe { core::mem::transmute::<*mut c_void, BookCall>(original)(manager) }
}

fn dropped_stale_slot() -> bool {
    let Some(build) = HOOKED_BUILD.get() else {
        return false;
    };
    let memory = InProcessMemory::new(build);
    let Ok(slot) = memory.read_u64(slot_address(build)) else {
        return false;
    };
    let first_word = memory.read_u64(slot).ok();
    let vtable = build.module_base() + ACTOR_BOOK_VTABLE_RVA;
    if book_call_verdict(slot, first_word, vtable) == BookCallVerdict::CallOriginal {
        return false;
    }
    clear_slot(build);
    if LOGGED_STALE_BOOK.swap(slot, Ordering::AcqRel) != slot {
        log_line(&format!(
            "book slot: the manager's book 0x{slot:X} has first word {} instead of the book vtable, slot cleared, the call returns 0",
            first_word.map_or_else(|| String::from("unreadable"), |word| format!("0x{word:X}"))
        ));
    }
    true
}
