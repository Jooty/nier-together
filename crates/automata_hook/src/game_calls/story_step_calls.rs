use automata_game::address::{
    ACTION_STATE_MAP_OBJECT, ACTION_STATE_POST_FUNCTION, ENTITY_LAYOUTS_LIST_HEAD_VALUE,
    FIND_STORY_ACTION_BY_ID_FUNCTION, GameAddress, HAP_GOAL_LOCATION_ACTION_VFTABLE,
    SET_ACTION_STATE_BY_HASH_FUNCTION, STORY_HOST_OBJECT,
};
use automata_game::enemies::{
    ENTITY_LAYOUT_LEN, ENTITY_LAYOUTS_HEADER_LEN, MOST_ENTITY_LAYOUTS_LISTS_WALKED,
    MOST_ENTITY_LAYOUTS_READ_OF_ONE_LIST, layouts_header,
};
use automata_game::free_roam_scenes::{HAP_ACTION_COUNT_OFFSET, HAP_ACTION_LIST_OFFSET};
use automata_game::signal_replay::SignalReplay;
use automata_game::story_steps::{
    ACTION_DONE_STATE_HASH, ACTION_FLAGS_OFFSET, ACTION_STATE_HASH_OFFSET,
    ACTION_STATE_VALUE_OFFSET, ActionLook, ENEMY_SET_SPAWN_DELAY_STATE_HASH,
    ENEMY_SET_WAIT_STATE_HASH, GOAL_ACTION_TARGET_ENTRY_OFFSET, MOST_GOAL_ACTIONS_READ,
    MOST_STORY_GROUPS_READ, STORY_HOST_GROUP_COUNT_OFFSET, STORY_HOST_GROUP_LIST_OFFSET,
    SetStateLook, StepActionState, StepClassLookup, StepSort, TalkTargetEntry,
    entries_holding_the_handle, goal_action_is_running,
};

use crate::game_calls::GameCalls;

type FindActionById = unsafe extern "system" fn(usize, u32) -> usize;
type SetStateByHash = unsafe extern "system" fn(usize, u32, i32) -> u8;
type PostActionState = unsafe extern "system" fn(usize, *const u8, *const u8) -> u8;

impl GameCalls {
    /// This copy's story action with the id and its state; the caller is the game thread.
    pub fn look_at_story_action(&self, id: u32) -> ActionLook {
        let Some(action) = self.story_action_by_id(id) else {
            return ActionLook {
                id,
                state: None,
                value: 0,
            };
        };
        let flags = self.read_u32_at((action + ACTION_FLAGS_OFFSET) as u64).ok();
        ActionLook {
            id,
            state: flags.map(StepActionState::of_flags),
            value: self
                .read_i32_at((action + ACTION_STATE_VALUE_OFFSET) as u64)
                .unwrap_or_default(),
        }
    }

    /// Sets the story action with the id done while it runs (started, not done); the caller is
    /// the game thread. Gives whether the game took the change.
    pub fn set_story_action_done(&self, id: u32, value: i32) -> bool {
        let Some(action) = self.story_action_by_id(id) else {
            return false;
        };
        let running = self
            .read_u32_at((action + ACTION_FLAGS_OFFSET) as u64)
            .is_ok_and(|flags| StepActionState::of_flags(flags) == StepActionState::Running);
        running && self.set_state_by_hash(action, ACTION_DONE_STATE_HASH, value)
    }

    /// The target layout entry of every goal-location action that runs here; reads only.
    pub fn running_goal_targets(&self) -> Vec<u32> {
        let host = self.address_of(STORY_HOST_OBJECT) as u64;
        let goal_vftable = self.address_of(HAP_GOAL_LOCATION_ACTION_VFTABLE) as u64;
        let groups = self
            .read_u64_at(host + STORY_HOST_GROUP_LIST_OFFSET as u64)
            .unwrap_or(0);
        let group_count = self
            .read_u64_at(host + STORY_HOST_GROUP_COUNT_OFFSET as u64)
            .unwrap_or(0)
            .min(MOST_STORY_GROUPS_READ as u64);
        let mut targets = Vec::new();
        let mut actions_read = 0;
        for group_index in 0..group_count {
            let group = self.read_u64_at(groups + group_index * 8).unwrap_or(0);
            if groups == 0 || group == 0 {
                continue;
            }
            let list = self
                .read_u64_at(group + HAP_ACTION_LIST_OFFSET)
                .unwrap_or(0);
            let count = self
                .read_u32_at(group + HAP_ACTION_COUNT_OFFSET)
                .unwrap_or(0);
            if list == 0 {
                continue;
            }
            for action_index in 0..u64::from(count) {
                actions_read += 1;
                if actions_read > MOST_GOAL_ACTIONS_READ {
                    return targets;
                }
                let action = self.read_u64_at(list + action_index * 8).unwrap_or(0);
                if action == 0 || self.read_u64_at(action).ok() != Some(goal_vftable) {
                    continue;
                }
                let running = self
                    .read_u32_at(action + ACTION_FLAGS_OFFSET as u64)
                    .is_ok_and(goal_action_is_running);
                if let Ok(target) =
                    self.read_u32_at(action + GOAL_ACTION_TARGET_ENTRY_OFFSET as u64)
                    && running
                {
                    targets.push(target);
                }
            }
        }
        targets
    }

