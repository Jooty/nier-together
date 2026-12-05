use automata_game::address::{
    BODY_UPDATE_FUNCTION, BODY_UPDATE_INPUT_MODE_COPY, CONTROLLER_UPDATE_FUNCTION,
    KEYBOARD_AND_MOUSE_INPUT_MODE_VALUE,
};
use automata_game::exe::ExeVariant;
use automata_game::partner::{
    BODY_CONTROLLER_OFFSET, BODY_UPDATE_FUNCTION_START, CONTROLLER_KEYBOARD_ENABLE_OFFSET,
    CONTROLLER_MOUSE_ENABLE_OFFSET, CONTROLLER_PAD_ENABLE_OFFSET, CONTROLLER_UPDATE_FUNCTION_START,
    SourceEnables, body_update_copies_the_input_mode, code_starts_with,
};

const PAD_MODE: u32 = 0;
const KEYBOARD_AND_MOUSE_MODE: u32 = 1;
const SOURCE_ON: u32 = 1;
const SOURCE_OFF: u32 = 0;

const MAIN_EXE_COPY: [u8; 18] = [
    0x8B, 0x05, 0x39, 0x22, 0xFD, 0x00, 0x89, 0x87, 0xC8, 0x13, 0x00, 0x00, 0x89, 0x87, 0xC4, 0x13,
    0x00, 0x00,
];
const COMPAT_EXE_COPY: [u8; 18] = [
    0x8B, 0x05, 0x8D, 0x37, 0xFB, 0x00, 0x89, 0x87, 0xC8, 0x13, 0x00, 0x00, 0x89, 0x87, 0xC4, 0x13,
    0x00, 0x00,
];

fn copy_matches(variant: ExeVariant, bytes: &[u8; 18]) -> bool {
    body_update_copies_the_input_mode(
        bytes,
        BODY_UPDATE_INPUT_MODE_COPY.rva(variant),
        KEYBOARD_AND_MOUSE_INPUT_MODE_VALUE.rva(variant),
    )
}

struct FakeGame {
    input_mode_global: u32,
    hero: SourceEnables,
    held: SourceEnables,
}

impl FakeGame {
    fn in_mode(mode: u32) -> Self {
        Self {
            input_mode_global: mode,
            hero: SourceEnables::from_words([SOURCE_ON, 0, 0]),
            held: SourceEnables::from_words([SOURCE_ON, 0, 0]),
        }
    }

    fn body_updates_copy_the_global_into_the_enables(&mut self) {
        for enables in [&mut self.hero, &mut self.held] {
            enables.mouse = self.input_mode_global;
            enables.keyboard = self.input_mode_global;
        }
    }

    fn controller_updates_read_the_enables(&mut self) {
        self.hero = self.hero.for_the_update(false);
        self.held = self.held.for_the_update(true);
    }
}

#[test]
fn the_held_controllers_keyboard_and_mouse_are_off_after_the_copy_in_keyboard_and_mouse_mode() {
    let mut game = FakeGame::in_mode(KEYBOARD_AND_MOUSE_MODE);
    game.body_updates_copy_the_global_into_the_enables();
    game.controller_updates_read_the_enables();
    assert_eq!(game.held.mouse, SOURCE_OFF);
    assert_eq!(game.held.keyboard, SOURCE_OFF);
    assert_eq!(game.held.pad, SOURCE_ON);
}

#[test]
fn the_hero_controllers_enables_are_unchanged_in_keyboard_and_mouse_mode() {
    let mut game = FakeGame::in_mode(KEYBOARD_AND_MOUSE_MODE);
    game.body_updates_copy_the_global_into_the_enables();
    game.controller_updates_read_the_enables();
    assert_eq!(
        game.hero,
        SourceEnables::from_words([SOURCE_ON, KEYBOARD_AND_MOUSE_MODE, KEYBOARD_AND_MOUSE_MODE])
    );
}

#[test]
fn the_global_is_never_written_in_either_mode() {
    for mode in [PAD_MODE, KEYBOARD_AND_MOUSE_MODE] {
        let mut game = FakeGame::in_mode(mode);
        game.body_updates_copy_the_global_into_the_enables();
        game.controller_updates_read_the_enables();
        assert_eq!(game.input_mode_global, mode);
    }
}

#[test]
fn in_pad_mode_the_held_and_the_hero_controller_are_both_left_as_the_copy_made_them() {
    let mut game = FakeGame::in_mode(PAD_MODE);
    game.body_updates_copy_the_global_into_the_enables();
    let after_the_copy = game.hero;
    game.controller_updates_read_the_enables();
    assert_eq!(game.hero, after_the_copy);
    assert_eq!(game.held, after_the_copy);
}

