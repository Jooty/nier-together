use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::enemies::{
    EnemyId, GENERATOR_REPAIR_IS_TRIED_AGAIN_AFTER_MS,
    GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH, GeneratorState, GuestGenerators,
    MOST_SERIALS_OF_ONE_GENERATOR_ON_THE_WIRE,
};

/// The host's word on one generator: where its run stands and the serials of its spawns that
/// are still there. The guest's copy of that generator is made to match it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorAliveSet {
    pub state: GeneratorState,
    pub alive: Vec<u32>,
}

/// The guest asks the host to tell again the spawns of one generator it holds and the guest lacks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorSpawnsAsk {
    pub generator: u32,
    pub serials: Vec<u32>,
}

/// What the guest's book holds of one generator's spawns.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GeneratorBook {
    pub alive: BTreeSet<u32>,
    pub held: BTreeSet<u32>,
    pub being_made: bool,
}

/// Whether both copies are in plain play: no loading screen, no pause or freeze, no story event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RepairGate {
    pub here_in_play: bool,
    pub here_paused_or_frozen: bool,
    pub here_in_an_event: bool,
    pub host_in_play: bool,
    pub host_paused: bool,
    pub host_in_an_event: bool,
}

/// One repair of one generator on the guest: the spawns to take away and the ones to ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratorRepairStep {
    pub generator: u32,
    pub extras: Vec<EnemyId>,
    pub ask: Option<GeneratorSpawnsAsk>,
    pub line: String,
}

/// The guest's side of the repair: the host's alive sets, when each generator last changed on
/// either copy, and when each was last repaired.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GeneratorRepair {
    hosts: BTreeMap<u32, GeneratorAliveSet>,
    changed_at_ms: BTreeMap<u32, u64>,
    books_seen: BTreeMap<u32, GeneratorBook>,
    repaired_at_ms: BTreeMap<u32, u64>,
}

impl GeneratorAliveSet {
    pub fn is_valid(&self) -> bool {
        self.alive.len() <= MOST_SERIALS_OF_ONE_GENERATOR_ON_THE_WIRE
            && self.state.counts.is_none_or(|counts| counts.is_valid())
    }
}

impl GeneratorSpawnsAsk {
    pub fn is_valid(&self) -> bool {
        self.serials.len() <= MOST_SERIALS_OF_ONE_GENERATOR_ON_THE_WIRE
    }
}

impl RepairGate {
    pub fn allows(&self) -> bool {
        self.here_in_play
            && !self.here_paused_or_frozen
            && !self.here_in_an_event
            && self.host_in_play
            && !self.host_paused
            && !self.host_in_an_event
    }
}

impl GeneratorRepair {
    /// A set that differs from the last one heard counts as a change: a spawn or a death on the host.
    pub fn hear_alive_set(&mut self, now_ms: u64, set: GeneratorAliveSet) {
        let generator = set.state.generator;
        if self.hosts.get(&generator) != Some(&set) {
            self.changed_at_ms.insert(generator, now_ms);
            self.hosts.insert(generator, set);
        }
    }

    pub fn note_spawn_or_death(&mut self, generator: u32, now_ms: u64) {
        self.changed_at_ms.insert(generator, now_ms);
    }

    /// The repairs due now. A generator waits while a spawn of it is being made here, for a
    /// settle time after any change on either copy, and between two repairs of it.
    pub fn repairs_due(
        &mut self,
        now_ms: u64,
        guest: &GuestGenerators,
        gate: RepairGate,
    ) -> Vec<GeneratorRepairStep> {
        let mut steps = Vec::new();
        for (generator, host) in &self.hosts {
            let book = guest.book_of(*generator);
            if self.books_seen.get(generator) != Some(&book) {
                self.changed_at_ms.insert(*generator, now_ms);
                self.books_seen.insert(*generator, book.clone());
            }
            let settled = self.changed_at_ms.get(generator).is_none_or(|at_ms| {
                now_ms.saturating_sub(*at_ms) >= GENERATOR_REPAIR_WAITS_MS_AFTER_A_SPAWN_OR_A_DEATH
            });
            let rested = self.repaired_at_ms.get(generator).is_none_or(|at_ms| {
                now_ms.saturating_sub(*at_ms) >= GENERATOR_REPAIR_IS_TRIED_AGAIN_AFTER_MS
            });
            if !gate.allows() || book.being_made || !settled || !rested {
                continue;
            }
            let hosts_alive: BTreeSet<u32> = host.alive.iter().copied().collect();
            let extras: Vec<u32> = book.alive.difference(&hosts_alive).copied().collect();
            let missing: Vec<u32> = hosts_alive.difference(&book.held).copied().collect();
            if extras.is_empty() && missing.is_empty() {
                continue;
            }
            self.repaired_at_ms.insert(*generator, now_ms);
            steps.push(GeneratorRepairStep {
                generator: *generator,
                extras: extras
                    .iter()
                    .map(|serial| EnemyId::Generated {
                        generator: *generator,
                        serial: *serial,
                    })
                    .collect(),
                ask: (!missing.is_empty()).then(|| GeneratorSpawnsAsk {
                    generator: *generator,
                    serials: missing.clone(),
                }),
                line: guest_repair_line(host, &book, &extras, &missing),
            });
        }
        steps
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

pub fn guest_repair_line(
    host: &GeneratorAliveSet,
    book: &GeneratorBook,
    extras: &[u32],
    missing: &[u32],
) -> String {
    format!(
        "enemies: repair of generator {:#X}, the host's set wins: the host's {}, {} alive ({}); here {} alive ({}); {} taken away here ({}), {} asked of the host ({})",
        host.state.generator,
        host.state.label(),
        host.alive.len(),
        serials_named(host.alive.iter()),
        book.alive.len(),
        serials_named(book.alive.iter()),
        extras.len(),
        serials_named(extras.iter()),
        missing.len(),
        serials_named(missing.iter()),
    )
}

pub fn host_answers_a_spawns_ask_line(ask: &GeneratorSpawnsAsk, told_again: &[u32]) -> String {
    format!(
        "enemies: repair of generator {:#X}: the guest lacks {} of its spawns ({}); told again {} ({}), the rest are gone here",
        ask.generator,
        ask.serials.len(),
        serials_named(ask.serials.iter()),
        told_again.len(),
        serials_named(told_again.iter()),
    )
}

fn serials_named<'a>(serials: impl Iterator<Item = &'a u32>) -> String {
    let named: Vec<String> = serials.map(|serial| format!("spawn {serial}")).collect();
    if named.is_empty() {
        "none".to_owned()
    } else {
        named.join(", ")
    }
}
