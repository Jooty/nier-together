use serde::{Deserialize, Serialize};

use crate::scene_flags::{
    MOST_SCENE_FLAGS_SENT, SCENE_FLAG_PART_NAME_BYTES, flag_is_kept_local, flag_name_is_valid,
};

/// One part of the host's list of scene flag names; every part of one `round` makes the whole list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneFlagsPart {
    pub round: u32,
    pub part: u16,
    pub parts: u16,
    pub names: Vec<String>,
}

impl SceneFlagsPart {
    pub fn is_valid(&self) -> bool {
        self.parts > 0
            && self.part < self.parts
            && usize::from(self.parts) <= MOST_SCENE_FLAGS_SENT
            && name_bytes_of(&self.names) <= SCENE_FLAG_PART_NAME_BYTES
            && self
                .names
                .iter()
                .all(|name| flag_name_is_valid(name) && !flag_is_kept_local(name))
    }
}

/// The names cut into parts that each fit one message; an empty list gives no part.
pub fn parts_of(round: u32, names: &[String]) -> Vec<SceneFlagsPart> {
    let mut cuts: Vec<Vec<String>> = Vec::new();
    let mut used = 0;
    for name in names.iter().take(MOST_SCENE_FLAGS_SENT) {
        let size = name.len() + 1;
        if cuts.is_empty() || used + size > SCENE_FLAG_PART_NAME_BYTES {
            cuts.push(Vec::new());
            used = 0;
        }
        used += size;
        if let Some(cut) = cuts.last_mut() {
            cut.push(name.clone());
        }
    }
    let parts = u16::try_from(cuts.len()).unwrap_or(u16::MAX);
    cuts.into_iter()
        .enumerate()
        .map(|(index, names)| SceneFlagsPart {
            round,
            part: u16::try_from(index).unwrap_or(u16::MAX),
            parts,
            names,
        })
        .collect()
}

fn name_bytes_of(names: &[String]) -> usize {
    names.iter().map(|name| name.len() + 1).sum()
}
