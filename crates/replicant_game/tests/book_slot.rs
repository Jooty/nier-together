use replicant_game::book_slot::{
    BookCallVerdict, SlotAfterDestroy, book_call_verdict, slot_after_destroy,
};

const BOOK: u64 = 0xBD4F_9E20;
const OTHER_ACTOR: u64 = 0xE68D_FC10;
const BOOK_VTABLE: u64 = 0x1_40C7_EA48;

#[test]
fn destroying_the_managers_book_clears_the_slot() {
    assert_eq!(
        slot_after_destroy(BOOK, BOOK),
        SlotAfterDestroy::ClearDangling
    );
}

#[test]
fn destroying_another_actor_keeps_the_slot() {
    assert_eq!(
        slot_after_destroy(BOOK, OTHER_ACTOR),
        SlotAfterDestroy::Keep
    );
}

#[test]
fn an_empty_slot_is_never_cleared_by_a_null_destroy() {
    assert_eq!(slot_after_destroy(0, 0), SlotAfterDestroy::Keep);
}

#[test]
fn a_stale_vtable_drops_the_slot() {
    assert_eq!(
        book_call_verdict(BOOK, Some(0x3F80_0000_BF61_C05D), BOOK_VTABLE),
        BookCallVerdict::DropStaleSlot
    );
}

#[test]
fn an_unreadable_book_drops_the_slot() {
    assert_eq!(
        book_call_verdict(BOOK, None, BOOK_VTABLE),
        BookCallVerdict::DropStaleSlot
    );
}

#[test]
fn a_good_vtable_calls_the_original() {
    assert_eq!(
        book_call_verdict(BOOK, Some(BOOK_VTABLE), BOOK_VTABLE),
        BookCallVerdict::CallOriginal
    );
}

#[test]
fn a_null_slot_calls_the_original() {
    assert_eq!(
        book_call_verdict(0, None, BOOK_VTABLE),
        BookCallVerdict::CallOriginal
    );
}