    /// The entity layouts entries that hold the entity with this handle; reads only.
    pub fn layout_entries_of_handle(&self, handle: u32) -> Vec<TalkTargetEntry> {
        let mut entries = Vec::new();
        let mut list = self.read_u64(ENTITY_LAYOUTS_LIST_HEAD_VALUE).unwrap_or(0);
        let mut lists = 0;
        while list != 0 && lists < MOST_ENTITY_LAYOUTS_LISTS_WALKED {
            let Some(header) = self
                .read_bytes_at(list, ENTITY_LAYOUTS_HEADER_LEN)
                .ok()
                .and_then(|bytes| layouts_header(&bytes))
            else {
                break;
            };
            lists += 1;
            if header.items != 0
                && (1..=MOST_ENTITY_LAYOUTS_READ_OF_ONE_LIST).contains(&header.count)
                && let Ok(items) =
                    self.read_bytes_at(header.items, header.count as usize * ENTITY_LAYOUT_LEN)
            {
                entries.extend(entries_holding_the_handle(header.id, &items, handle));
            }
            list = header.next;
        }
        entries
    }

    /// The state hash of this copy's story action with the id (none: not loaded here); the
    /// caller is the game thread.
    pub fn look_at_story_action_state(&self, id: u32) -> SetStateLook {
        SetStateLook {
            id,
            state_hash: self.story_action_by_id(id).and_then(|action| {
                self.read_u32_at((action + ACTION_STATE_HASH_OFFSET) as u64)
                    .ok()
            }),
        }
    }

    /// Moves the story action with the id from its wait to its spawn delay, the state the
    /// game's own enemy set takes when a body enters its area; the caller is the game thread.
    /// Gives whether the game took the change.
    pub fn start_enemy_set_spawn(&self, id: u32) -> bool {
        let Some(action) = self.story_action_by_id(id) else {
            return false;
        };
        let waits = self
            .read_u32_at((action + ACTION_STATE_HASH_OFFSET) as u64)
            .is_ok_and(|hash| hash == ENEMY_SET_WAIT_STATE_HASH);
        waits && self.set_state_by_hash(action, ENEMY_SET_SPAWN_DELAY_STATE_HASH, 0)
    }

    /// The sort of the class of this copy's story action with the id; None when no such action
    /// is loaded or its class is not in the table. The caller is the game thread.
    pub fn story_action_sort_of(&self, id: u32, lookup: &StepClassLookup) -> Option<StepSort> {
        let action = self.story_action_by_id(id)?;
        let vftable = usize::try_from(self.read_u64_at(action as u64).ok()?).ok()?;
        let rva =
            u32::try_from(vftable.checked_sub(self.address_of(GameAddress::new(0, 0)))?).ok()?;
        lookup.row_of_vftable_rva(rva).map(|row| row.sort)
    }

    #[expect(
        unsafe_code,
        reason = "calls the game's action-state post with a key and state this copy built"
    )]
    pub fn post_action_state(&self, replay: &SignalReplay) {
        let post = self.address_of(ACTION_STATE_POST_FUNCTION);
        let map = self.address_of(ACTION_STATE_MAP_OBJECT);
        let state = replay.state_bytes();
        // SAFETY: the address is the post of the verified build (its start was checked at
        // install); it takes the map object, a 16-byte key and a state whose fields it reads up
        // to +0x14, both copied into its own frame before it returns. The caller is the game
        // thread.
        unsafe {
            core::mem::transmute::<usize, PostActionState>(post)(
                map,
                replay.key.as_ptr(),
                state.as_ptr(),
            );
        }
    }

    #[expect(
        unsafe_code,
        reason = "calls the story host's find-by-id function of the game"
    )]
    fn story_action_by_id(&self, id: u32) -> Option<usize> {
        let find = self.address_of(FIND_STORY_ACTION_BY_ID_FUNCTION);
        let host = self.address_of(STORY_HOST_OBJECT);
        // SAFETY: the address is the story host's plain find-by-id walk of the verified build
        // (its start was checked at install); it takes the host object and a u32 id, only reads
        // the host's lists and returns an action pointer or 0. The caller is the game thread.
        let action = unsafe { core::mem::transmute::<usize, FindActionById>(find)(host, id) };
        (action != 0).then_some(action)
    }

    #[expect(
        unsafe_code,
        reason = "calls the game's set-state-by-hash wrapper of a story action"
    )]
    fn set_state_by_hash(&self, action: usize, hash: u32, value: i32) -> bool {
        let set = self.address_of(SET_ACTION_STATE_BY_HASH_FUNCTION);
        // SAFETY: the address is the setState wrapper of the verified build (its start was
        // checked at install); it takes a live action found by the game's own lookup, a state
        // hash and a value, and returns whether the state changed. The caller is the game thread.
        unsafe { core::mem::transmute::<usize, SetStateByHash>(set)(action, hash, value) != 0 }
    }
}
