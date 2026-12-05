use core::f32::consts::{PI, TAU};
use std::collections::{HashMap, VecDeque};

use crate::enemies::EnemyId;
use crate::enemy_lead::{
    BOSS_POSE_IS_SENT_EVERY_MS, ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS, EnemyLead, EnemyPose,
    HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS, HOST_STARTS_LEFT_TO_THE_DEFEAT_PATH, MOST_ENEMIES_LED,
    MOST_STARTS_WAITING_TO_BE_PLAYED_PER_ENEMY, QueuedStart,
};
use crate::partner::facing_error;

/// The guest's side of the host's enemy stream: the last pose heard per enemy, which of its
/// state starts this copy has played, and since when this copy's body of it lives.
#[derive(Debug, Clone, Default)]
pub struct LeadFollower {
    heard: HashMap<EnemyId, HeardPose>,
    bodies: HashMap<EnemyId, LocalBody>,
    queues: HashMap<EnemyId, StartQueue>,
}

/// A state start of the host to play on this copy; `number` is none when it is the latest pose's
/// state played because no queued start covered it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartToPlay {
    pub number: Option<u32>,
    pub state: [i32; 4],
    pub ago_ms: u16,
}

/// The place and facing a guest's enemy is led toward this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowedPlace {
    pub position: [f32; 3],
    pub facing: f32,
}

#[derive(Debug, Clone, Default)]
struct StartQueue {
    newest_heard: Option<u32>,
    waiting: VecDeque<QueuedStart>,
}

#[derive(Debug, Clone, Copy)]
struct HeardPose {
    pose: EnemyPose,
    heard_at_ms: u64,
    before: Option<HeardPlace>,
}

#[derive(Debug, Clone, Copy)]
struct HeardPlace {
    place: FollowedPlace,
    heard_at_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct LocalBody {
    handle: u32,
    since_ms: u64,
    starts_played: Option<u32>,
}

impl LeadFollower {
    pub fn hear(&mut self, now_ms: u64, lead: &EnemyLead) {
        for pose in &lead.poses {
            if self.heard.len() >= MOST_ENEMIES_LED && !self.heard.contains_key(&pose.id) {
                continue;
            }
            let before = self.heard.get(&pose.id).and_then(|last| {
                // A second pose in the same frame keeps the older one to interpolate from.
                if last.heard_at_ms == now_ms {
                    last.before
                } else {
                    Some(HeardPlace {
                        place: FollowedPlace::of(&last.pose),
                        heard_at_ms: last.heard_at_ms,
                    })
                }
            });
            self.heard.insert(
                pose.id,
                HeardPose {
                    pose: *pose,
                    heard_at_ms: now_ms,
                    before,
                },
            );
        }
        for start in &lead.starts {
            let queue = self.queues.entry(start.id).or_default();
            let is_new = queue
                .newest_heard
                .is_none_or(|newest| start.number.wrapping_sub(newest) as i32 > 0);
            if !is_new {
                continue;
            }
            queue.newest_heard = Some(start.number);
            queue.waiting.push_back(*start);
            while queue.waiting.len() > MOST_STARTS_WAITING_TO_BE_PLAYED_PER_ENEMY {
                queue.waiting.pop_front();
            }
        }
    }

    /// The host's last pose of an enemy while its stream for that enemy is not older than the
    /// hold allows; none lets the enemy run by itself.
    pub fn fresh_pose(&self, id: EnemyId, now_ms: u64) -> Option<EnemyPose> {
        self.heard
            .get(&id)
            .filter(|heard| {
                now_ms.saturating_sub(heard.heard_at_ms) < HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS
            })
            .map(|heard| heard.pose)
    }

    /// Where a boss is led this frame: between the host's two newest poses, one boss pose
    /// interval behind the newest one's arrival at most, by when each arrived here.
    pub fn interpolated_place(&self, id: EnemyId, now_ms: u64) -> Option<FollowedPlace> {
        let pose = self.fresh_pose(id, now_ms)?;
        let heard = self.heard.get(&id)?;
        let newest = FollowedPlace::of(&pose);
        let Some(before) = heard.before else {
            return Some(newest);
        };
        let span_ms = heard.heard_at_ms.saturating_sub(before.heard_at_ms);
        if span_ms == 0 {
            return Some(newest);
        }
        let shown_at_ms = now_ms.saturating_sub(BOSS_POSE_IS_SENT_EVERY_MS) as f64;
        let fraction =
            ((shown_at_ms - before.heard_at_ms as f64) / span_ms as f64).clamp(0.0, 1.0) as f32;
        Some(before.place.toward(newest, fraction))
    }

