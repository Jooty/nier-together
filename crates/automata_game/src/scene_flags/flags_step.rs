use crate::scene_flags::SceneFlagsPart;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SceneFlagsStep {
    pub sends: Vec<SceneFlagsPart>,
    pub set: Vec<String>,
    pub clear: Vec<String>,
    pub logs: Vec<String>,
}
