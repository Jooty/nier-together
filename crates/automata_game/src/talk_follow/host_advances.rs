/// Counts the host's advances of a talk; the count is told to the watching guest.
#[derive(Debug, Default)]
pub struct HostTalkAdvances {
    count: u32,
}

impl HostTalkAdvances {
    /// The count to tell when this frame held an advance press while a talk was open.
    pub fn frame(&mut self, advance_seen: bool) -> Option<u32> {
        if !advance_seen {
            return None;
        }
        self.count = self.count.wrapping_add(1);
        Some(self.count)
    }
}