#[test]
fn a_hold_frame_with_the_feed_cleared_still_has_the_held_controllers_keyboard_and_mouse_off() {
    let mut game = FakeGame::in_mode(KEYBOARD_AND_MOUSE_MODE);
    game.body_updates_copy_the_global_into_the_enables();
    game.controller_updates_read_the_enables();
    assert_eq!(
        (game.held.mouse, game.held.keyboard),
        (SOURCE_OFF, SOURCE_OFF)
    );
}

#[test]
fn a_controller_that_is_no_held_bodys_is_never_changed() {
    let enables =
        SourceEnables::from_words([SOURCE_ON, KEYBOARD_AND_MOUSE_MODE, KEYBOARD_AND_MOUSE_MODE]);
    assert_eq!(enables.for_the_update(false), enables);
}

#[test]
fn the_enables_are_read_in_memory_order_pad_mouse_keyboard() {
    assert_eq!(
        CONTROLLER_PAD_ENABLE_OFFSET + 4,
        CONTROLLER_MOUSE_ENABLE_OFFSET
    );
    assert_eq!(
        CONTROLLER_MOUSE_ENABLE_OFFSET + 4,
        CONTROLLER_KEYBOARD_ENABLE_OFFSET
    );
    let enables = SourceEnables::from_words([7, 8, 9]);
    assert_eq!((enables.pad, enables.mouse, enables.keyboard), (7, 8, 9));
}

#[test]
fn the_controller_update_is_picked_per_exe_and_matches_only_its_noted_start() {
    assert_eq!(CONTROLLER_UPDATE_FUNCTION.rva(ExeVariant::Main), 0x500FE0);
    assert_eq!(CONTROLLER_UPDATE_FUNCTION.rva(ExeVariant::Compat), 0x4FAAC0);
    let mut found = CONTROLLER_UPDATE_FUNCTION_START.to_vec();
    assert!(code_starts_with(&found, &CONTROLLER_UPDATE_FUNCTION_START));
    found[9] ^= 1;
    assert!(!code_starts_with(&found, &CONTROLLER_UPDATE_FUNCTION_START));
}

#[test]
fn the_copy_in_both_exes_is_the_noted_one() {
    assert!(copy_matches(ExeVariant::Main, &MAIN_EXE_COPY));
    assert!(copy_matches(ExeVariant::Compat, &COMPAT_EXE_COPY));
}

#[test]
fn a_copy_from_another_global_or_into_other_fields_does_not_match() {
    assert!(!copy_matches(ExeVariant::Main, &COMPAT_EXE_COPY));
    assert!(!copy_matches(ExeVariant::Compat, &MAIN_EXE_COPY));
    let mut other_field = MAIN_EXE_COPY;
    other_field[8] = 0xC0;
    assert!(!copy_matches(ExeVariant::Main, &other_field));
    let mut other_instruction = MAIN_EXE_COPY;
    other_instruction[0] = 0x8D;
    assert!(!copy_matches(ExeVariant::Main, &other_instruction));
}

#[test]
fn the_copy_writes_the_two_enables_the_hold_names() {
    let keyboard_enable = BODY_CONTROLLER_OFFSET + CONTROLLER_KEYBOARD_ENABLE_OFFSET;
    let mouse_enable = BODY_CONTROLLER_OFFSET + CONTROLLER_MOUSE_ENABLE_OFFSET;
    assert_eq!(MAIN_EXE_COPY[8..12], keyboard_enable.to_le_bytes());
    assert_eq!(MAIN_EXE_COPY[14..18], mouse_enable.to_le_bytes());
}

#[test]
fn the_body_update_and_its_copy_are_picked_per_exe() {
    let expected = [
        (BODY_UPDATE_FUNCTION, 0x42A190, 0x43CAD0),
        (BODY_UPDATE_INPUT_MODE_COPY, 0x42A1C5, 0x43CB05),
        (KEYBOARD_AND_MOUSE_INPUT_MODE_VALUE, 0x13FC404, 0x13F0298),
    ];
    for (address, main, compat) in expected {
        assert_eq!(address.rva(ExeVariant::Main), main);
        assert_eq!(address.rva(ExeVariant::Compat), compat);
    }
}

#[test]
fn the_body_update_start_matches_only_its_noted_bytes() {
    let mut found = BODY_UPDATE_FUNCTION_START.to_vec();
    assert!(code_starts_with(&found, &BODY_UPDATE_FUNCTION_START));
    found[2] ^= 1;
    assert!(!code_starts_with(&found, &BODY_UPDATE_FUNCTION_START));
}
