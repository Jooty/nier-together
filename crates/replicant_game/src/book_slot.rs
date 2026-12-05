pub const ACTOR_BOOK_VTABLE_RVA: u64 = 0xC7_EA48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotAfterDestroy {
    Keep,
    ClearDangling,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookCallVerdict {
    CallOriginal,
    DropStaleSlot,
}

pub const fn slot_after_destroy(slot: u64, destroyed: u64) -> SlotAfterDestroy {
    if slot != 0 && slot == destroyed {
        SlotAfterDestroy::ClearDangling
    } else {
        SlotAfterDestroy::Keep
    }
}

pub const fn book_call_verdict(
    slot: u64,
    first_word: Option<u64>,
    book_vtable: u64,
) -> BookCallVerdict {
    match (slot, first_word) {
        (0, _) => BookCallVerdict::CallOriginal,
        (_, Some(word)) if word == book_vtable => BookCallVerdict::CallOriginal,
        _ => BookCallVerdict::DropStaleSlot,
    }
}
