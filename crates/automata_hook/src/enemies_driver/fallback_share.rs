use automata_game::enemies::{
    ENTITY_TABLE_IS_READ_EVERY_MS, EnemyId, EnemyNote, FallbackCandidate, FallbackStep,
};
use automata_game::save_redirect::SaveRole;
use automata_proto::Message;
use kindred_hook::net::NetThread;

use crate::budgeted_log::log_owned_within;
use crate::enemies_driver::driver_state::EnemiesDriver;
use crate::game_calls::{EnemyReading, UnplacedEnemy};
use crate::net::{AutomataNet, local_in_play};

const FALLBACK_LINES_TOPIC: &str = "enemies: unnamed enemy lines";

impl EnemiesDriver {
    /// The enemies the entity table holds that no layout entry or generator names, named by the
    /// host's numbering (host) or paired with the host's by object id and place (guest). Only
    /// while the host's generators decide every spawn, since each copy's own generator enemies
    /// are also unnamed otherwise. The table is read once a second; the ids found are read again
    /// at every count.
    pub(super) fn share_unnamed_enemies(
        &mut self,
        net: &NetThread<AutomataNet>,
        now_ms: u64,
        connected: bool,
        named: &[EnemyReading],
    ) -> Vec<EnemyReading> {
        if !connected || !self.spawns_follow_the_host || !local_in_play() {
            self.forget_unnamed_enemies();
            return Vec::new();
        }
        let table_is_due = self
            .fallback_read_at_ms
            .is_none_or(|at_ms| now_ms.saturating_sub(at_ms) >= ENTITY_TABLE_IS_READ_EVERY_MS);
        if table_is_due {
            self.fallback_read_at_ms = Some(now_ms);
            self.name_the_unnamed_enemies(net, now_ms, named);
        }
        self.fallback_ids
            .iter()
            .filter_map(|(handle, id)| self.calls.read_unnamed_enemy(*id, *handle))
            .collect()
    }

    pub(super) fn forget_unnamed_enemies(&mut self) {
        self.fallback_host.forget();
        self.fallback_guest.forget();
        self.fallback_ids.clear();
        self.fallback_read_at_ms = None;
    }

    fn name_the_unnamed_enemies(
        &mut self,
        net: &NetThread<AutomataNet>,
        now_ms: u64,
        named: &[EnemyReading],
    ) {
        let handles: Vec<u32> = named.iter().map(|reading| reading.handle).collect();
        let unplaced = self.calls.read_unplaced_enemies(&handles);
        let candidates: Vec<FallbackCandidate> = unplaced
            .iter()
            .filter_map(|enemy| {
                Some(FallbackCandidate {
                    handle: enemy.handle,
                    object_id: enemy.object_id,
                    position: enemy.position?,
                })
            })
            .collect();
        let before: Vec<u32> = self
            .fallback_ids
            .iter()
            .map(|(handle, _)| *handle)
            .collect();
        let FallbackStep {
            ids,
            new_pairs,
            notes,
        } = match self.role {
            SaveRole::Host => self.fallback_host.step(now_ms, &candidates),
            SaveRole::Guest => self.fallback_guest.step(now_ms, &candidates),
        };
        for note in notes {
            net.send_relayed(Message::EnemyNote(EnemyNote::Fallbacks(note)));
        }
        if self.role == SaveRole::Host {
            for (handle, id) in ids.iter().filter(|(handle, _)| !before.contains(handle)) {
                if let Some(enemy) = unplaced.iter().find(|enemy| enemy.handle == *handle) {
                    log_owned_within(
                        &mut self.fallback_lines,
                        FALLBACK_LINES_TOPIC,
                        host_numbers_line(*id, enemy),
                    );
                }
            }
        }
        for pair in new_pairs {
            log_owned_within(
                &mut self.fallback_lines,
                FALLBACK_LINES_TOPIC,
                format!(
                    "enemies: this copy's unnamed enemy (handle {:#X}) is {} of the host: {}, {:.1} m from the host's place",
                    pair.handle,
                    pair.id.label(),
                    pair.by.label(),
                    pair.metres
                ),
            );
        }
        self.fallback_ids = ids;
    }
}

fn host_numbers_line(id: EnemyId, enemy: &UnplacedEnemy) -> String {
    let [x, y, z] = enemy.position.unwrap_or_default();
    format!(
        "enemies: no layout entry or generator names object {:#X} named {:?} (set id {:#X}, set word {:#X}, class vftable rva {}): this copy (host) numbers it {}, at {x:.1},{y:.1},{z:.1}, and tells the guest",
        enemy.object_id,
        enemy.name,
        enemy.set_id,
        enemy.set_word,
        enemy
            .vftable_rva
            .map_or("not read".to_owned(), |rva| format!("{rva:#X}")),
        id.label()
    )
}
