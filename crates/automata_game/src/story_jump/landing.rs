use crate::event_follow::EventId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubPhaseTarget {
    pub name: &'static str,
    pub opening_event: Option<EventId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    NewGame,
    ChapterRecord(usize),
    SubPhaseAfterRecord {
        record: usize,
        sub_phase: SubPhaseTarget,
    },
    NotReady(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoryJump {
    pub id: u32,
    pub name: &'static str,
    pub landing: Landing,
}
