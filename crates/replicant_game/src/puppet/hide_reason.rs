#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PuppetHideReason {
    EventScene,
    BossFight,
    EventSceneAndBossFight,
}

impl PuppetHideReason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::EventScene => "an event scene plays",
            Self::BossFight => "the boss fight",
            Self::EventSceneAndBossFight => "an event scene plays during the boss fight",
        }
    }
}

pub fn puppet_hide_reason(event_scene: bool, boss_fight: bool) -> Option<PuppetHideReason> {
    match (event_scene, boss_fight) {
        (true, true) => Some(PuppetHideReason::EventSceneAndBossFight),
        (true, false) => Some(PuppetHideReason::EventScene),
        (false, true) => Some(PuppetHideReason::BossFight),
        (false, false) => None,
    }
}
