mod character_hello;
mod codec;
mod message;
mod path_info;
mod player_state;

pub use automata_game::enemies::{
    EnemyHit, EnemyHits, EnemyId, EnemyNote, EnemyRosterPart, EnemySighting, EnemySpawn,
    GeneratorPhase, GeneratorState, GeneratorStates, LiveGenerators,
};
pub use automata_game::enemy_lead::{EnemyLead, EnemyPose, LeadTarget, QueuedStart};
pub use automata_game::event_follow::{EventAsk, EventAskWhat, EventClockNote, EventId};
pub use automata_game::load_gate::{LoadSignal, StoryPlace};
pub use automata_game::outfit_look::PlayerLook;
pub use automata_game::pickups::ItemPickup;
pub use automata_game::session_jump::SessionJumpOrder;
pub use automata_game::story_follow::{
    AskVerdict, StoryAsk, StoryAskAnswer, StoryMove, StoryRequest,
};
pub use automata_game::travel::TeleportRequest;
pub use character_hello::CharacterHello;
pub use codec::{decode, encode};
pub use kindred_wire::{
    BuildGate, GameReadiness, Hello, LobbyCharacter, LobbyReady, LobbyStart, MAX_MESSAGE_BYTES,
    Member, Ping, Pong, Reject, RejectReason, Welcome, WireError,
};
pub use message::Message;
pub use path_info::PathInfo;
pub use player_state::PlayerState;

use kindred_wire::{EnvPrefixes, InvitePrefixes};

pub const PROTOCOL_VERSION: u16 = 1044;
pub const NIER_ENV_PREFIXES: EnvPrefixes = EnvPrefixes {
    current: "NIERTOGETHER_",
    legacy: "NIER_COOP_",
};
pub const NIER_INVITE_PREFIXES: InvitePrefixes = InvitePrefixes {
    key: "rcn2",
    address: "rcn1",
};
pub const MAX_PLAYERS: u8 = 16;
pub const MAX_DISPLAY_NAME_BYTES: usize = 32;
pub const MAX_POSITION_ABS: f32 = 1_000_000.0;
pub const MAX_FACING_ABS_RADIANS: f32 = 16.0;
pub const MAX_SPEED: f32 = automata_game::partner::HIGHEST_SPEED_SENT;
pub const MAX_STATE_ID: u16 = automata_game::partner::HIGHEST_STATE_ID;
