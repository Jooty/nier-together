use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::budgeted_log::{log_held_back_note, log_owned_within};
use automata_game::boss_volley::{
    told_volleys, volley_replayed_line, volley_sent_line, volleys_to_replay,
};
use automata_game::enemies::{
    ENEMY_CENSUS_INTERVAL_MS, EnemyId, EnemySighting, MostHeldStarts, held_back_starts_line,
};
use automata_game::enemy_lead::{
    BOSS_PLACE_RULE, ENEMY_PLACE_RULE, EnemyLead, EnemyPose, FollowedPlace,
    HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS, LeadTarget, PlaceRule, PlaceStep, PlayerPlaces,
    QueuedStart, StartToPlay, boss_poses_are_due, facing_to_write_by, guest_boss_place_line,
    guest_hold, guest_target_handle, host_boss_place_line, lead_parts, lead_target_of, place_line,
    place_step_by, played_start_line, refused_start_line, sent_start_line,
    target_wanted_on_the_host,
};
use automata_game::save_redirect::SaveRole;
use automata_proto::Message;
use kindred_hook::diagnostics::log_line;
use kindred_hook::log_stamp::unix_millis_now;
use kindred_hook::net::NetThread;

use crate::enemies_driver::driver_state::EnemiesDriver;
use crate::enemies_driver::lead_state::{LedBossPose, LedEnemy};
use crate::game_calls::EnemyReading;
use crate::game_hooks::{
    LedBody, check_the_hosts_start, hooked_starts_of, partner_body_handle, replay_volley,
    set_led_bodies, set_own_starts_are_learned, take_hold_counts, take_own_volleys_skipped,
    take_volleys_fired, while_a_lead_start_runs,
};
use crate::guest_watches_driver::world_is_frozen_with_the_host;
use crate::net::{AutomataNet, local_in_play};

impl EnemiesDriver {
    /// The census step of the host-led enemies: the host reads and sends its shared enemies,
    /// the guest sets up which of them its hooks hold. Both log places every two seconds.
    pub(super) fn lead_enemies(
        &mut self,
        net: &NetThread<AutomataNet>,
        now_ms: u64,
        mine: &[EnemyReading],
    ) {
        if !self.lead.active {
            return;
        }
        let shared = self.enemies_both_copies_hold(mine);
        let paused =
            !local_in_play() || self.calls.read_game_is_paused() || world_is_frozen_with_the_host();
        let log_round = self.lead.place_log.round_is_due(unix_millis_now());
        match self.role {
            SaveRole::Host => self.lead_as_the_host(net, now_ms, &shared, paused, log_round),
            SaveRole::Guest => self.follow_as_the_guest(now_ms, &shared, paused, log_round),
        }
        if log_round {
            let counts = take_hold_counts();
            if counts.own_starts_held > 0 || counts.targets_replaced > 0 {
                let most = counts.most_held.map(|(body, starts)| MostHeldStarts {
                    enemy: self
                        .lead
                        .enemies
                        .iter()
                        .find(|enemy| enemy.body == body)
                        .map(|enemy| enemy.id),
                    starts,
                });
                log_line(&held_back_starts_line(
                    counts.own_starts_held,
                    counts.targets_replaced,
                    most,
                ));
            }
        }
    }

