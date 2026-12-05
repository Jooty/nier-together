use crate::signal_replay::{
    SIGNAL_KEY_ACTION_ID_OFFSET, SIGNAL_KEY_BYTES, SIGNAL_STATE_HASH_OFFSET,
    SIGNAL_STATE_NAME_OFFSET, SIGNAL_STATE_READ_BYTES, SIGNAL_STATE_VALUE_OFFSET, SignalPost,
};
use crate::story_steps::ACTION_DONE_STATE_HASH;

/// One call of the game's action-state post, read in the hook: the map key's 16 bytes, the
/// state's hash, name pointer and value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservedPost {
    pub key: [u8; SIGNAL_KEY_BYTES],
    pub hash: u32,
    pub name: u64,
    pub value: i32,
    pub in_a_state_change: bool,
}

impl ObservedPost {
    pub fn from_bytes(
        key: [u8; SIGNAL_KEY_BYTES],
        state: &[u8; SIGNAL_STATE_READ_BYTES],
        in_a_state_change: bool,
    ) -> Self {
        Self {
            key,
            hash: u32_at(state, SIGNAL_STATE_HASH_OFFSET),
            name: u64::from_le_bytes(
                state[SIGNAL_STATE_NAME_OFFSET..SIGNAL_STATE_NAME_OFFSET + 8]
                    .try_into()
                    .unwrap_or_default(),
            ),
            value: u32_at(state, SIGNAL_STATE_VALUE_OFFSET).cast_signed(),
            in_a_state_change,
        }
    }

    pub fn sender(&self) -> u32 {
        u32_at(&self.key, SIGNAL_KEY_ACTION_ID_OFFSET)
    }

    /// A post is a signal to mirror when it is not the echo of a state change (the story-step
    /// stage mirrors those) and its sender is an action of a story-sorted class.
    pub fn is_told_by_the_host(&self, sender_is_story_sorted: bool) -> bool {
        sender_is_story_sorted
            && !self.in_a_state_change
            && self.sender() != 0
            && self.hash != ACTION_DONE_STATE_HASH
    }

    pub fn as_signal(&self) -> SignalPost {
        SignalPost {
            sender: self.sender(),
            hash: self.hash,
            value: self.value,
        }
    }
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap_or_default())
}
