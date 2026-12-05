use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use replicant_proto::EnemyId;

const MOST_COPIES_LISTED_PER_LINE: usize = 8;

static COPY_ADDRESSES: LazyLock<Mutex<BTreeMap<EnemyId, u64>>> = LazyLock::new(Mutex::default);

pub(super) fn record_copy(id: EnemyId, actor: u64) {
    COPY_ADDRESSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id, actor);
}

pub(super) fn forget_copies() {
    COPY_ADDRESSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

pub(super) fn copy_address(id: EnemyId) -> Option<u64> {
    COPY_ADDRESSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&id)
        .copied()
}

pub(crate) fn existing_copies_line() -> Option<String> {
    let copies = COPY_ADDRESSES
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if copies.is_empty() {
        return None;
    }
    let listed: Vec<String> = copies
        .iter()
        .take(MOST_COPIES_LISTED_PER_LINE)
        .map(|(id, actor)| format!("{}:{} at {actor:#x}", id.group, id.ordinal))
        .collect();
    Some(format!(
        "fight stream: the host's entry is about to run here with {} copies of this window made by the mod already: {}",
        copies.len(),
        listed.join(", ")
    ))
}
