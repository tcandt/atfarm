use atfarm_contracts::ObservationQuality;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskObservationContext {
    pub observed_level: Option<u32>,
    pub level_quality: ObservationQuality,
    pub observed_gold: Option<String>,
    pub gold_quality: ObservationQuality,
    pub current_map: Option<String>,
    pub frame_sha256: Option<String>,
}
