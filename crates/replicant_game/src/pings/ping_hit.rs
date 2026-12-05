use crate::offsets::{
    COLLISION_HIT_BUFFER_BYTES, COLLISION_HIT_FLAG_OFFSET, COLLISION_HIT_POINT_OFFSET,
};

const FLOAT_BYTES: usize = 4;
const HIT_FLAG_SET: u8 = 1;

pub fn ping_hit_point(hit: &[u8]) -> Option<[f32; 3]> {
    if hit.len() < COLLISION_HIT_BUFFER_BYTES || hit[COLLISION_HIT_FLAG_OFFSET] != HIT_FLAG_SET {
        return None;
    }
    let mut point = [0.0_f32; 3];
    for (axis, lane) in point.iter_mut().zip(0..) {
        let at = COLLISION_HIT_POINT_OFFSET + lane * FLOAT_BYTES;
        *axis = f32::from_le_bytes(hit[at..at + FLOAT_BYTES].try_into().ok()?);
    }
    point.iter().all(|axis| axis.is_finite()).then_some(point)
}
