use automata_proto::Message;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageRoute {
    Inbox,
    OwnHandler,
    Ignored,
}

pub fn route_of(message: &Message) -> MessageRoute {
    match message {
        Message::Teleport(_)
        | Message::EnemyRoster(_)
        | Message::EnemyHits(_)
        | Message::EnemyDefeated(_)
        | Message::EnemySpawned(_)
        | Message::EnemyGone(_)
        | Message::GeneratorStates(_)
        | Message::LiveGenerators(_)
        | Message::GeneratorAliveSet(_)
        | Message::GeneratorSpawnsAsk(_)
        | Message::SceneFlags(_)
        | Message::EnemyNote(_)
        | Message::SignalPost(_)
        | Message::Pickup(_)
        | Message::StoryMove(_)
        | Message::StoryAsk(_)
        | Message::StoryAskAnswer(_)
        | Message::EventStarted { .. }
        | Message::EventEnded { .. }
        | Message::EventAsk(_)
        | Message::HostSaved { .. }
        | Message::TalkAdvance { .. }
        | Message::BossVolley { .. }
        | Message::SkipAsk { .. }
        | Message::DefeatNote(_)
        | Message::StoryStepDone(_)
        | Message::StoryStepAsk(_)
        | Message::StoryStepAnswer(_)
        | Message::EventPause { .. }
        | Message::SessionJump(_)
        | Message::EventClock(_)
        | Message::WorldStop(_)
        | Message::WorldPing(_) => MessageRoute::Inbox,
        Message::State(_)
        | Message::Character(_)
        | Message::Look(_)
        | Message::LookRule { .. }
        | Message::BossWait { .. }
        | Message::PathInfo(_)
        | Message::EnemyLead(_) => MessageRoute::OwnHandler,
        // The launcher and the link layer answer these; the game has no use for them.
        Message::Hello(_)
        | Message::Welcome(_)
        | Message::Reject(_)
        | Message::Ping(_)
        | Message::Pong(_)
        | Message::Bye
        | Message::Member(_)
        | Message::MemberLeft { .. }
        | Message::Rules(_)
        | Message::MemberPings(_)
        | Message::LobbyReady(_)
        | Message::LobbyStart(_)
        | Message::LobbyCharacter(_)
        | Message::LobbySave(_)
        | Message::Readiness(_) => MessageRoute::Ignored,
    }
}
