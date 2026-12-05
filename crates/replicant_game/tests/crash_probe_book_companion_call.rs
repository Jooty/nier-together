use std::collections::HashMap;

use kindred_hook::crash_report::{CrashFacts, CrashRegisters, ModuleSpot};
use replicant_game::crash_probe::book_companion_call_lines;

const EXE_BASE: u64 = 0x1_4000_0000;
const FAULT_RVA: u64 = 0x63CECF;
const MANAGER_GLOBAL: u64 = EXE_BASE + 0x26F_84B0;
const BOOK: u64 = 0x2000_0000;
const BOOK_VTABLE: u64 = 0x3000_0000;

fn facts(rva: u64, registers: Option<CrashRegisters>) -> CrashFacts {
    CrashFacts {
        code: 0xC000_0005,
        address: EXE_BASE + rva,
        thread_id: 1120,
        game_thread_id: Some(972),
        registers,
        module: Some(ModuleSpot {
            name: "NieR Replicant ver.1.22474487139.exe".to_owned(),
            base: EXE_BASE,
        }),
        in_our_module: false,
        access: Some((0, u64::MAX)),
        last_chance: false,
        stack: Vec::new(),
    }
}

fn registers() -> CrashRegisters {
    CrashRegisters {
        rax: BOOK_VTABLE,
        rcx: BOOK,
        ..CrashRegisters::default()
    }
}

fn memory() -> HashMap<u64, u64> {
    HashMap::from([
        (MANAGER_GLOBAL + 0x10B0, 0x4000_0000),
        (MANAGER_GLOBAL + 0x10B8, BOOK),
        (BOOK, BOOK_VTABLE),
        (BOOK + 0x8, 0x77),
        (BOOK_VTABLE + 0x38, 0x1234),
    ])
}

fn lines_for(facts: &CrashFacts, memory: &HashMap<u64, u64>) -> Vec<String> {
    book_companion_call_lines(facts, &|address| memory.get(&address).copied())
}

#[test]
fn a_crash_in_the_book_call_names_the_book_the_manager_and_dumps_both() {
    let lines = lines_for(&facts(FAULT_RVA, Some(registers())), &memory());
    assert_eq!(lines.len(), 5);
    assert!(lines[0].contains("rax 0x30000000, rcx (the book) 0x20000000"));
    assert!(lines[1].contains("global read as the manager"));
    assert!(lines[1].contains("book 0x20000000"));
    assert!(lines[1].contains("player 0x40000000"));
    assert!(lines[2].contains("the global holds no readable pointer"));
    assert!(lines[3].contains("the book at 0x20000000: [0x30000000, 0x77, unreadable"));
    assert!(lines[4].contains("the book vtable at 0x30000000"));
}

#[test]
fn a_crash_outside_the_book_call_adds_nothing() {
    assert!(lines_for(&facts(0x50000, Some(registers())), &memory()).is_empty());
}

#[test]
fn a_crash_without_registers_adds_nothing() {
    assert!(lines_for(&facts(FAULT_RVA, None), &memory()).is_empty());
}

#[test]
fn unreadable_memory_is_said_so_and_never_stops_the_report() {
    let lines = lines_for(&facts(FAULT_RVA, Some(registers())), &HashMap::new());
    assert_eq!(lines.len(), 5);
    assert!(lines[1].contains("player unreadable, book unreadable"));
    assert!(lines[3].contains("[unreadable, unreadable"));
}
