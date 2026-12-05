#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingInputs {
    pub enabled: bool,
    pub connected: bool,
    pub in_play: bool,
    pub paused: bool,
    pub free: bool,
    pub window_focused: bool,
    pub menu_open: bool,
}

pub fn ping_cannot_be_shown_reason(inputs: &PingInputs) -> Option<&'static str> {
    if !inputs.enabled {
        return Some("turned off");
    }
    if !inputs.connected {
        return Some("no partner linked");
    }
    if !inputs.in_play {
        return Some("this game is not in play");
    }
    if inputs.paused {
        return Some("this game is paused or in a menu");
    }
    if !inputs.free {
        return Some("a scene holds this player");
    }
    None
}

pub fn ping_cannot_be_sent_reason(inputs: &PingInputs) -> Option<&'static str> {
    if let Some(reason) = ping_cannot_be_shown_reason(inputs) {
        return Some(reason);
    }
    if !inputs.window_focused {
        return Some("the game window has no focus");
    }
    if inputs.menu_open {
        return Some("the mod's menu is open");
    }
    None
}
