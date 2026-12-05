use crate::defeat::KILL_AREA_CATCHES_APART_FOR_A_NEW_FALL_MS;

/// Counts the falls of held bodies into kill areas. A body standing in a kill area is caught on
/// every hit loop, so catches close together count as one fall and only a fall earns a line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KillAreaFalls {
    last_catch_ms: Option<u64>,
    falls: u32,
}

impl KillAreaFalls {
    pub const fn new() -> Self {
        Self {
            last_catch_ms: None,
            falls: 0,
        }
    }

    /// The number of the fall this catch starts, or None while it continues the last one.
    pub fn note_catch(&mut self, now_ms: u64) -> Option<u32> {
        let continues = self.last_catch_ms.is_some_and(|last| {
            now_ms >= last && now_ms - last < KILL_AREA_CATCHES_APART_FOR_A_NEW_FALL_MS
        });
        self.last_catch_ms = Some(now_ms);
        if continues {
            return None;
        }
        self.falls = self.falls.saturating_add(1);
        Some(self.falls)
    }
}
