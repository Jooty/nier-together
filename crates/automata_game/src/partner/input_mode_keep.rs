use crate::partner::BODY_UPDATE_INPUT_MODE_COPY_LEN;

const LOAD_EAX_FROM_A_GLOBAL: [u8; 2] = [0x8B, 0x05];
const LOAD_LEN: usize = 6;
const STORE_EAX_IN_THE_KEYBOARD_ENABLE: [u8; 6] = [0x89, 0x87, 0xC8, 0x13, 0x00, 0x00];
const STORE_EAX_IN_THE_MOUSE_ENABLE: [u8; 6] = [0x89, 0x87, 0xC4, 0x13, 0x00, 0x00];
const SOURCE_SWITCHED_OFF: u32 = 0;

/// The pad, mouse and keyboard source enables of one controller, in memory order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceEnables {
    pub pad: u32,
    pub mouse: u32,
    pub keyboard: u32,
}

impl SourceEnables {
    pub const fn from_words(words: [u32; 3]) -> Self {
        Self {
            pad: words[0],
            mouse: words[1],
            keyboard: words[2],
        }
    }

    /// The enables this controller's update should read: mouse and keyboard off for a held body's controller.
    pub fn for_the_update(self, controller_of_a_held_body: bool) -> Self {
        if controller_of_a_held_body {
            Self {
                pad: self.pad,
                mouse: SOURCE_SWITCHED_OFF,
                keyboard: SOURCE_SWITCHED_OFF,
            }
        } else {
            self
        }
    }
}

/// True when the bytes copy the input mode global into the body's keyboard and mouse enables.
pub fn body_update_copies_the_input_mode(
    found: &[u8; BODY_UPDATE_INPUT_MODE_COPY_LEN],
    copy_rva: u32,
    input_mode_rva: u32,
) -> bool {
    let displacement = i32::from_le_bytes([found[2], found[3], found[4], found[5]]);
    let loaded_rva = copy_rva
        .checked_add(LOAD_LEN as u32)
        .and_then(|after_load| after_load.checked_add_signed(displacement));
    found[0..2] == LOAD_EAX_FROM_A_GLOBAL
        && loaded_rva == Some(input_mode_rva)
        && found[6..12] == STORE_EAX_IN_THE_KEYBOARD_ENABLE
        && found[12..18] == STORE_EAX_IN_THE_MOUSE_ENABLE
}
