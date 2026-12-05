mod announced_lines;
mod attendance;
mod automata_net;
mod co_op_view;
mod flight_report;
mod held_players;
mod hub_ring_frame;
mod link_state;
mod load_signal;
mod local_play;
mod message_route;
mod partner_watch;
mod playing_event;
mod session_mode_view;
mod shown_players;
mod story_place;
mod watching;

#[cfg(windows)]
mod global;

pub use announced_lines::{
    push_announced_line, take_announced_lines_where, take_postable_announced_lines,
    take_postable_announced_lines_where,
};
pub use attendance::{local_unattended, set_local_unattended};
pub use automata_net::AutomataNet;
pub use co_op_view::{co_op_status_of, link_not_started_status};
pub use flight_report::{local_flight_report, set_local_flight_report};
pub use held_players::{held_arrival_joiners, held_arrivals_of, take_in_held_players};
pub use hub_ring_frame::{set_local_hub_ring, turned_by_the_local_ring};
pub use link_state::{AutomataLinkState, NetShared};
pub use load_signal::{
    HeardLoadSignal, is_snapshot_without_body, load_role_of, local_load_signal, partner_load_of,
    partner_place_of, player_load_of, set_local_load_signal, snapshot_without_body,
};
pub use local_play::{
    ReadinessPacer, game_has_played, local_free, local_in_play, note_the_game_has_played,
    readiness_of, set_local_free, set_local_in_play,
};
pub use message_route::{MessageRoute, route_of};
pub use partner_watch::{NetSharedExt, PartnerWatch};
pub use playing_event::{
    local_playing_event, partner_playing_event_of, partner_report_of, set_local_playing_event,
};
pub use session_mode_view::SessionModeExt;
pub use shown_players::ShownPlayersExt;
pub use story_place::{local_story_place, set_local_story_place};
pub use watching::{local_watching, set_local_watching};

#[cfg(windows)]
pub use global::{co_op_status, current_session_mode, handle, start_link};

const LINK_NOT_STARTED_TEXT: &str = "not started (the launcher gave no link port)";
const UNNAMED_PARTNER_TEXT: &str = "partner";
const READINESS_HEARTBEAT_MS: u64 = 1_000;
