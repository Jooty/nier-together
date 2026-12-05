#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PingInputs {
    pub enabled: bool,
    pub connected: bool,
    pub in_play: bool,
    pub event_scene: bool,
    pub world_frozen: bool,
    pub menu_open: bool,
    pub window_focused: bool,
    pub overlay_has_keyboard: bool,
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
    if inputs.event_scene {
        return Some("a cutscene is playing");
    }
    if inputs.world_frozen {
        return Some("the world is frozen");
    }
    if inputs.menu_open {
        return Some("a menu is open");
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
    if inputs.overlay_has_keyboard {
        return Some("the mod's menu has the keyboard");
    }
    None
}
