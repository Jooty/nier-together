use std::path::PathBuf;

use crate::outfit_look::{
    LOOK_KIND_COUNT, LookKind, LookPicks, REMEMBERED_LOOKS_FILE_NAME, SaveOutcome, kind_key,
    read_remembered_looks, save_remembered_slot,
};

#[derive(Debug, Clone)]
pub struct LookMemory {
    path: Option<PathBuf>,
    loaded_slot: Option<usize>,
    pending: [Option<i32>; LOOK_KIND_COUNT],
    waiting_logged: bool,
}

impl LookMemory {
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            path: folder.map(|folder| folder.join(REMEMBERED_LOOKS_FILE_NAME)),
            loaded_slot: None,
            pending: [None; LOOK_KIND_COUNT],
            waiting_logged: false,
        }
    }

    pub fn session_ended(&mut self) {
        self.loaded_slot = None;
        self.pending = [None; LOOK_KIND_COUNT];
        self.waiting_logged = false;
    }

    pub fn load_for(&mut self, slot: usize) -> Vec<String> {
        if self.loaded_slot == Some(slot) {
            return Vec::new();
        }
        self.loaded_slot = Some(slot);
        self.waiting_logged = false;
        self.pending = [None; LOOK_KIND_COUNT];
        let Some(path) = &self.path else {
            return vec!["looks: nothing remembered, the game folder is not known".to_owned()];
        };
        let (looks, mut notes) = read_remembered_looks(path);
        let Some(looks) = looks else {
            if notes.is_empty() {
                notes.push("looks: nothing remembered yet, there is no file".to_owned());
            }
            return notes;
        };
        self.pending = looks.slots[slot];
        let count = self.pending.iter().flatten().count();
        notes.push(format!("looks: remembered {count} pick(s) for slot {slot}"));
        notes
    }

    pub fn seed(
        &mut self,
        slot: usize,
        picks: &mut LookPicks,
        allowed: bool,
        mut current_global: impl FnMut(LookKind) -> i32,
    ) -> Vec<String> {
        if self.loaded_slot != Some(slot) || self.pending.iter().all(Option::is_none) {
            return Vec::new();
        }
        if !allowed {
            if self.waiting_logged {
                return Vec::new();
            }
            self.waiting_logged = true;
            return vec![
                "looks: the remembered picks wait, the rule does not allow a look now".to_owned(),
            ];
        }
        let mut applied = Vec::new();
        for kind in LookKind::ALL {
            if let Some(value) = self.pending[kind.index()].take()
                && picks.picked(slot, kind).is_none()
            {
                picks.pick(slot, kind, Some(value), current_global(kind));
                applied.push(format!("{}={value}", kind_key(kind)));
            }
        }
        if applied.is_empty() {
            return Vec::new();
        }
        vec![format!(
            "looks: applied the remembered picks for slot {slot}: {}",
            applied.join(", ")
        )]
    }

    pub fn save_after_pick(&self, slot: usize, picks: &LookPicks) -> Option<String> {
        let path = self.path.as_ref()?;
        let values = LookKind::ALL.map(|kind| picks.picked(slot, kind));
        match save_remembered_slot(path, slot, values) {
            Ok(SaveOutcome::Written) => {
                Some(format!("looks: remembered the picks for slot {slot}"))
            }
            Ok(SaveOutcome::Unchanged) => None,
            Err(error) => Some(format!("looks: the picks were not remembered: {error}")),
        }
    }
}
