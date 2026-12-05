use crate::offsets::{
    ACTOR_TRANSFORM_BLOCK_BYTES, ACTOR_TRANSFORM_ROW_STRIDE, CREATION_MATRIX_BYTES,
};

const SMALLEST_TRUSTED_SCALE: f32 = 0.001;
const UPRIGHT_TOLERANCE_DEGREES: f32 = 5.0;
const HALF_TURN_UP_Y: f32 = -0.999_999;

/// The transform to give a guest enemy so it stands at the host's `position` facing `yaw`,
/// keeping the uniform scale its own transform block (`actor + 0x90`) already has.
pub fn shadow_matrix(
    current_block: &[u8; ACTOR_TRANSFORM_BLOCK_BYTES],
    position: [f32; 3],
    yaw_radians: f32,
    up: Option<[f32; 3]>,
) -> [u8; CREATION_MATRIX_BYTES] {
    scaled_matrix(position, yaw_radians, up, horizontal_scale(current_block))
}

/// The actor's up axis when it leans more than a few degrees away from world Y (a boss latched
/// to a wall), `None` for an upright one so upright enemies cost nothing on the wire.
pub fn tilted_up(block: &[u8; ACTOR_TRANSFORM_BLOCK_BYTES]) -> Option<[f32; 3]> {
    let lane =
        |at: usize| f32::from_le_bytes([block[at], block[at + 1], block[at + 2], block[at + 3]]);
    let axis: [f32; 3] = core::array::from_fn(|row| lane(row * ACTOR_TRANSFORM_ROW_STRIDE + 4));
    let length = axis.iter().map(|lane| lane * lane).sum::<f32>().sqrt();
    if !length.is_finite() || length < SMALLEST_TRUSTED_SCALE {
        return None;
    }
    let up = axis.map(|lane| lane / length);
    (tilt_degrees(up) > UPRIGHT_TOLERANCE_DEGREES).then_some(up)
}

pub fn tilt_degrees(up: [f32; 3]) -> f32 {
    up[1].clamp(-1.0, 1.0).acos().to_degrees()
}

pub fn scaled_matrix(
    position: [f32; 3],
    yaw_radians: f32,
    up: Option<[f32; 3]>,
    scale: f32,
) -> [u8; CREATION_MATRIX_BYTES] {
    let scale = if scale.is_finite() && scale >= SMALLEST_TRUSTED_SCALE {
        scale
    } else {
        1.0
    };
    let (sin, cos) = yaw_radians.sin_cos();
    let [x, y, z] = position;
    let upright_basis = [[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]];
    let basis = up.and_then(normalized).map_or(upright_basis, |up| {
        multiply(&lean_from_world_up(up), &upright_basis)
    });
    let rows: [[f32; 4]; 4] = [
        [
            basis[0][0] * scale,
            basis[0][1] * scale,
            basis[0][2] * scale,
            x,
        ],
        [
            basis[1][0] * scale,
            basis[1][1] * scale,
            basis[1][2] * scale,
            y,
        ],
        [
            basis[2][0] * scale,
            basis[2][1] * scale,
            basis[2][2] * scale,
            z,
        ],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut bytes = [0_u8; CREATION_MATRIX_BYTES];
    for (lane, value) in rows.iter().flatten().enumerate() {
        bytes[lane * 4..lane * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes
}

fn normalized(vector: [f32; 3]) -> Option<[f32; 3]> {
    let length = vector.iter().map(|lane| lane * lane).sum::<f32>().sqrt();
    (length.is_finite() && length >= SMALLEST_TRUSTED_SCALE)
        .then(|| vector.map(|lane| lane / length))
}

fn lean_from_world_up(up: [f32; 3]) -> [[f32; 3]; 3] {
    // Rodrigues' rotation of world Y onto `up`; the half turn has no unique axis, so it flips about X.
    if up[1] <= HALF_TURN_UP_Y {
        return [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];
    }
    let axis = [up[2], 0.0, -up[0]];
    let skew = [
        [0.0, -axis[2], axis[1]],
        [axis[2], 0.0, -axis[0]],
        [-axis[1], axis[0], 0.0],
    ];
    let skew_squared = multiply(&skew, &skew);
    let gain = 1.0 / (1.0 + up[1]);
    core::array::from_fn(|row| {
        core::array::from_fn(|column| {
            let identity = if row == column { 1.0 } else { 0.0 };
            identity + skew[row][column] + skew_squared[row][column] * gain
        })
    })
}

fn multiply(left: &[[f32; 3]; 3], right: &[[f32; 3]; 3]) -> [[f32; 3]; 3] {
    core::array::from_fn(|row| {
        core::array::from_fn(|column| (0..3).map(|k| left[row][k] * right[k][column]).sum())
    })
}

fn horizontal_scale(block: &[u8; ACTOR_TRANSFORM_BLOCK_BYTES]) -> f32 {
    let lane =
        |at: usize| f32::from_le_bytes([block[at], block[at + 1], block[at + 2], block[at + 3]]);
    let row2 = 2 * ACTOR_TRANSFORM_ROW_STRIDE;
    let scale = lane(row2).hypot(lane(row2 + 8));
    if scale.is_finite() && scale >= SMALLEST_TRUSTED_SCALE {
        scale
    } else {
        1.0
    }
}

pub fn creation_matrix_scale(matrix: &[u8; CREATION_MATRIX_BYTES]) -> f32 {
    let mut block = [0_u8; ACTOR_TRANSFORM_BLOCK_BYTES];
    block.copy_from_slice(&matrix[..ACTOR_TRANSFORM_BLOCK_BYTES]);
    horizontal_scale(&block)
}
