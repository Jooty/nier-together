use crate::marker::CameraState;
use crate::pings::{PING_EYE_FROM_DEPTH_PLANE_TOLERANCE_UNITS, PING_LINE_QUERY_REACH_UNITS};

const DEPTH_ROW_START: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingRay {
    pub eye: [f32; 3],
    pub direction: [f32; 3],
}

impl PingRay {
    pub fn end(&self) -> [f32; 3] {
        std::array::from_fn(|axis| {
            self.eye[axis] + self.direction[axis] * PING_LINE_QUERY_REACH_UNITS
        })
    }

    pub fn ground_forward(&self) -> Option<[f32; 2]> {
        let length = self.direction[0].hypot(self.direction[2]);
        (length.is_finite() && length > 1.0e-3)
            .then(|| [self.direction[0] / length, self.direction[2] / length])
    }
}

pub fn ping_ray(camera: &CameraState) -> Option<PingRay> {
    let depth_row = &camera.view_projection[DEPTH_ROW_START..DEPTH_ROW_START + 4];
    let slope = [depth_row[0], depth_row[1], depth_row[2]];
    let length = (slope[0] * slope[0] + slope[1] * slope[1] + slope[2] * slope[2]).sqrt();
    if !(length.is_finite() && length > 1.0e-6) {
        return None;
    }
    let matrix = &camera.world_matrix;
    let eye = [matrix[3], matrix[7], matrix[11]];
    let depth_at_eye = slope[0] * eye[0] + slope[1] * eye[1] + slope[2] * eye[2] + depth_row[3];
    // the eye of a perspective camera sits on the plane where the depth is zero
    let from_plane = depth_at_eye / length;
    if !(from_plane.is_finite() && from_plane.abs() <= PING_EYE_FROM_DEPTH_PLANE_TOLERANCE_UNITS)
        || !eye.iter().all(|axis| axis.is_finite())
    {
        return None;
    }
    Some(PingRay {
        eye,
        direction: [slope[0] / length, slope[1] / length, slope[2] / length],
    })
}
