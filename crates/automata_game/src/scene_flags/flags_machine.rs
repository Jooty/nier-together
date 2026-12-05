use std::collections::{BTreeMap, BTreeSet};

use crate::scene_flags::flag_lines::{
    scene_flags_applied_line, scene_flags_sent_line, scene_flags_short_list_line,
};
use crate::scene_flags::{
    HOST_LISTS_WITHOUT_A_FLAG_BEFORE_ITS_REMOVAL, MOST_SCENE_FLAGS_SENT,
    MOST_SCENE_FLAGS_SET_IN_ONE_STEP, SCENE_FLAGS_CHECKED_EVERY_MS, SCENE_FLAGS_RESENT_EVERY_MS,
    SceneFlagsPart, SceneFlagsStep, flag_is_kept_local, flag_name_is_valid, parts_of,
};
use crate::travel::JumpRole;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SceneFlagsReadings {
    pub now_ms: u64,
    pub role: JumpRole,
    pub partner_present: bool,
    pub heard: Vec<SceneFlagsPart>,
}

#[derive(Debug, Clone, Default)]
struct Assembly {
    round: u32,
    total: u16,
    parts: BTreeMap<u16, Vec<String>>,
}

/// The host's scene flags are the guest's: the host tells its list, the guest sets what it lacks and
/// removes a flag only after the host's lists have lacked it a few times.
#[derive(Debug, Clone, Default)]
pub struct SceneFlagsMachine {
    role: JumpRole,
    last_check_ms: Option<u64>,
    last_sent_ms: Option<u64>,
    round: u32,
    last_sent: Vec<String>,
    assembly: Assembly,
    completed_round: Option<u32>,
    complete: Option<Vec<String>>,
    lists_without: BTreeMap<String, u32>,
}

impl SceneFlagsMachine {
    /// True when the next step needs this copy's flag names read from the game.
    pub fn wants_local_names(&self, now_ms: u64, role: JumpRole) -> bool {
        match role {
            JumpRole::Host => self.check_is_due(now_ms),
            JumpRole::Guest => self.complete.is_some(),
            JumpRole::Solo => false,
        }
    }

    pub fn step(
        &mut self,
        readings: &SceneFlagsReadings,
        local_names: Option<&[String]>,
    ) -> SceneFlagsStep {
        let role = if readings.partner_present {
            readings.role
        } else {
            JumpRole::Solo
        };
        if role != self.role {
            *self = Self {
                role,
                ..Self::default()
            };
        }
        let mut step = SceneFlagsStep::default();
        match role {
            JumpRole::Host => self.host_step(readings.now_ms, local_names, &mut step),
            JumpRole::Guest => {
                for part in &readings.heard {
                    self.take_part(part);
                }
                if let Some(local_names) = local_names {
                    self.apply_complete_list(local_names, &mut step);
                }
            }
            JumpRole::Solo => {}
        }
        step
    }

    fn check_is_due(&self, now_ms: u64) -> bool {
        self.last_check_ms
            .is_none_or(|at| now_ms.saturating_sub(at) >= SCENE_FLAGS_CHECKED_EVERY_MS)
    }

    fn host_step(
        &mut self,
        now_ms: u64,
        local_names: Option<&[String]>,
        step: &mut SceneFlagsStep,
    ) {
        if !self.check_is_due(now_ms) {
            return;
        }
        self.last_check_ms = Some(now_ms);
        let Some(local_names) = local_names else {
            return;
        };
        let mut list = shared_names(local_names);
        list.truncate(MOST_SCENE_FLAGS_SENT);
        if list.is_empty() {
            return;
        }
        let changed = list != self.last_sent;
        let resend_is_due = self
            .last_sent_ms
            .is_none_or(|at| now_ms.saturating_sub(at) >= SCENE_FLAGS_RESENT_EVERY_MS);
        if !changed && !resend_is_due {
            return;
        }
        self.round += 1;
        step.sends = parts_of(self.round, &list);
        if changed {
            step.logs
                .push(scene_flags_sent_line(list.len(), step.sends.len()));
        }
        self.last_sent = list;
        self.last_sent_ms = Some(now_ms);
    }

    fn take_part(&mut self, part: &SceneFlagsPart) {
        if !part.is_valid() || self.completed_round == Some(part.round) {
            return;
        }
        if part.round != self.assembly.round {
            if part.round < self.assembly.round {
                return;
            }
            self.assembly = Assembly {
                round: part.round,
                total: part.parts,
                parts: BTreeMap::new(),
            };
        }
        if part.parts != self.assembly.total {
            return;
        }
        self.assembly.parts.insert(part.part, part.names.clone());
        if self.assembly.parts.len() == usize::from(self.assembly.total) {
            let assembly = std::mem::take(&mut self.assembly);
            self.completed_round = Some(assembly.round);
            self.complete = Some(assembly.parts.into_values().flatten().collect());
        }
    }

    fn apply_complete_list(&mut self, local_names: &[String], step: &mut SceneFlagsStep) {
        let Some(host_list) = self.complete.take() else {
            return;
        };
        let host: BTreeSet<String> = shared_names(&host_list).into_iter().collect();
        let local: BTreeSet<String> = shared_names(local_names).into_iter().collect();
        step.set = host
            .difference(&local)
            .take(MOST_SCENE_FLAGS_SET_IN_ONE_STEP)
            .cloned()
            .collect();
        if host.len() * 2 >= local.len() {
            for name in local.difference(&host) {
                *self.lists_without.entry(name.clone()).or_insert(0) += 1;
            }
            self.lists_without
                .retain(|name, _| local.contains(name) && !host.contains(name));
            step.clear = self
                .lists_without
                .iter()
                .filter(|(_, lists)| **lists >= HOST_LISTS_WITHOUT_A_FLAG_BEFORE_ITS_REMOVAL)
                .map(|(name, _)| name.clone())
                .collect();
            for name in &step.clear {
                self.lists_without.remove(name);
            }
        } else {
            step.logs
                .push(scene_flags_short_list_line(host.len(), local.len()));
        }
        if !step.set.is_empty() || !step.clear.is_empty() {
            step.logs
                .push(scene_flags_applied_line(&step.set, &step.clear));
        }
    }
}

fn shared_names(names: &[String]) -> Vec<String> {
    let kept: BTreeSet<&String> = names
        .iter()
        .filter(|name| flag_name_is_valid(name) && !flag_is_kept_local(name))
        .collect();
    kept.into_iter().cloned().collect()
}
