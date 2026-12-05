/// The small JOIN dialog over home: the refusal of the last ticket tried, whether the field has been
/// given the focus yet, and whether the ticket came from a join link.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JoinDialog {
    pub refusal: Option<&'static str>,
    pub focused_once: bool,
    pub from_link: bool,
    pub game_id: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JoinOfferInputs {
    pub session_open: bool,
    pub session_closing: bool,
    pub game_missing: bool,
    pub game_running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOffer {
    Ready,
    LeaveFirst,
    StillClosing,
    GameMissing,
    GameRunning,
}

impl JoinOffer {
    pub fn from_inputs(inputs: JoinOfferInputs) -> Self {
        if inputs.session_open {
            Self::LeaveFirst
        } else if inputs.session_closing {
            Self::StillClosing
        } else if inputs.game_missing {
            Self::GameMissing
        } else if inputs.game_running {
            Self::GameRunning
        } else {
            Self::Ready
        }
    }

    pub fn note(self) -> &'static str {
        match self {
            Self::Ready => "Join this lobby?",
            Self::LeaveFirst => "You are in a lobby. Leave it to join this one.",
            Self::StillClosing => "Your last lobby is still closing. One moment.",
            Self::GameMissing => "That game was not found on this PC. Set its folder in Settings.",
            Self::GameRunning => "A game is running. Close it to join this lobby.",
        }
    }
}
