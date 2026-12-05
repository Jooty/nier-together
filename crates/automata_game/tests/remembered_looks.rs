use std::fs;
use std::path::PathBuf;

use automata_game::outfit_look::{
    LookKind, LookMemory, LookPicks, REMEMBERED_LOOKS_FILE_NAME, RememberedLooks, SaveOutcome,
    inspect_remembered_looks, parse_remembered_looks, read_remembered_looks, save_remembered_slot,
    set_remembered_look, write_remembered_looks,
};

const TWO_B: usize = 0;
const NINE_S: usize = 1;
const A2: usize = 2;
const SAVED_OUTFIT: i32 = 0;
const SAVED_ACCESSORY: i32 = 5;

fn scratch_folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-scratch/remembered_looks")
        .join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("scratch folder");
    folder
}

fn values(outfit: Option<i32>, accessory: Option<i32>) -> [Option<i32>; 6] {
    [outfit, accessory, None, None, None, None]
}

#[test]
fn what_is_written_reads_back_the_same() {
    let mut looks = RememberedLooks::default();
    looks.slots[TWO_B] = [Some(2), Some(9), Some(4), Some(1), Some(2), Some(1)];
    looks.slots[A2] = values(Some(1), None);
    let (parsed, notes) = parse_remembered_looks(&write_remembered_looks(&looks));
    assert_eq!(parsed, looks);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_broken_file_is_ignored_with_one_line() {
    let (looks, notes) = parse_remembered_looks("[2b\noutfit = ");
    assert_eq!(looks, RememberedLooks::default());
    assert_eq!(notes.len(), 1);
}

#[test]
fn an_empty_file_holds_nothing_and_says_nothing() {
    let (looks, notes) = parse_remembered_looks("");
    assert_eq!(looks, RememberedLooks::default());
    assert!(notes.is_empty());
}

#[test]
fn unknown_characters_keys_and_ids_are_dropped_one_line_each() {
    let text = "[2b]\noutfit = 2\ncape = 3\nhair = 99\naccessory = \"x\"\n[9s]\nhair = 3\n[zz]\noutfit = 1\n";
    let (looks, notes) = parse_remembered_looks(text);
    let mut expected = RememberedLooks::default();
    expected.slots[TWO_B] = values(Some(2), None);
    assert_eq!(looks, expected);
    assert_eq!(notes.len(), 5, "{notes:?}");
}

#[test]
fn a_missing_file_reads_as_none() {
    let folder = scratch_folder("missing");
    let (looks, notes) = read_remembered_looks(&folder.join(REMEMBERED_LOOKS_FILE_NAME));
    assert!(looks.is_none());
    assert!(notes.is_empty());
}

#[test]
fn two_writers_on_one_file_keep_each_others_character() {
    let folder = scratch_folder("two_writers");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    assert_eq!(
        save_remembered_slot(&path, TWO_B, values(Some(2), None)),
        Ok(SaveOutcome::Written)
    );
    assert_eq!(
        save_remembered_slot(&path, A2, values(Some(1), Some(9))),
        Ok(SaveOutcome::Written)
    );
    let (looks, _) = read_remembered_looks(&path);
    let looks = looks.expect("file");
    assert_eq!(looks.slots[TWO_B], values(Some(2), None));
    assert_eq!(looks.slots[A2], values(Some(1), Some(9)));
    let leftovers = fs::read_dir(&folder).expect("dir").count();
    assert_eq!(leftovers, 1);
}

#[test]
fn saving_what_is_already_there_writes_nothing() {
    let folder = scratch_folder("unchanged");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    assert_eq!(
        save_remembered_slot(&path, TWO_B, values(None, None)),
        Ok(SaveOutcome::Unchanged)
    );
    assert!(!path.exists());
    save_remembered_slot(&path, TWO_B, values(Some(2), None)).expect("first");
    assert_eq!(
        save_remembered_slot(&path, TWO_B, values(Some(2), None)),
        Ok(SaveOutcome::Unchanged)
    );
}

#[test]
fn a_write_failure_is_an_error_and_nothing_else_changes() {
    let folder = scratch_folder("no_folder").join("not_there");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    assert!(save_remembered_slot(&path, TWO_B, values(Some(2), None)).is_err());
}

#[test]
fn a_remembered_pick_with_the_rule_off_is_not_applied_and_the_file_is_unchanged() {
    let folder = scratch_folder("rule_off");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    save_remembered_slot(&path, TWO_B, values(Some(2), Some(9))).expect("write");
    let before = fs::read_to_string(&path).expect("read");
    let mut memory = LookMemory::new(Some(folder));
    let mut picks = LookPicks::default();
    memory.load_for(TWO_B);
    let lines = memory.seed(TWO_B, &mut picks, false, |_| SAVED_OUTFIT);
    assert_eq!(lines.len(), 1);
    assert!(
        memory
            .seed(TWO_B, &mut picks, false, |_| SAVED_OUTFIT)
            .is_empty()
    );
    assert_eq!(picks.wanted_look(TWO_B, false).outfit_variant, u8::MAX);
    assert_eq!(picks.picked(TWO_B, LookKind::Outfit), None);
    assert_eq!(fs::read_to_string(&path).expect("read"), before);
}

#[test]
fn turning_the_rule_on_applies_the_remembered_picks() {
    let folder = scratch_folder("rule_on");
    save_remembered_slot(
        &folder.join(REMEMBERED_LOOKS_FILE_NAME),
        TWO_B,
        values(Some(2), Some(9)),
    )
    .expect("write");
    let mut memory = LookMemory::new(Some(folder));
    let mut picks = LookPicks::default();
    memory.load_for(TWO_B);
    memory.seed(TWO_B, &mut picks, false, |_| SAVED_OUTFIT);
    memory.seed(TWO_B, &mut picks, true, |_| SAVED_OUTFIT);
    assert_eq!(picks.wanted(TWO_B, LookKind::Outfit, true), Some(2));
    assert_eq!(picks.wanted(TWO_B, LookKind::Accessory, true), Some(9));
    assert_eq!(picks.wanted(TWO_B, LookKind::Outfit, false), None);
}

#[test]
fn the_end_of_a_session_puts_the_saves_look_back_after_a_remembered_pick() {
    let folder = scratch_folder("restore");
    save_remembered_slot(
        &folder.join(REMEMBERED_LOOKS_FILE_NAME),
        TWO_B,
        values(Some(2), Some(9)),
    )
    .expect("write");
    let mut memory = LookMemory::new(Some(folder));
    let mut picks = LookPicks::default();
    memory.load_for(TWO_B);
    memory.seed(TWO_B, &mut picks, true, |kind| match kind {
        LookKind::Accessory => SAVED_ACCESSORY,
        _ => SAVED_OUTFIT,
    });
    picks.end_session();
    memory.session_ended();
    let targets = picks.take_targets(TWO_B, true);
    assert_eq!(targets[LookKind::Outfit.index()], Some(SAVED_OUTFIT));
    assert_eq!(targets[LookKind::Accessory.index()], Some(SAVED_ACCESSORY));
}

#[test]
fn a_pick_made_now_is_remembered_for_its_character_only() {
    let folder = scratch_folder("pick_saved");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    save_remembered_slot(&path, NINE_S, values(Some(1), None)).expect("write");
    let memory = LookMemory::new(Some(folder));
    let mut picks = LookPicks::default();
    picks.pick(TWO_B, LookKind::Outfit, Some(3), SAVED_OUTFIT);
    assert!(memory.save_after_pick(TWO_B, &picks).is_some());
    assert!(memory.save_after_pick(TWO_B, &picks).is_none());
    let looks = read_remembered_looks(&path).0.expect("file");
    assert_eq!(looks.slots[TWO_B], values(Some(3), None));
    assert_eq!(looks.slots[NINE_S], values(Some(1), None));
}

#[test]
fn a_new_session_loads_the_file_again() {
    let folder = scratch_folder("reload");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    let mut memory = LookMemory::new(Some(folder));
    assert_eq!(memory.load_for(TWO_B).len(), 1);
    assert!(memory.load_for(TWO_B).is_empty());
    save_remembered_slot(&path, TWO_B, values(Some(2), None)).expect("write");
    memory.session_ended();
    let mut picks = LookPicks::default();
    memory.load_for(TWO_B);
    memory.seed(TWO_B, &mut picks, true, |_| SAVED_OUTFIT);
    assert_eq!(picks.picked(TWO_B, LookKind::Outfit), Some(2));
}

#[test]
fn clearing_one_outfit_keeps_the_other_kinds_and_characters() {
    let path = scratch_folder("clear_one").join(REMEMBERED_LOOKS_FILE_NAME);
    save_remembered_slot(&path, TWO_B, values(Some(2), Some(SAVED_ACCESSORY))).expect("saved");
    save_remembered_slot(&path, A2, values(Some(1), None)).expect("saved");
    assert_eq!(
        set_remembered_look(&path, TWO_B, LookKind::Outfit, None),
        Ok(SaveOutcome::Written)
    );
    let looks = inspect_remembered_looks(&path)
        .expect("readable")
        .expect("file");
    assert_eq!(looks.slots[TWO_B], values(None, Some(SAVED_ACCESSORY)));
    assert_eq!(looks.slots[A2], values(Some(1), None));
}

#[test]
fn setting_one_outfit_keeps_the_other_kinds_and_characters() {
    let path = scratch_folder("set_one").join(REMEMBERED_LOOKS_FILE_NAME);
    save_remembered_slot(&path, TWO_B, values(Some(2), Some(SAVED_ACCESSORY))).expect("saved");
    save_remembered_slot(&path, NINE_S, values(Some(1), None)).expect("saved");
    assert_eq!(
        set_remembered_look(&path, TWO_B, LookKind::Outfit, Some(3)),
        Ok(SaveOutcome::Written)
    );
    let looks = inspect_remembered_looks(&path)
        .expect("readable")
        .expect("file");
    assert_eq!(looks.slots[TWO_B], values(Some(3), Some(SAVED_ACCESSORY)));
    assert_eq!(looks.slots[NINE_S], values(Some(1), None));
}

#[test]
fn setting_the_same_outfit_or_clearing_nothing_changes_nothing() {
    let folder = scratch_folder("set_same");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    assert_eq!(
        set_remembered_look(&path, TWO_B, LookKind::Outfit, None),
        Ok(SaveOutcome::Unchanged)
    );
    assert!(!path.exists());
    set_remembered_look(&path, TWO_B, LookKind::Outfit, Some(2)).expect("written");
    assert_eq!(
        set_remembered_look(&path, TWO_B, LookKind::Outfit, Some(2)),
        Ok(SaveOutcome::Unchanged)
    );
    assert_eq!(
        set_remembered_look(&path, NINE_S, LookKind::Outfit, None),
        Ok(SaveOutcome::Unchanged)
    );
}

#[test]
fn an_outfit_the_character_is_not_offered_is_refused() {
    let folder = scratch_folder("set_not_offered");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    assert!(set_remembered_look(&path, NINE_S, LookKind::Outfit, Some(3)).is_err());
    assert!(!path.exists());
}

#[test]
fn setting_leaves_a_broken_file_alone() {
    let folder = scratch_folder("set_broken");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    fs::write(&path, "[2b\noutfit = ").expect("written");
    assert!(set_remembered_look(&path, TWO_B, LookKind::Outfit, Some(2)).is_err());
    assert!(set_remembered_look(&path, TWO_B, LookKind::Outfit, None).is_err());
    assert_eq!(fs::read_to_string(&path).expect("read"), "[2b\noutfit = ");
}

#[test]
fn setting_keeps_other_tables_in_the_file() {
    let folder = scratch_folder("set_foreign");
    let path = folder.join(REMEMBERED_LOOKS_FILE_NAME);
    fs::write(&path, "[2b]\noutfit = 2\n[zz]\noutfit = 1\n").expect("written");
    set_remembered_look(&path, TWO_B, LookKind::Outfit, None).expect("cleared");
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        "[zz]\noutfit = 1\n"
    );
}
