use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::enemies::{
    EnemyId, FALLBACK_ENEMIES_ARE_TOLD_AGAIN_AFTER_MS, FALLBACK_ENEMIES_IN_ONE_NOTE,
    FALLBACK_NOTE_LASTS_MS, FALLBACK_PAIRS_WITHIN_METRES, HIGHEST_SPAWN_COORDINATE_ABS,
    MOST_FALLBACK_ENEMIES_KEPT, is_enemy_object_id,
};

/// One enemy of the host that no layout entry or generator names: its object id, the number the
/// host gave it among its own enemies of that object, where it stands, and whether it is the host's
/// only enemy of that object.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FallbackEnemy {
    pub object_id: u32,
    pub serial: u32,
    pub position: [f32; 3],
    pub only_one: bool,
}

/// An enemy of this copy that no layout entry or generator names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FallbackCandidate {
    pub handle: u32,
    pub object_id: u32,
    pub position: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairedBy {
    OnlyOneOfItsObject,
    Nearest,
}

/// An enemy of this copy that was just named by the host's fallback id.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NewFallbackPair {
    pub handle: u32,
    pub id: EnemyId,
    pub by: PairedBy,
    pub metres: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FallbackStep {
    pub ids: Vec<(u32, EnemyId)>,
    pub new_pairs: Vec<NewFallbackPair>,
    pub notes: Vec<Vec<FallbackEnemy>>,
}

/// The host's side: gives each of its unnamed enemies a number per object id and tells them.
#[derive(Debug, Clone, Default)]
pub struct FallbackHost {
    numbered: HashMap<u32, (u32, u32)>,
    next_serial: HashMap<u32, u32>,
    told_at_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct HeardFallback {
    enemy: FallbackEnemy,
    heard_at_ms: u64,
}

/// The guest's side: pairs each of its unnamed enemies with one the host told, by object id and
/// place, and keeps the pair for as long as its enemy stands.
#[derive(Debug, Clone, Default)]
pub struct FallbackGuest {
    heard: BTreeMap<(u32, u32), HeardFallback>,
    paired: HashMap<u32, (u32, u32)>,
}

impl FallbackEnemy {
    pub fn id(&self) -> EnemyId {
        EnemyId::Fallback {
            object_id: self.object_id,
            serial: self.serial,
        }
    }

    pub fn is_valid(&self) -> bool {
        is_enemy_object_id(self.object_id)
            && self
                .position
                .iter()
                .all(|axis| axis.is_finite() && axis.abs() <= HIGHEST_SPAWN_COORDINATE_ABS)
    }
}

impl FallbackCandidate {
    fn metres_to(&self, position: [f32; 3]) -> f32 {
        let [x, y, z] = self.position;
        let (dx, dy, dz) = (x - position[0], y - position[1], z - position[2]);
        (dx * dx + dy * dy + dz * dz).sqrt()
    }
}

impl PairedBy {
    pub fn label(self) -> &'static str {
        match self {
            Self::OnlyOneOfItsObject => "the only one of its object id on both copies",
            Self::Nearest => "the nearest of its object id",
        }
    }
}

impl FallbackHost {
    /// Numbers every candidate (a handle keeps its number while it stands) and, when one is new
    /// or the last tell is old, the notes that tell all of them.
    pub fn step(&mut self, now_ms: u64, candidates: &[FallbackCandidate]) -> FallbackStep {
        let standing: HashSet<u32> = candidates
            .iter()
            .map(|candidate| candidate.handle)
            .collect();
        self.numbered.retain(|handle, _| standing.contains(handle));
        let mut any_new = false;
        let mut ids = Vec::new();
        let mut told = Vec::new();
        for candidate in candidates.iter().take(MOST_FALLBACK_ENEMIES_KEPT) {
            let is_new = !self.numbered.contains_key(&candidate.handle);
            let (object_id, serial) = *self.numbered.entry(candidate.handle).or_insert_with(|| {
                let next = self.next_serial.entry(candidate.object_id).or_insert(0);
                let serial = *next;
                *next = next.wrapping_add(1);
                (candidate.object_id, serial)
            });
            any_new |= is_new;
            ids.push((candidate.handle, EnemyId::Fallback { object_id, serial }));
            told.push(FallbackEnemy {
                object_id,
                serial,
                position: candidate.position,
                only_one: candidates
                    .iter()
                    .filter(|other| other.object_id == candidate.object_id)
                    .count()
                    == 1,
            });
        }
        let is_due = any_new
            || self.told_at_ms.is_none_or(|at_ms| {
                now_ms.saturating_sub(at_ms) >= FALLBACK_ENEMIES_ARE_TOLD_AGAIN_AFTER_MS
            });
        let notes = if is_due && !told.is_empty() {
            self.told_at_ms = Some(now_ms);
            told.chunks(FALLBACK_ENEMIES_IN_ONE_NOTE)
                .map(<[FallbackEnemy]>::to_vec)
                .collect()
        } else {
            Vec::new()
        };
        FallbackStep {
            ids,
            new_pairs: Vec::new(),
            notes,
        }
    }

