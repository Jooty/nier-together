use automata_game::address::{
    BGM_POST_FUNCTION, SOUND_POST_BY_NAME_FUNCTION, TIME_SYSTEM_GROUP_3_SCALE_OFFSET,
    TIME_SYSTEM_OTHER_SCALE_OFFSET, TIME_SYSTEM_POINTER_MAIN_ONLY,
};
use automata_game::exe::ExeVariant;
use automata_game::watch_pause::{PausePost, PauseSounds};

use crate::game_calls::GameCalls;

type PostByNameCall = unsafe extern "system" fn(*const u8, u32);
type BgmPostCall = unsafe extern "system" fn(*const u8, u32) -> u64;

impl GameCalls {
    pub fn post_pause_sounds(&self, sounds: PauseSounds) {
        for post in sounds.posts() {
            match post {
                PausePost::BgmMacro(name) => self.post_bgm(name.as_ptr().cast()),
                PausePost::ByName(name) => self.post_by_name(name.as_ptr().cast()),
            }
        }
    }

    /// The time system's group 3 and group 4 scales; None on Compat, where the pointer is not mapped.
    pub fn time_group_scales(&self) -> Option<[f32; 2]> {
        if self.variant == ExeVariant::Compat {
            return None;
        }
        let system = self.read_u64(TIME_SYSTEM_POINTER_MAIN_ONLY).ok()?;
        Some([
            self.read_f32_at(system + TIME_SYSTEM_GROUP_3_SCALE_OFFSET)
                .ok()?,
            self.read_f32_at(system + TIME_SYSTEM_OTHER_SCALE_OFFSET)
                .ok()?,
        ])
    }

    #[expect(unsafe_code, reason = "calls the game's sound post by name")]
    fn post_by_name(&self, name: *const u8) {
        // SAFETY: the address is the sound post by name of the verified build, which takes a
        // NUL-terminated name (static here) and the flags, and takes the sound lock itself; the
        // caller is the game thread, where the game's own pause machine posts these names.
        unsafe {
            core::mem::transmute::<usize, PostByNameCall>(
                self.address_of(SOUND_POST_BY_NAME_FUNCTION),
            )(name, 0);
        }
    }

    #[expect(unsafe_code, reason = "calls the game's music post")]
    fn post_bgm(&self, name: *const u8) {
        // SAFETY: the address is the music post of the verified build, which takes a
        // NUL-terminated macro or event name (static here) and the flags; the caller is the game
        // thread, where the game's own pause machine calls it.
        unsafe {
            core::mem::transmute::<usize, BgmPostCall>(self.address_of(BGM_POST_FUNCTION))(name, 0);
        }
    }
}