    /// Every frame on the guest: each held enemy plays the host's new state starts and is eased
    /// to the host's place and facing.
    pub(super) fn follow_the_lead(&mut self, now_ms: u64) {
        let heard = core::mem::take(&mut self.lead.volleys_heard);
        if !self.lead.active
            || self.role != SaveRole::Guest
            || self.lead.enemies.is_empty()
            || !local_in_play()
            || self.calls.read_game_is_paused()
            || world_is_frozen_with_the_host()
        {
            return;
        }
        self.replay_the_hosts_volleys(&heard, now_ms);
        for enemy in self.lead.enemies.clone() {
            if self.calls.entity_handle_of_body(enemy.body) != Some(enemy.handle)
                || self
                    .calls
                    .read_enemy_health(enemy.body)
                    .is_none_or(|health| health < 1)
                || !self.lead.follower.holds(enemy.id, now_ms)
            {
                continue;
            }
            if let Some(health) = self.calls.read_enemy_health(enemy.body) {
                self.lead.boss_starts.note_health(enemy.id, health);
            }
            let is_boss = self.lead.boss_starts.is_boss(enemy.id);
            let place = if is_boss {
                self.lead.follower.interpolated_place(enemy.id, now_ms)
            } else {
                self.lead
                    .follower
                    .fresh_pose(enemy.id, now_ms)
                    .map(|pose| FollowedPlace::of(&pose))
            };
            let Some(place) = place else {
                continue;
            };
            self.play_the_hosts_start(enemy, now_ms);
            let rule = if is_boss {
                &BOSS_PLACE_RULE
            } else {
                &ENEMY_PLACE_RULE
            };
            self.ease_to_the_hosts_place(enemy, place, rule);
        }
    }

    /// Every frame on the host: between the rounds of all poses, each boss's place and facing
    /// goes again, so the guest's boss follows it closely.
    pub(super) fn send_boss_poses(&mut self, net: &NetThread<AutomataNet>, now_ms: u64) {
        let census_is_due = self
            .last_census_ms
            .is_none_or(|at_ms| now_ms.saturating_sub(at_ms) >= ENEMY_CENSUS_INTERVAL_MS);
        if !self.lead.active
            || self.role != SaveRole::Host
            || self.lead.boss_poses.is_empty()
            || census_is_due
            || !boss_poses_are_due(self.lead.boss_poses_sent_ms, now_ms)
            || !local_in_play()
            || self.calls.read_game_is_paused()
            || world_is_frozen_with_the_host()
        {
            return;
        }
        let mut poses = Vec::new();
        for led in &mut self.lead.boss_poses {
            if self.calls.entity_handle_of_body(led.body) != Some(led.handle) {
                continue;
            }
            let Some(read) = self.calls.read_enemy_pose(led.body) else {
                continue;
            };
            led.pose.position = read.position;
            led.pose.facing = read.facing;
            poses.push(led.pose);
        }
        self.lead.boss_poses_sent_ms = Some(now_ms);
        for part in lead_parts(&poses, &[]) {
            net.send_relayed(Message::EnemyLead(part));
        }
    }

    /// Every frame on the host: each volley a boss it leads fired since the last frame is told,
    /// so the guest's boss fires it too.
    pub(super) fn send_boss_volleys(&mut self, net: &NetThread<AutomataNet>) {
        if !self.lead.volleys_are_hooked || self.role != SaveRole::Host {
            return;
        }
        let bosses: Vec<(usize, EnemyId)> = self
            .lead
            .boss_poses
            .iter()
            .map(|led| (led.body, led.pose.id))
            .collect();
        for id in told_volleys(&take_volleys_fired(), &bosses) {
            net.send_relayed(Message::BossVolley { id });
            let (number, logged) = self.lead.volley_log.note(id);
            if logged {
                log_line(&volley_sent_line(id, number));
            }
        }
    }

