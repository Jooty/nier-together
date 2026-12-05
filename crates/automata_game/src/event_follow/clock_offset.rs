use crate::event_follow::{
    CLOCK_OFFSET_LOWEST_ROUND_TRIPS_AVERAGED, CLOCK_OFFSET_SAMPLES_KEPT, EventClockNote,
    MOST_ROUND_TRIP_TRUSTED_MS,
};

#[derive(Debug, Clone, Copy)]
struct OffsetSample {
    round_trip_ms: i64,
    partner_ahead_ms: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ClockOffset {
    samples: Vec<OffsetSample>,
}

impl ClockOffset {
    pub fn learn(&mut self, now_ms: u64, note: &EventClockNote) {
        if !note.carries_an_echo() {
            return;
        }
        let (Ok(now), Ok(echo_sent), Ok(echo_held), Ok(partner_sent)) = (
            i64::try_from(now_ms),
            i64::try_from(note.echo_sent_ms),
            i64::try_from(note.echo_held_ms),
            i64::try_from(note.sent_ms),
        ) else {
            return;
        };
        let round_trip_ms = (now - echo_sent) - echo_held;
        if !(0..=MOST_ROUND_TRIP_TRUSTED_MS).contains(&round_trip_ms) {
            return;
        }
        let partner_ahead_ms = (partner_sent - echo_held) - echo_sent - round_trip_ms / 2;
        self.samples.push(OffsetSample {
            round_trip_ms,
            partner_ahead_ms,
        });
        if self.samples.len() > CLOCK_OFFSET_SAMPLES_KEPT {
            self.samples.remove(0);
        }
    }

    pub fn partner_ahead_ms(&self) -> Option<i64> {
        let mut lowest: Vec<&OffsetSample> = self.samples.iter().collect();
        lowest.sort_by_key(|sample| sample.round_trip_ms);
        lowest.truncate(CLOCK_OFFSET_LOWEST_ROUND_TRIPS_AVERAGED);
        let count = i64::try_from(lowest.len())
            .ok()
            .filter(|&count| count > 0)?;
        Some(
            lowest
                .iter()
                .map(|sample| sample.partner_ahead_ms)
                .sum::<i64>()
                / count,
        )
    }

    pub fn round_trip_ms(&self) -> Option<i64> {
        self.samples.iter().map(|sample| sample.round_trip_ms).min()
    }
}
