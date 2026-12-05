mod attendance_reading;
mod driver;
mod shared_machine;
mod skip_prompt_shown;

pub(crate) use attendance_reading::game_window_is_foreground;
pub use driver::{install, tick};
pub use shared_machine::{
    consult_the_event_machine_on_a_play, consult_the_event_machine_on_a_skip,
    event_pause_holds_the_clock, tell_the_event_machine_of_a_start,
    tell_the_event_machine_of_an_end,
};
pub use skip_prompt_shown::{set_host_pause_note_due, shown_skip_prompt};