    pub fn forget(&mut self) {
        self.numbered.clear();
        self.next_serial.clear();
        self.told_at_ms = None;
    }
}

impl FallbackGuest {
    pub fn hear(&mut self, now_ms: u64, enemies: &[FallbackEnemy]) {
        for enemy in enemies.iter().filter(|enemy| enemy.is_valid()) {
            let key = (enemy.object_id, enemy.serial);
            if self.heard.len() >= MOST_FALLBACK_ENEMIES_KEPT && !self.heard.contains_key(&key) {
                continue;
            }
            self.heard.insert(
                key,
                HeardFallback {
                    enemy: *enemy,
                    heard_at_ms: now_ms,
                },
            );
        }
    }

    /// Keeps the pairs whose enemy still stands and pairs the rest: a host enemy that is the only
    /// one of its object id pairs with this copy's only one at any distance; the others pair
    /// nearest first within the pairing distance.
    pub fn step(&mut self, now_ms: u64, candidates: &[FallbackCandidate]) -> FallbackStep {
        let standing: HashSet<u32> = candidates
            .iter()
            .map(|candidate| candidate.handle)
            .collect();
        self.paired.retain(|handle, _| standing.contains(handle));
        let taken: HashSet<(u32, u32)> = self.paired.values().copied().collect();
        self.heard.retain(|key, heard| {
            taken.contains(key) || now_ms.saturating_sub(heard.heard_at_ms) < FALLBACK_NOTE_LASTS_MS
        });
        let unpaired: Vec<&FallbackCandidate> = candidates
            .iter()
            .filter(|candidate| !self.paired.contains_key(&candidate.handle))
            .collect();
        let mut options = Vec::new();
        for (key, heard) in self.heard.iter().filter(|(key, _)| !taken.contains(*key)) {
            let of_object: Vec<&&FallbackCandidate> = unpaired
                .iter()
                .filter(|candidate| candidate.object_id == key.0)
                .collect();
            let only_one = heard.enemy.only_one && of_object.len() == 1;
            for candidate in of_object {
                let metres = candidate.metres_to(heard.enemy.position);
                if only_one {
                    options.push((
                        0u8,
                        metres,
                        *key,
                        candidate.handle,
                        PairedBy::OnlyOneOfItsObject,
                    ));
                } else if metres <= FALLBACK_PAIRS_WITHIN_METRES {
                    options.push((1u8, metres, *key, candidate.handle, PairedBy::Nearest));
                }
            }
        }
        options.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut new_pairs = Vec::new();
        let mut used_keys = HashSet::new();
        for (_, metres, key, handle, by) in options {
            if used_keys.contains(&key) || self.paired.contains_key(&handle) {
                continue;
            }
            used_keys.insert(key);
            self.paired.insert(handle, key);
            new_pairs.push(NewFallbackPair {
                handle,
                id: EnemyId::Fallback {
                    object_id: key.0,
                    serial: key.1,
                },
                by,
                metres,
            });
        }
        let ids = candidates
            .iter()
            .filter_map(|candidate| {
                self.paired
                    .get(&candidate.handle)
                    .map(|(object_id, serial)| {
                        (
                            candidate.handle,
                            EnemyId::Fallback {
                                object_id: *object_id,
                                serial: *serial,
                            },
                        )
                    })
            })
            .collect();
        FallbackStep {
            ids,
            new_pairs,
            notes: Vec::new(),
        }
    }

    pub fn forget(&mut self) {
        self.heard.clear();
        self.paired.clear();
    }
}
