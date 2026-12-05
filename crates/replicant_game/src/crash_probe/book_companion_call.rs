use kindred_hook::crash_report::CrashFacts;

use super::readout::{ReadWord, field, hex_text};
use crate::offsets::{
    PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET, PLAYABLE_MANAGER_GLOBAL_RVA,
    PLAYABLE_MANAGER_PLAYER_OFFSET,
};

pub const BOOK_COMPANION_CALL_FUNCTION_START_RVA: u64 = 0x63CEC0;
pub const BOOK_COMPANION_CALL_FUNCTION_END_RVA: u64 = 0x63CED8;
const DUMP_WORD_COUNT: u64 = 8;

pub fn book_companion_call_lines(facts: &CrashFacts, read: ReadWord<'_>) -> Vec<String> {
    let (Some(registers), Some(exe)) = (facts.registers, facts.module.as_ref()) else {
        return Vec::new();
    };
    let rva = facts.address.wrapping_sub(exe.base);
    if !(BOOK_COMPANION_CALL_FUNCTION_START_RVA..BOOK_COMPANION_CALL_FUNCTION_END_RVA)
        .contains(&rva)
    {
        return Vec::new();
    }
    let global = exe.base + u64::from(PLAYABLE_MANAGER_GLOBAL_RVA);
    let through_pointer = read(global);
    vec![
        format!(
            "crash: book companion call: faulted at exe rva 0x{rva:X}; rax 0x{:X}, rcx (the book) 0x{:X}",
            registers.rax, registers.rcx
        ),
        manager_line("global read as the manager", global, read),
        through_pointer.map_or_else(
            || String::from("crash: book companion call: the global holds no readable pointer"),
            |manager| manager_line("global read as a pointer to it", manager, read),
        ),
        dump_line("book", registers.rcx, read),
        dump_line("book vtable", registers.rax, read),
    ]
}

fn manager_line(which: &str, manager: u64, read: ReadWord<'_>) -> String {
    format!(
        "crash: book companion call: manager ({which}) 0x{manager:X}: player {}, book {}",
        hex_text(field(read, manager, PLAYABLE_MANAGER_PLAYER_OFFSET)),
        hex_text(field(read, manager, PLAYABLE_MANAGER_BOOK_COMPANION_OFFSET)),
    )
}

fn dump_line(what: &str, base: u64, read: ReadWord<'_>) -> String {
    let words: Vec<String> = (0..DUMP_WORD_COUNT)
        .map(|index| hex_text(field(read, base, index * 8)))
        .collect();
    format!(
        "crash: book companion call: first 0x40 bytes of the {what} at 0x{base:X}: [{}]",
        words.join(", ")
    )
}
