use std::collections::BTreeSet;

use crate::enemies::{
    ENTITY_LAYOUT_ENTITY_HANDLE_OFFSET, ENTITY_LAYOUT_ID_OFFSET, ENTITY_LAYOUT_LEN,
};
use crate::story_steps::{ACTION_DONE_FLAG, ACTION_STARTED_FLAG, MOST_TALK_TARGETS_NAMED};

/// An entry of an entity layouts list that holds the entity a talk is aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkTargetEntry {
    pub list_id: u32,
    pub entry_id: u32,
}

/// The first running goal action whose target is one of the entries the talk is aimed at.
pub fn goal_the_talk_belongs_to(
    running_goal_targets: &[u32],
    entries: &[TalkTargetEntry],
) -> Option<u32> {
    entries
        .iter()
        .find_map(|entry| {
            running_goal_targets
                .iter()
                .find(|goal| **goal == entry.entry_id)
        })
        .copied()
}

/// The entries of one list's item bytes that hold the entity with this handle; a cut-off last entry is left out.
pub fn entries_holding_the_handle(list_id: u32, items: &[u8], handle: u32) -> Vec<TalkTargetEntry> {
    items
        .as_chunks::<ENTITY_LAYOUT_LEN>()
        .0
        .iter()
        .filter_map(|entry| {
            let held = u32_at(entry, ENTITY_LAYOUT_ENTITY_HANDLE_OFFSET)?;
            let entry_id = u32_at(entry, ENTITY_LAYOUT_ID_OFFSET)?;
            (held == handle).then_some(TalkTargetEntry { list_id, entry_id })
        })
        .collect()
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

pub fn goal_action_is_running(flags: u32) -> bool {
    flags & ACTION_STARTED_FLAG != 0 && flags & ACTION_DONE_FLAG == 0
}

/// Names each talk target the guest's copy left to the host once, so a held button does not flood the log.
#[derive(Debug, Clone, Default)]
pub struct TalkLeftNamed {
    named: BTreeSet<u32>,
}

impl TalkLeftNamed {
    pub fn is_new(&mut self, goal_target: u32) -> bool {
        self.named.len() < MOST_TALK_TARGETS_NAMED && self.named.insert(goal_target)
    }

    pub fn forget_all(&mut self) {
        self.named.clear();
    }
}

pub fn talk_gate_on_line() -> String {
    "story talks: on, the guest's talk with a person a running goal points at is left to the host"
        .to_owned()
}

pub fn talk_gate_hook_missing_line(address: u64) -> String {
    format!("story talks: the talk post at {address:#X} does not start as noted, not hooked")
}

pub fn talk_left_to_the_host_line(goal_target: u32, entries: &[TalkTargetEntry]) -> String {
    let lists: Vec<String> = entries
        .iter()
        .map(|entry| format!("{:#X}/{}", entry.list_id, entry.entry_id))
        .collect();
    format!(
        "story talks: the guest's talk left to the host, a running goal points at layout entry {goal_target} (lists/entries of the person: {})",
        lists.join(", ")
    )
}
