use core::ffi::CStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseSounds {
    In,
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PausePost {
    BgmMacro(&'static CStr),
    ByName(&'static CStr),
}

impl PauseSounds {
    /// The game's own order: the music in first and the core last on the way in, the reverse out.
    pub fn posts(self) -> [PausePost; 2] {
        match self {
            Self::In => [
                PausePost::BgmMacro(c"BGM_EvPause_In"),
                PausePost::ByName(c"core_event_pause_in"),
            ],
            Self::Out => [
                PausePost::ByName(c"core_event_pause_out"),
                PausePost::BgmMacro(c"BGM_EvPause_Out"),
            ],
        }
    }
}
