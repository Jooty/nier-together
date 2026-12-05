use std::path::{Path, PathBuf};

use automata_game::outfit_look::{
    LOOK_SLOT_COUNT, LookKind, REMEMBERED_LOOKS_FILE_NAME, SaveOutcome, inspect_remembered_looks,
    look_item_name, look_items, set_remembered_look,
};

pub const FROM_YOUR_SAVE_LABEL: &str = "From your save";
pub const HOST_HAS_NOT_TURNED_ON_TEXT: &str = "The host has not turned on outfits.";
pub const TURN_ON_ANY_OUTFIT_TEXT: &str =
    "Turn on \"Any outfit and accessory\" in Options to pick an outfit.";
pub const BROKEN_FILE_TEXT: &str =
    "The remembered outfits file cannot be read, so it is left alone.";
const CHARACTER_IDS_BY_SLOT: [&str; LOOK_SLOT_COUNT] = ["2b", "9s", "a2"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutfitOption {
    pub label: String,
    pub value: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutfitBlock {
    HostRuleOff,
    BrokenFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutfitChoice {
    pub slot: usize,
    pub kind: LookKind,
    pub options: Vec<OutfitOption>,
    pub selected: usize,
    pub block: Option<OutfitBlock>,
}

impl OutfitBlock {
    pub fn text(self, viewer_is_guest: bool) -> &'static str {
        match self {
            Self::HostRuleOff if viewer_is_guest => HOST_HAS_NOT_TURNED_ON_TEXT,
            Self::HostRuleOff => TURN_ON_ANY_OUTFIT_TEXT,
            Self::BrokenFile => BROKEN_FILE_TEXT,
        }
    }
}

impl OutfitChoice {
    pub fn selected_label(&self) -> &str {
        &self.options[self.selected].label
    }

    pub fn usable(&self) -> bool {
        self.block.is_none() && self.options.len() > 1
    }

    pub fn neighbour(&self, forward: bool) -> &OutfitOption {
        let count = self.options.len();
        let at = if forward {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        &self.options[at]
    }
}

pub fn remembered_path(game_dir: &Path) -> PathBuf {
    game_dir.join(REMEMBERED_LOOKS_FILE_NAME)
}

pub fn outfit_slot_of(character_id: &str) -> Option<usize> {
    CHARACTER_IDS_BY_SLOT
        .iter()
        .position(|id| *id == character_id)
}

pub fn item_label(id: i32) -> String {
    look_item_name(id).map_or_else(|| id.to_string(), str::to_owned)
}

pub const CHOSEN_LOOK_KINDS: [LookKind; 4] = [
    LookKind::Outfit,
    LookKind::Accessory,
    LookKind::Hair,
    LookKind::PodSkin,
];

pub fn look_choice(
    game_dir: &Path,
    slot: usize,
    kind: LookKind,
    host_rule_off: bool,
) -> OutfitChoice {
    let mut options = vec![OutfitOption {
        label: FROM_YOUR_SAVE_LABEL.to_owned(),
        value: None,
    }];
    options.extend(look_items(slot, kind).iter().map(|item| OutfitOption {
        label: item_label(item.id),
        value: Some(item.value),
    }));
    let mut choice = OutfitChoice {
        slot,
        kind,
        options,
        selected: 0,
        block: None,
    };
    if host_rule_off {
        choice.block = Some(OutfitBlock::HostRuleOff);
        return choice;
    }
    match inspect_remembered_looks(&remembered_path(game_dir)) {
        Ok(Some(looks)) => {
            let remembered = looks.slots[slot][kind.index()];
            choice.selected = choice
                .options
                .iter()
                .position(|option| option.value == remembered)
                .unwrap_or(0);
        }
        Ok(None) => {}
        Err(_) => choice.block = Some(OutfitBlock::BrokenFile),
    }
    choice
}

pub fn choose_look(
    game_dir: &Path,
    slot: usize,
    kind: LookKind,
    value: Option<i32>,
) -> Result<SaveOutcome, String> {
    set_remembered_look(&remembered_path(game_dir), slot, kind, value)
}
