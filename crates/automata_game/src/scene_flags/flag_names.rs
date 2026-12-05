use crate::scene_flags::{MOST_SCENE_FLAG_NAME_BYTES, SCENE_FLAG_PREFIXES_KEPT_LOCAL};

pub fn flag_is_kept_local(name: &str) -> bool {
    SCENE_FLAG_PREFIXES_KEPT_LOCAL
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// A name the game's flag list can hold that is safe to send and to intern again: short, printable, no spaces.
pub fn flag_name_is_valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MOST_SCENE_FLAG_NAME_BYTES
        && name.bytes().all(|byte| byte.is_ascii_graphic())
}
