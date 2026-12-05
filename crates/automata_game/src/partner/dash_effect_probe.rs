const BLUR_FOLLOWS_A_DASH_WITHIN_MILLIS: u64 = 1500;

pub const EFFECT_START_BY_IDS_FUNCTION_START: [u8; 8] =
    [0x48, 0x83, 0xEC, 0x28, 0x45, 0x33, 0xC9, 0x81];
pub const BLUR_BUFFER_FACTORY_START: [u8; 13] = [
    0x48, 0x83, 0xEC, 0x28, 0x48, 0x83, 0x79, 0x30, 0x50, 0x73, 0x0A, 0x33, 0xC9,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlurKind {
    Radial,
    Directional,
}

impl BlurKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Radial => "radial",
            Self::Directional => "directional",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartnerDashStart {
    pub body: usize,
    pub is_the_possessed_body: bool,
    pub model_id: i32,
    pub from_state: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlurBufferMade {
    pub kind: BlurKind,
    pub millis_since_partner_dash: Option<u64>,
    pub millis_since_own_dash: Option<u64>,
    pub inside_a_held_body_update: bool,
}

pub fn millis_since(now: u64, then: Option<u64>) -> Option<u64> {
    then.map(|then| now.saturating_sub(then))
}

pub fn blur_comes_with_a_dash(millis_since_dash: Option<u64>) -> bool {
    millis_since_dash.is_some_and(|millis| millis <= BLUR_FOLLOWS_A_DASH_WITHIN_MILLIS)
}

pub fn partner_dash_start_line(
    start: &PartnerDashStart,
    number: u32,
    at_most_a_minute: u32,
) -> String {
    format!(
        "partner dash: the partner body {:#X} started the dash state from state {:#X} (model id {:#X}, the possessed body: {}); what the dash puts on the screen is not known yet, see the blur and effect lines near this one (line {number}, at most {at_most_a_minute} a minute)",
        start.body,
        start.from_state,
        start.model_id,
        if start.is_the_possessed_body {
            "yes"
        } else {
            "no"
        },
    )
}

pub fn blur_buffer_line(made: &BlurBufferMade, number: u32, at_most_a_minute: u32) -> String {
    let after = |millis: Option<u64>| {
        millis.map_or_else(
            || "no dash seen".to_owned(),
            |millis| format!("{millis} ms after the last dash start"),
        )
    };
    let verdict = match (
        blur_comes_with_a_dash(made.millis_since_partner_dash),
        blur_comes_with_a_dash(made.millis_since_own_dash),
    ) {
        (true, true) => "both dashes are near",
        (true, false) => "it came with the partner body's dash",
        (false, true) => "it came with the hero's own dash",
        (false, false) => "no dash is near",
    };
    format!(
        "partner dash: a {} blur buffer was made, partner body: {}, hero: {}, {verdict}, a held body's update was running: {} (line {number}, at most {at_most_a_minute} a minute)",
        made.kind.label(),
        after(made.millis_since_partner_dash),
        after(made.millis_since_own_dash),
        if made.inside_a_held_body_update {
            "yes"
        } else {
            "no"
        },
    )
}

pub fn partner_body_effect_line(
    group: u32,
    index: u32,
    number: u32,
    at_most_a_minute: u32,
) -> String {
    format!(
        "partner dash: the partner body's update started the effect {group:#X}/{index:#X} (line {number}, at most {at_most_a_minute} a minute)"
    )
}
