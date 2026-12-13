//! Evidence carried by the provider and Rust scheduler; no UI-derived authority.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerClockObservation {
    pub unix_ms: u64,
    pub captured_at_ms: u64,
    pub server_id: String,
    pub game_build: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EventRecoveryCheckpoint {
    pub pending: bool,
    pub event_id: Option<String>,
    pub suspended_quest_id: Option<u32>,
    pub safe_since_server_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestSafetyTelemetry {
    pub state: String,
    pub reason: String,
    pub event_id: Option<String>,
    pub event_status: String,
    pub next_window_server_ms: Option<u64>,
    pub blocked_maps: Vec<u32>,
    pub safe_maps: Vec<u32>,
    pub suspended_quest_id: Option<u32>,
    pub alternative_quest_id: Option<u32>,
    pub cooldown_remaining_seconds: Option<u64>,
    pub desired_mode: crate::PkMode,
    pub observed_mode: Option<crate::PkMode>,
    pub requested_mode: Option<crate::PkMode>,
    pub acknowledged_mode: Option<crate::PkMode>,
    pub mode_source: String,
    pub mode_conflict: bool,
    pub server_clock_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ObjectiveProgressStatus {
    #[serde(alias = "NOT_READ")]
    Unknown,
    #[serde(alias = "OBSERVED_UI")]
    ObservedProgress,
    #[serde(alias = "VERIFIED", alias = "COMPLETE")]
    VerifiedProgress,
    #[serde(alias = "STALE")]
    StaleProgress,
    UnboundProgress,
    Conflict,
}

/// An observation is evidence, never an execution binding. Missing receive time
/// and quest lifetime remain missing even when the same line is read repeatedly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgressObservation {
    pub evidence_id: String,
    pub source: String,
    pub target: String,
    pub reported_current: u32,
    pub reported_required: u32,
    pub captured_at_ms: u64,
    pub received_at_ms: Option<u64>,
    pub quest_id: Option<u32>,
    pub objective_id: Option<String>,
    pub target_template_key: Option<u32>,
    pub quest_epoch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveProgressTelemetry {
    pub quest_id: u32,
    pub objective_id: String,
    pub objective_type: String,
    pub target: String,
    pub required_count: u32,
    pub observed_count: Option<u32>,
    pub last_confirmed_count: Option<u32>,
    pub observed_ui_count: Option<u32>,
    pub status: ObjectiveProgressStatus,
    pub evidence_source: Option<String>,
    pub updated_at_ms: Option<u64>,
    pub unknown_reason: Option<String>,
    /// Candidate observations only; these IDs do not bind history to this quest.
    #[serde(default)]
    pub observation_refs: Vec<String>,
}
