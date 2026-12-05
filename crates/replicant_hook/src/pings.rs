mod ping_state;

pub(crate) use ping_state::{
    PingView, note_display_size, ping_views, pings_enabled, set_pings_enabled, tick_pings,
};

const PING_KEY_VIRTUAL_CODE: u16 = 0x05;
const NAME_OF_THIS_PLAYERS_PINGS: &str = "You";