    pub fn heard_at_ms(&self, id: EnemyId) -> Option<u64> {
        self.heard.get(&id).map(|heard| heard.heard_at_ms)
    }

    /// Notes the body this copy holds for an enemy now; a new handle starts its time here again.
    pub fn note_body(&mut self, id: EnemyId, handle: u32, now_ms: u64) {
        let body = self.bodies.entry(id).or_insert(LocalBody {
            handle,
            since_ms: now_ms,
            starts_played: None,
        });
        if body.handle != handle {
            *body = LocalBody {
                handle,
                since_ms: now_ms,
                starts_played: None,
            };
        }
    }

    /// Whether this copy's own choices for the enemy are held: the host's stream for it is
    /// fresh and this copy's body has lived long enough to have finished its own birth.
    pub fn holds(&self, id: EnemyId, now_ms: u64) -> bool {
        self.fresh_pose(id, now_ms).is_some()
            && self.bodies.get(&id).is_some_and(|body| {
                now_ms.saturating_sub(body.since_ms) >= ENEMY_IS_HELD_ONCE_IT_HAS_LIVED_HERE_MS
            })
    }

    /// The next host state start to play, in the host's order, one per call; with none queued,
    /// the latest pose's state once per start counted. A defeat state is left to the defeat the
    /// host tells, which starts it here by itself.
    pub fn start_to_play(&mut self, id: EnemyId, now_ms: u64) -> Option<StartToPlay> {
        if !self.holds(id, now_ms) {
            if let Some(queue) = self.queues.get_mut(&id) {
                queue.waiting.clear();
            }
            return None;
        }
        let pose = self.fresh_pose(id, now_ms)?;
        let body = self.bodies.get_mut(&id)?;
        while let Some(start) = self
            .queues
            .get_mut(&id)
            .and_then(|queue| queue.waiting.pop_front())
        {
            body.starts_played = Some(start.number);
            if !HOST_STARTS_LEFT_TO_THE_DEFEAT_PATH.contains(&start.state[0]) {
                return Some(StartToPlay {
                    number: Some(start.number),
                    state: start.state,
                    ago_ms: start.ago_ms,
                });
            }
        }
        if body.starts_played == Some(pose.starts) {
            return None;
        }
        body.starts_played = Some(pose.starts);
        (!HOST_STARTS_LEFT_TO_THE_DEFEAT_PATH.contains(&pose.state[0])).then_some(StartToPlay {
            number: None,
            state: pose.state,
            ago_ms: 0,
        })
    }

    /// Drops the bodies of enemies this copy no longer holds, and poses of enemies it holds no
    /// body for that the host has not told for as long as the hold lasts.
    pub fn keep_only(&mut self, ids: &[EnemyId], now_ms: u64) {
        self.bodies.retain(|id, _| ids.contains(id));
        self.queues.retain(|id, _| ids.contains(id));
        self.heard.retain(|id, heard| {
            ids.contains(id)
                || now_ms.saturating_sub(heard.heard_at_ms) < HOLD_LIFTS_AFTER_THE_HOSTS_SILENCE_MS
        });
    }

    pub fn forget(&mut self) {
        self.heard.clear();
        self.bodies.clear();
        self.queues.clear();
    }
}

impl FollowedPlace {
    pub fn of(pose: &EnemyPose) -> Self {
        Self {
            position: pose.position,
            facing: pose.facing,
        }
    }

    /// The place `fraction` of the way to `other`, the facing turned along the shorter way.
    pub fn toward(self, other: Self, fraction: f32) -> Self {
        let mut position = self.position;
        for (axis, target) in position.iter_mut().zip(other.position) {
            *axis += (target - *axis) * fraction;
        }
        let turn = facing_error(self.facing, other.facing);
        let facing = if turn.is_finite() {
            (self.facing + turn * fraction + PI).rem_euclid(TAU) - PI
        } else {
            other.facing
        };
        Self { position, facing }
    }
}
