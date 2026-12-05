use crate::event_follow::{EventId, EventProgress};
use crate::load_gate::StoryPlace;
use crate::prologue_probes::EventTrace;

const FNV_OFFSET_BASIS: u32 = 0x811C_9DC5;
const FNV_PRIME: u32 = 0x0100_0193;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnEventAction {
    NotSteppedYet,
    SteppedMsAgo(u64),
}

#[derive(Debug, Clone, Copy)]
pub struct ActionStart<'a> {
    pub id: u32,
    pub class_name: &'a str,
    pub event: Option<EventId>,
    pub event_started_by_data_id_ms_ago: Option<u64>,
}

impl ActionStart<'_> {
    pub fn line(&self, place: &StoryPlace, now_ms: u64, trace: &EventTrace) -> String {
        let event = self
            .event
            .map_or(String::new(), |id| format!(" of {}", id.describe()));
        let by_data_id = self
            .event_started_by_data_id_ms_ago
            .map_or(String::new(), |ms| {
                format!(", this copy started that event by its DataId {ms} ms ago")
            });
        format!(
            "probe: action start id {:#010X} class {}{event}{by_data_id} at {} t={now_ms} ms; {}",
            self.id,
            self.class_name,
            place.describe(),
            trace.describe(now_ms)
        )
    }
}

pub fn sound_name_hash(name: &[u8]) -> u32 {
    name.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        hash.wrapping_mul(FNV_PRIME) ^ u32::from(byte.to_ascii_lowercase())
    })
}

pub fn sound_post_line(name: &str, now_ms: u64, trace: &EventTrace) -> String {
    format!(
        "probe: sound post by name {name:?} hash {:#010X} t={now_ms} ms; {}",
        sound_name_hash(name.as_bytes()),
        trace.describe(now_ms)
    )
}

pub fn flight_mode_line(
    mode: &str,
    caller_rva: Option<u32>,
    hero_state: Option<i32>,
    now_ms: u64,
) -> String {
    let caller = caller_rva.map_or("unknown".to_owned(), |rva| format!("{rva:#X}"));
    let state = hero_state.map_or("unread".to_owned(), |state| format!("{state:#X}"));
    format!(
        "probe: flight unit mode set to {mode} by the code at rva {caller}, hero state {state}, t={now_ms} ms"
    )
}

pub fn guest_event_start_line(id: EventId, own_action: OwnEventAction, now_ms: u64) -> String {
    let own = match own_action {
        OwnEventAction::NotSteppedYet => {
            "this copy's own script action for it has not stepped yet".to_owned()
        }
        OwnEventAction::SteppedMsAgo(ms) => {
            format!("this copy's own script action for it first stepped {ms} ms ago")
        }
    };
    format!(
        "probe: this copy starts {} by its DataId at t={now_ms} ms; {own}",
        id.describe()
    )
}

pub fn event_frame_line(
    progress: &EventProgress,
    pause_word: Option<i32>,
    hero_state: Option<i32>,
    now_ms: u64,
) -> String {
    let word = pause_word.map_or("unread".to_owned(), |word| format!("{word:#X}"));
    let state = hero_state.map_or("unread".to_owned(), |state| format!("{state:#X}"));
    format!(
        "probe: {} at frame {} of {}, event paused {}, pause word {word}, hero state {state}, t={now_ms} ms",
        progress.id.describe(),
        progress.frame,
        progress.last_frame,
        if progress.paused { "yes" } else { "no" },
    )
}
