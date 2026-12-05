use crate::signal_replay::{
    MOST_SIGNAL_NAMES_LEARNED, MOST_SIGNAL_SENDERS_LEARNED, MOST_SIGNALS_LOGGED, ObservedPost,
    SIGNAL_KEY_BYTES, SIGNAL_STATE_BUFFER_BYTES, SIGNAL_STATE_HASH_OFFSET,
    SIGNAL_STATE_NAME_OFFSET, SIGNAL_STATE_VALUE_OFFSET, SignalPost,
};

/// What the guest posts into its own action-state map for a signal the host told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignalReplay {
    pub key: [u8; SIGNAL_KEY_BYTES],
    pub hash: u32,
    pub name: u64,
    pub value: i32,
}

impl SignalReplay {
    pub fn state_bytes(&self) -> [u8; SIGNAL_STATE_BUFFER_BYTES] {
        let mut state = [0_u8; SIGNAL_STATE_BUFFER_BYTES];
        state[SIGNAL_STATE_HASH_OFFSET..SIGNAL_STATE_HASH_OFFSET + 4]
            .copy_from_slice(&self.hash.to_le_bytes());
        state[SIGNAL_STATE_NAME_OFFSET..SIGNAL_STATE_NAME_OFFSET + 8]
            .copy_from_slice(&self.name.to_le_bytes());
        state[SIGNAL_STATE_VALUE_OFFSET..SIGNAL_STATE_VALUE_OFFSET + 4]
            .copy_from_slice(&self.value.to_le_bytes());
        state
    }
}

/// The guest's learned senders: the map key of every action that posted on this copy (the game
/// builds it from its own scene objects, which only its own posts reveal) and the name pointer
/// of every state hash it posted.
#[derive(Debug, Clone, Default)]
pub struct SignalRelay {
    keys: Vec<(u32, [u8; SIGNAL_KEY_BYTES])>,
    names: Vec<(u32, u64)>,
    logged: Vec<(u32, u32)>,
}

impl SignalRelay {
    pub fn learn(&mut self, post: &ObservedPost) {
        let sender = post.sender();
        if sender != 0 {
            match self.keys.iter_mut().find(|(known, _)| *known == sender) {
                Some((_, key)) => *key = post.key,
                None => {
                    if self.keys.len() >= MOST_SIGNAL_SENDERS_LEARNED {
                        self.keys.remove(0);
                    }
                    self.keys.push((sender, post.key));
                }
            }
        }
        if post.name != 0 {
            match self.names.iter_mut().find(|(hash, _)| *hash == post.hash) {
                Some((_, name)) => *name = post.name,
                None => {
                    if self.names.len() >= MOST_SIGNAL_NAMES_LEARNED {
                        self.names.remove(0);
                    }
                    self.names.push((post.hash, post.name));
                }
            }
        }
    }

    pub fn forget_sender(&mut self, sender: u32) {
        self.keys.retain(|(known, _)| *known != sender);
    }

    pub fn forget_every_sender(&mut self) {
        self.keys.clear();
        self.logged.clear();
    }

    pub fn knows_sender(&self, sender: u32) -> bool {
        self.keys.iter().any(|(known, _)| *known == sender)
    }

    /// True the first time a (sender, hash) pair is seen since the last place change, up to a
    /// cap: the log shows each signal of a sub-phase once.
    pub fn is_new_for_the_log(&mut self, sender: u32, hash: u32) -> bool {
        if self.logged.contains(&(sender, hash)) {
            return false;
        }
        if self.logged.len() >= MOST_SIGNALS_LOGGED {
            return false;
        }
        self.logged.push((sender, hash));
        true
    }

    pub fn replay_of(&self, told: &SignalPost) -> Option<SignalReplay> {
        let (_, key) = self.keys.iter().find(|(known, _)| *known == told.sender)?;
        let name = self
            .names
            .iter()
            .find(|(hash, _)| *hash == told.hash)
            .map_or(0, |(_, name)| *name);
        Some(SignalReplay {
            key: *key,
            hash: told.hash,
            name,
            value: told.value,
        })
    }
}
