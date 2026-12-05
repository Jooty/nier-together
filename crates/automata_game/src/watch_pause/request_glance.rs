use crate::story_follow::RequestReadiness;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RequestGlance {
    pub scene_state: i32,
    pub phase_system_state: i32,
    pub requested_phase_id: i32,
    pub pending_equals_current: bool,
}

impl RequestGlance {
    pub fn of(readiness: &RequestReadiness) -> Self {
        Self {
            scene_state: readiness.scene_state,
            phase_system_state: readiness.phase_system_state,
            requested_phase_id: readiness.requested_phase_id,
            pending_equals_current: readiness.pending_phase_id == readiness.current_phase_id
                && readiness.pending_name.is_some()
                && readiness.pending_name == readiness.current_name,
        }
    }
}
