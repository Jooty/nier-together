use core::f32::consts::{PI, TAU};

use crate::enemy_lead::{
    BOSS_FACING_NUDGE_FRACTION_PER_FRAME, BOSS_PLACE_ERROR_SNAPPED,
    BOSS_PLACE_NUDGE_FRACTION_PER_FRAME, FACING_ERROR_LEFT_ALONE_RADIANS,
    FACING_NUDGE_FRACTION_PER_FRAME, PLACE_ERROR_LEFT_ALONE, PLACE_ERROR_SNAPPED,
    PLACE_NUDGE_FRACTION_PER_FRAME,
};
use crate::partner::facing_error;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlaceStep {
    Leave,
    MoveTo([f32; 3]),
}

/// How tightly a guest's enemy is kept on the host's place and facing each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaceRule {
    pub left_alone: f32,
    pub snapped: f32,
    pub nudge_fraction: f32,
    pub facing_left_alone_radians: f32,
    pub facing_nudge_fraction: f32,
}

pub const ENEMY_PLACE_RULE: PlaceRule = PlaceRule {
    left_alone: PLACE_ERROR_LEFT_ALONE,
    snapped: PLACE_ERROR_SNAPPED,
    nudge_fraction: PLACE_NUDGE_FRACTION_PER_FRAME,
    facing_left_alone_radians: FACING_ERROR_LEFT_ALONE_RADIANS,
    facing_nudge_fraction: FACING_NUDGE_FRACTION_PER_FRAME,
};

pub const BOSS_PLACE_RULE: PlaceRule = PlaceRule {
    left_alone: PLACE_ERROR_LEFT_ALONE,
    snapped: BOSS_PLACE_ERROR_SNAPPED,
    nudge_fraction: BOSS_PLACE_NUDGE_FRACTION_PER_FRAME,
    facing_left_alone_radians: FACING_ERROR_LEFT_ALONE_RADIANS,
    facing_nudge_fraction: BOSS_FACING_NUDGE_FRACTION_PER_FRAME,
};

/// Where this frame puts a guest's enemy that follows the host's place: near enough is left
/// alone, far is put on the host's place at once, between is eased a fraction of the way.
pub fn place_step(local: [f32; 3], host: [f32; 3]) -> PlaceStep {
    place_step_by(&ENEMY_PLACE_RULE, local, host)
}

/// As [`place_step`], with the thresholds of `rule`.
pub fn place_step_by(rule: &PlaceRule, local: [f32; 3], host: [f32; 3]) -> PlaceStep {
    let error = [host[0] - local[0], host[1] - local[1], host[2] - local[2]];
    let distance = (error[0] * error[0] + error[1] * error[1] + error[2] * error[2]).sqrt();
    if !distance.is_finite() || distance < rule.left_alone {
        return PlaceStep::Leave;
    }
    if distance > rule.snapped {
        return PlaceStep::MoveTo(host);
    }
    PlaceStep::MoveTo([
        local[0] + error[0] * rule.nudge_fraction,
        local[1] + error[1] * rule.nudge_fraction,
        local[2] + error[2] * rule.nudge_fraction,
    ])
}

/// The facing to write this frame, eased along the shorter turn; none when it is close enough.
pub fn facing_to_write(local: f32, host: f32) -> Option<f32> {
    facing_to_write_by(&ENEMY_PLACE_RULE, local, host)
}

/// As [`facing_to_write`], with the thresholds of `rule`.
pub fn facing_to_write_by(rule: &PlaceRule, local: f32, host: f32) -> Option<f32> {
    let turn = facing_error(local, host);
    if !turn.is_finite() || turn.abs() < rule.facing_left_alone_radians {
        return None;
    }
    let eased = local + turn * rule.facing_nudge_fraction;
    Some((eased + PI).rem_euclid(TAU) - PI)
}