    #[expect(
        unsafe_code,
        reason = "fires a volley on a boss resolved from its live handle this frame"
    )]
    fn replay_the_hosts_volleys(&mut self, heard: &[EnemyId], now_ms: u64) {
        let led: Vec<(EnemyId, LedEnemy)> = self
            .lead
            .enemies
            .iter()
            .map(|enemy| (enemy.id, *enemy))
            .collect();
        let replays = volleys_to_replay(heard, &led, |enemy| {
            let alive = self
                .calls
                .read_enemy_health(enemy.body)
                .is_some_and(|health| health >= 1);
            self.calls.entity_handle_of_body(enemy.body) == Some(enemy.handle)
                && alive
                && self.lead.follower.holds(enemy.id, now_ms)
        });
        for (id, enemy) in replays {
            // SAFETY: the body was resolved from its live handle this frame on the game thread
            // and is a shared enemy with health left.
            if unsafe { replay_volley(enemy.body) } {
                let (number, logged) = self.lead.volley_log.note(id);
                let own_skipped = take_own_volleys_skipped();
                if logged {
                    log_line(&volley_replayed_line(id, number, own_skipped));
                }
            }
        }
    }

    pub(super) fn take_leads(&mut self, net: &NetThread<AutomataNet>) {
        let leads = net.update(|shared| core::mem::take(&mut shared.extras.enemy_leads));
        if self.role != SaveRole::Guest || !self.lead.active {
            return;
        }
        for (_sender, lead) in leads {
            self.hear_lead(&lead);
        }
    }

    fn hear_lead(&mut self, lead: &EnemyLead) {
        let now_ms = self.started.elapsed().as_millis() as u64;
        self.lead.follower.hear(now_ms, lead);
        if !self.lead.first_pose_heard && !lead.poses.is_empty() {
            self.lead.first_pose_heard = true;
            log_line(&format!(
                "enemies: first lead from the host: {} enemies stand, face and act as the host's do from now (a guess until it has run)",
                lead.poses.len()
            ));
        }
    }

    pub(super) fn stop_leading(&mut self) {
        self.lead.tally.forget();
        self.lead.follower.forget();
        self.lead.boss_starts.forget();
        self.lead.boss_poses.clear();
        self.lead.boss_poses_sent_ms = None;
        self.lead.boss_places.forget();
        self.lead.enemies.clear();
        set_own_starts_are_learned(false);
        set_led_bodies(HashMap::new());
    }

    fn enemies_both_copies_hold(&self, mine: &[EnemyReading]) -> Vec<EnemyReading> {
        let theirs: HashMap<EnemyId, &EnemySighting> = self
            .other_roster
            .iter()
            .flatten()
            .map(|sighting| (sighting.id, sighting))
            .collect();
        mine.iter()
            .filter(|reading| {
                theirs
                    .get(&reading.sighting.id)
                    .is_some_and(|other| other.object_id == reading.sighting.object_id)
            })
            .copied()
            .collect()
    }

    fn lead_as_the_host(
        &mut self,
        net: &NetThread<AutomataNet>,
        now_ms: u64,
        shared: &[EnemyReading],
        paused: bool,
        log_round: bool,
    ) {
        let hero = self.calls.current_hero();
        let hero_handle = (hero != 0)
            .then(|| self.calls.entity_handle_of_body(hero))
            .flatten();
        let partner_handle = partner_body_handle();
        let players = PlayerPlaces {
            host_player: (hero != 0)
                .then(|| self.calls.body_position(hero))
                .flatten()
                .map(|place| [place[0], place[1], place[2]]),
            guest_player: partner_handle
                .and_then(|handle| self.calls.body_of_handle(handle))
                .and_then(|body| self.calls.body_position(body))
                .map(|place| [place[0], place[1], place[2]]),
        };
        let mut poses = Vec::new();
        let mut queued_starts = Vec::new();
        let mut bodies = HashMap::new();
        let mut boss_poses = Vec::new();
        for reading in shared {
            let Some(read) = self.calls.read_enemy_pose(reading.body) else {
                continue;
            };
            let id = reading.sighting.id;
            if let Some(health) = self.calls.read_enemy_health(reading.body) {
                self.lead.boss_starts.note_health(id, health);
            }
            let (starts, state) =
                self.lead
                    .tally
                    .tally(id, read.state, hooked_starts_of(reading.body));
            if !paused {
                queued_starts.extend(self.lead.tally.take_queued(id, unix_millis_now()));
            }
            let mut target = lead_target_of(read.target, hero_handle, partner_handle);
            let mut wanted_handle = None;
            if self.lead.targets_are_hooked
                && let Some(wanted) = target_wanted_on_the_host(read.position, players, target)
            {
                wanted_handle = match wanted {
                    LeadTarget::HostPlayer => hero_handle,
                    LeadTarget::GuestPlayer => partner_handle,
                    LeadTarget::Nobody | LeadTarget::SomethingElse => None,
                };
                if let Some(handle) = wanted_handle
                    && handle != read.target
                {
                    self.write_target(reading.body, id, handle, wanted);
                }
                target = wanted;
            }
            bodies.insert(
                reading.body,
                LedBody {
                    handle: reading.handle,
                    held_until: None,
                    target: wanted_handle,
                    player_handles: [hero_handle.unwrap_or(0), partner_handle.unwrap_or(0)],
                },
            );
            let pose = EnemyPose {
                id,
                position: read.position,
                facing: read.facing,
                state,
                starts,
                target,
            };
            poses.push(pose);
            if self.lead.boss_starts.is_boss(id) {
                boss_poses.push(LedBossPose {
                    pose,
                    body: reading.body,
                    handle: reading.handle,
                });
                if self.lead.boss_places.line_is_due(id, unix_millis_now()) {
                    log_line(&host_boss_place_line(id, read.position, read.state));
                }
            }
            if log_round {
                let admission = self.lead.place_log.take_line(unix_millis_now());
                log_held_back_note(&admission);
                if admission.allowed {
                    log_line(&place_line(
                        id,
                        read.position,
                        read.state,
                        "led by this copy (host)",
                    ));
                }
            }
        }
        set_led_bodies(bodies);
        let ids: Vec<EnemyId> = poses.iter().map(|pose| pose.id).collect();
        self.lead.tally.keep_only(&ids);
        self.lead.boss_places.keep_only(&ids);
        for line in self.lead.volley_log.keep_only(&ids) {
            log_line(&line);
        }
        self.lead.boss_poses = boss_poses;
        // A paused host sends nothing, so the guest's hold lifts within a second.
        if !paused {
            if !self.lead.boss_poses.is_empty() {
                self.lead.boss_poses_sent_ms = Some(now_ms);
            }
            for part in lead_parts(&poses, &queued_starts) {
                for start in &part.starts {
                    self.log_boss_start_sent(start);
                }
                net.send_relayed(Message::EnemyLead(part));
            }
        }
    }

    fn follow_as_the_guest(
        &mut self,
        now_ms: u64,
        shared: &[EnemyReading],
        paused: bool,
        log_round: bool,
    ) {
        let hero = self.calls.current_hero();
        let hero_handle = (hero != 0)
            .then(|| self.calls.entity_handle_of_body(hero))
            .flatten();
        let partner_handle = partner_body_handle();
        set_own_starts_are_learned(true);
        let mut bodies = HashMap::new();
        let mut enemies = Vec::new();
        for reading in shared {
            let id = reading.sighting.id;
            self.lead.follower.note_body(id, reading.handle, now_ms);
            let hold = guest_hold(
                &self.lead.follower,
                id,
                now_ms,
                paused,
                self.defeats.holds(id),
            );
            let held = hold.is_held();
            let pose = self.lead.follower.fresh_pose(id, now_ms);
            if let Some(health) = self.calls.read_enemy_health(reading.body) {
                self.lead.boss_starts.note_health(id, health);
            }
            let target =
                pose.and_then(|pose| guest_target_handle(pose.target, hero_handle, partner_handle));
            if held {
                let silent_ms = self
                    .lead
                    .follower
                    .heard_at_ms(id)
                    .map_or(HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS, |at_ms| {
                        now_ms.saturating_sub(at_ms)
                    });
                let left_ms = HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS.saturating_sub(silent_ms);
                bodies.insert(
                    reading.body,
                    LedBody {
                        handle: reading.handle,
                        held_until: Some(Instant::now() + Duration::from_millis(left_ms)),
                        target,
                        player_handles: [hero_handle.unwrap_or(0), partner_handle.unwrap_or(0)],
                    },
                );
                enemies.push(LedEnemy {
                    id,
                    body: reading.body,
                    handle: reading.handle,
                });
            }
            let read = self.calls.read_enemy_pose(reading.body);
            if held
                && self.lead.targets_are_hooked
                && let (Some(read), Some(target), Some(pose)) = (read, target, pose)
                && read.target != target
                && [hero_handle, partner_handle].contains(&Some(read.target))
            {
                self.write_target(reading.body, id, target, pose.target);
            }
            if let Some(read) = read
                && self.lead.boss_starts.is_boss(id)
                && self.lead.boss_places.line_is_due(id, unix_millis_now())
            {
                log_line(&guest_boss_place_line(
                    id,
                    read.position,
                    read.state,
                    pose.map(|pose| (pose.position, pose.state)),
                    hold.note(),
                ));
            }
            if log_round && let Some(read) = read {
                let admission = self.lead.place_log.take_line(unix_millis_now());
                log_held_back_note(&admission);
                if admission.allowed {
                    log_line(&place_line(id, read.position, read.state, hold.note()));
                }
            }
        }
        set_led_bodies(bodies);
        let ids: Vec<EnemyId> = shared.iter().map(|reading| reading.sighting.id).collect();
        self.lead.follower.keep_only(&ids, now_ms);
        self.lead.boss_places.keep_only(&ids);
        let led_ids: Vec<EnemyId> = enemies.iter().map(|enemy| enemy.id).collect();
        for line in self.lead.volley_log.keep_only(&led_ids) {
            log_line(&line);
        }
        self.lead.enemies = enemies;
    }

    #[expect(
        unsafe_code,
        reason = "starts the host's state on an enemy resolved from its live handle this frame"
    )]
    fn play_the_hosts_start(&mut self, enemy: LedEnemy, now_ms: u64) {
        if !self.lead.states_are_hooked {
            return;
        }
        let Some(StartToPlay {
            number,
            state,
            ago_ms,
        }) = self.lead.follower.start_to_play(enemy.id, now_ms)
        else {
            return;
        };
        let check = check_the_hosts_start(enemy.body, state);
        if !check.allowed {
            log_owned_within(
                &mut self.lead.refused_start_lines,
                "enemies: host state starts not played",
                refused_start_line(&enemy.id.label(), check.vftable_rva, state, check.learned),
            );
            return;
        }
        // SAFETY: the body was resolved from its live handle this frame on the game thread and
        // is a shared enemy with health left.
        let started =
            while_a_lead_start_runs(|| unsafe { self.calls.start_enemy_state(enemy.body, state) });
        if self.lead.boss_starts.is_boss(enemy.id) {
            let admission = self.lead.boss_starts.take_line(unix_millis_now());
            log_held_back_note(&admission);
            if admission.allowed {
                log_line(&played_start_line(enemy.id, number, state, ago_ms, started));
            }
        }
        if !self.lead.first_start_played {
            self.lead.first_start_played = true;
            log_line(&format!(
                "enemies: first state start from the host played on {}: state {:#X} {} {} {} (started: {started})",
                enemy.id.label(),
                state[0],
                state[1],
                state[2],
                state[3]
            ));
        }
    }

    fn log_boss_start_sent(&mut self, start: &QueuedStart) {
        if !self.lead.boss_starts.is_boss(start.id) {
            return;
        }
        let admission = self.lead.boss_starts.take_line(unix_millis_now());
        log_held_back_note(&admission);
        if admission.allowed {
            log_line(&sent_start_line(
                start.id,
                start.number,
                start.state,
                start.ago_ms,
            ));
        }
    }

    fn ease_to_the_hosts_place(&mut self, enemy: LedEnemy, place: FollowedPlace, rule: &PlaceRule) {
        let Some(read) = self.calls.read_enemy_pose(enemy.body) else {
            return;
        };
        let facing_wanted = place.facing;
        if let PlaceStep::MoveTo(place) = place_step_by(rule, read.position, place.position)
            && self.calls.write_enemy_place(enemy.body, place)
            && !self.lead.first_place_written
        {
            self.lead.first_place_written = true;
            log_line(&format!(
                "enemies: first place write toward the host's place on {} (the game may undo plain writes: a guess)",
                enemy.id.label()
            ));
        }
        if let Some(facing) = facing_to_write_by(rule, read.facing, facing_wanted) {
            self.calls.write_enemy_facing(enemy.body, facing);
        }
    }

    fn write_target(&mut self, body: usize, id: EnemyId, handle: u32, target: LeadTarget) {
        if self.calls.write_enemy_target(body, handle) && !self.lead.first_target_written {
            self.lead.first_target_written = true;
            log_line(&format!(
                "enemies: first target write: {} aims at {target:?} (handle {handle:#X})",
                id.label()
            ));
        }
    }
}
