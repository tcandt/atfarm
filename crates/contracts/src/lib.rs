pub mod device;
pub mod logging;

pub use device::{
    DeviceRuntimeView, DeviceState, EmulatorRecord, InstanceProfile, InstanceTaskToggle,
};
pub use logging::{DeviceLogEntry, LogCategory, LogLevel};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const APPROVED_MVP_ENDPOINT: &str = "192.168.1.168:5555";
pub const APPROVED_GAME_PACKAGE: &str = "com.blackhole.jx2mobile";
pub const APPROVED_GAME_VERSION: &str = "1.0.32";
pub const DEFAULT_GOLD_TTL_SECONDS: u64 = 30;
pub const DEFAULT_LEVEL_TTL_SECONDS: u64 = 60;
pub const TELEMETRY_UNAVAILABLE: &str = "TELEMETRY_UNAVAILABLE";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Unknown,
    Connecting,
    Online,
    Offline,
    Unauthorized,
    Error,
}

impl DeviceStatus {
    pub fn label_vi(&self) -> &'static str {
        match self {
            DeviceStatus::Unknown => "Chờ KT",
            DeviceStatus::Connecting => "Đang KN",
            DeviceStatus::Online => "Online",
            DeviceStatus::Offline => "Offline",
            DeviceStatus::Unauthorized => "Chưa cấp quyền",
            DeviceStatus::Error => "Lỗi",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Idle,
    Preflight,
    Running,
    Pausing,
    Paused,
    Blocked,
    Stopping,
    Completed,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            RunStatus::Completed | RunStatus::Failed | RunStatus::Cancelled
        )
    }

    pub fn is_live(&self) -> bool {
        matches!(
            self,
            RunStatus::Preflight
                | RunStatus::Running
                | RunStatus::Pausing
                | RunStatus::Paused
                | RunStatus::Stopping
        )
    }

    pub fn label_vi(&self) -> &'static str {
        match self {
            RunStatus::Idle => "Chưa chạy",
            RunStatus::Preflight => "Kiểm tra",
            RunStatus::Running => "Đang chạy",
            RunStatus::Pausing => "Đang tạm dừng",
            RunStatus::Paused => "Tạm dừng",
            RunStatus::Blocked => "Bị chặn",
            RunStatus::Stopping => "Đang dừng",
            RunStatus::Completed => "Hoàn tất",
            RunStatus::Failed => "Thất bại",
            RunStatus::Cancelled => "Đã hủy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCapabilities {
    pub api_level: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub physical_width: Option<u32>,
    pub physical_height: Option<u32>,
    pub override_width: Option<u32>,
    pub override_height: Option<u32>,
    pub rotation: Option<u32>,
    pub model: Option<String>,
    pub abi: Option<String>,
    pub foreground_package: Option<String>,
    pub game_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecord {
    pub enabled_preference: bool,
    pub armed: bool,
    pub intent_revision: u64,
    pub id: String,
    pub endpoint: String,
    pub label: String,
    pub status: DeviceStatus,
    pub generation: u64,
    pub first_seen_at: String,
    pub last_seen_at: Option<String>,
    pub identity_fingerprint: Option<String>,
    pub approved: bool,
    pub capabilities: Option<DeviceCapabilities>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationQuality {
    Verified,
    Uncertain,
    Unknown,
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationSource {
    Screen,
    Accessibility,
    AuthorizedApi,
    Manual,
    Mock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation<T> {
    pub value: Option<T>,
    pub quality: ObservationQuality,
    pub source: ObservationSource,
    pub frame_id: Option<String>,
    pub observed_at: String,
    pub confidence: Option<f64>,
    pub reason: Option<String>,
    pub evidence_ids: Vec<String>,
}

impl<T> Observation<T> {
    pub fn unknown(reason: impl Into<String>, timestamp: impl Into<String>) -> Self {
        Self {
            value: None,
            quality: ObservationQuality::Unknown,
            source: ObservationSource::Screen,
            frame_id: None,
            observed_at: timestamp.into(),
            confidence: None,
            reason: Some(reason.into()),
            evidence_ids: Vec::new(),
        }
    }

    pub fn verified(
        value: T,
        source: ObservationSource,
        frame_id: Option<String>,
        observed_at: impl Into<String>,
        confidence: f64,
        evidence_ids: Vec<String>,
    ) -> Self {
        Self {
            value: Some(value),
            quality: ObservationQuality::Verified,
            source,
            frame_id,
            observed_at: observed_at.into(),
            confidence: Some(confidence),
            reason: None,
            evidence_ids,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSnapshot {
    pub level: Observation<u32>,
    pub gold: Observation<String>,
    pub hp: Observation<u32>,
    pub max_hp: Option<u32>,
    pub mp: Option<Observation<u32>>,
    pub max_mp: Option<u32>,
    pub exp: Observation<String>,
    pub name: Observation<String>,
    pub silver: Option<Observation<String>>,
    pub map: Option<Observation<String>>,
    pub current_quest: Option<Observation<String>>,
    pub quest_progress: Option<Observation<String>>,
    pub inventory_summary: Option<Observation<String>>,
    pub currency_kind: Option<String>,
    pub character_key: Option<String>,
    pub session_generation: u64,
}

impl CharacterSnapshot {
    pub fn unknown(generation: u64, timestamp: &str) -> Self {
        Self {
            level: Observation::unknown("Chưa quan sát màn hình nhân vật", timestamp),
            gold: Observation::unknown("Chưa quan sát số vàng hợp lệ", timestamp),
            hp: Observation::unknown("Chưa quan sát HP", timestamp),
            max_hp: None,
            mp: Some(Observation::unknown("Chưa quan sát MP", timestamp)),
            max_mp: None,
            exp: Observation::unknown("Chưa quan sát EXP", timestamp),
            name: Observation::unknown("Chưa quan sát tên nhân vật", timestamp),
            silver: Some(Observation::unknown("Chưa quan sát ngân phiếu", timestamp)),
            map: Some(Observation::unknown("Chưa quan sát bản đồ", timestamp)),
            current_quest: Some(Observation::unknown("Chưa quan sát nhiệm vụ hiện tại", timestamp)),
            quest_progress: Some(Observation::unknown("Chưa quan sát tiến độ nhiệm vụ", timestamp)),
            inventory_summary: Some(Observation::unknown("Chưa kiểm kê túi đồ", timestamp)),
            currency_kind: None,
            character_key: None,
            session_generation: generation,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldHistoryEntry {
    pub id: String,
    pub device_id: String,
    pub generation: u64,
    pub amount_decimal: String,
    pub currency_kind: String,
    pub character_key: Option<String>,
    pub quality: ObservationQuality,
    pub source: ObservationSource,
    pub observed_at: String,
    pub frame_id: Option<String>,
    pub comparable_delta: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldAggregateSummary {
    pub total_decimal: Option<String>,
    pub formatted_vi_vn: String,
    pub verified_count: usize,
    pub eligible_online_count: usize,
    pub currency_kind: Option<String>,
    pub coverage_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskAvailability {
    Draft,
    Tested,
    Released,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskManifest {
    pub id: String,
    pub version: String,
    pub title: String,
    pub enabled: bool,
    pub availability: TaskAvailability,
    pub dependencies: Vec<String>,
    pub config_schema_version: u32,
    pub revision_hash: String,
    pub one_shot: bool,
    pub sensitive_scope: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinSectConfig {
    pub enabled: bool,
    pub sect: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorialTaskConfig {
    pub schema_version: u32,
    pub task_id: String,
    pub goal_level: u32,
    pub join_sect: JoinSectConfig,
    pub skip_final_letter: bool,
    pub buy_item_at_location: bool,
    pub equip_starter_gear: bool,
    pub claim_level10_gift: bool,
}

impl Default for TutorialTaskConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            task_id: "tutorial".to_string(),
            goal_level: 10,
            join_sect: JoinSectConfig {
                enabled: false,
                sect: None,
                path: None,
            },
            skip_final_letter: false,
            buy_item_at_location: false,
            equip_starter_gear: false,
            claim_level10_gift: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskConfigRecord {
    pub device_id: String,
    pub task_id: String,
    pub revision: u64,
    pub schema_version: u32,
    pub config_json: serde_json::Value,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPreferenceRecord {
    pub device_id: String,
    pub task_id: String,
    pub enabled: bool,
    pub priority: u32,
    pub intent_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRun {
    pub id: String,
    pub device_id: String,
    pub generation: u64,
    pub task_id: String,
    pub revision: String,
    pub config_revision: u64,
    pub status: RunStatus,
    pub branch_id: Option<String>,
    pub checkpoint_id: Option<String>,
    pub error_code: Option<String>,
    pub started_at: String,
    pub ended_at: Option<String>,
    #[serde(default)]
    pub is_mock: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRecord {
    pub run_id: String,
    pub sequence: u64,
    pub branch_id: String,
    pub revision: String,
    pub evidence_refs: Vec<String>,
    pub pending_intent: Option<String>,
    pub committed_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventEnvelope {
    pub schema_version: u32,
    pub seq: u64,
    pub r#type: String,
    pub correlation_id: String,
    pub device_id: Option<String>,
    pub run_id: Option<String>,
    pub timestamp: String,
    pub payload: serde_json::Value,
    #[serde(default)]
    pub severity: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("[{code}] {user_message}")]
pub struct ServiceError {
    pub code: String,
    pub user_message: String,
    pub retryable: bool,
    pub correlation_id: String,
    pub details_redacted: Option<String>,
}

impl ServiceError {
    pub fn new(
        code: impl Into<String>,
        user_message: impl Into<String>,
        retryable: bool,
        correlation_id: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            user_message: user_message.into(),
            retryable,
            correlation_id: correlation_id.into(),
            details_redacted: None,
        }
    }

    pub fn with_details(mut self, details: impl Into<String>) -> Self {
        self.details_redacted = Some(details.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UtilitySettings {
    pub repair_below_pct: u8,
    pub revive_wait_minutes: u8,
    pub restore_hp_mp_pct: u8,
    pub normal_attack_skill: bool,
    pub pk_peace_mode: bool,
    pub meditate_until_pct: u8,
    pub meditate_below_mp_pct: u8,
    pub auto_trade_enabled: bool,
}

impl Default for UtilitySettings {
    fn default() -> Self {
        Self {
            repair_below_pct: 10,
            revive_wait_minutes: 3,
            restore_hp_mp_pct: 85,
            normal_attack_skill: false,
            pk_peace_mode: false,
            meditate_until_pct: 85,
            meditate_below_mp_pct: 10,
            auto_trade_enabled: false,
        }
    }
}

impl UtilitySettings {
    pub fn validate(&self, correlation_id: &str) -> Result<(), ServiceError> {
        for (name, pct) in [
            ("repair_below_pct", self.repair_below_pct),
            ("restore_hp_mp_pct", self.restore_hp_mp_pct),
            ("meditate_until_pct", self.meditate_until_pct),
            ("meditate_below_mp_pct", self.meditate_below_mp_pct),
        ] {
            if pct > 100 {
                return Err(ServiceError::new(
                    "INVALID_PERCENTAGE",
                    format!("Giá trị phần trăm {name} phải từ 0 đến 100"),
                    false,
                    correlation_id,
                ));
            }
        }
        if self.revive_wait_minutes > 60 {
            return Err(ServiceError::new(
                "INVALID_DURATION",
                "Thời gian đợi hồi sinh không vượt quá 60 phút",
                false,
                correlation_id,
            ));
        }
        if self.auto_trade_enabled {
            return Err(ServiceError::new(
                "SENSITIVE_UTILITY_DISABLED",
                "Tự động giao dịch/mua bán bị vô hiệu hóa trong MVP",
                false,
                correlation_id,
            ));
        }
        Ok(())
    }
}

fn default_log_height_dip() -> u32 {
    88
}

fn default_level_ttl_seconds() -> u64 {
    DEFAULT_LEVEL_TTL_SECONDS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub splitter_height_dip: u32,
    #[serde(default = "default_log_height_dip")]
    pub log_height_dip: u32,
    pub window_width_dip: u32,
    pub window_height_dip: u32,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub gold_ttl_seconds: u64,
    #[serde(default = "default_level_ttl_seconds")]
    pub level_ttl_seconds: u64,
    pub retention_failure_image_days: u32,
    pub retention_log_days: u32,
    pub storage_quota_mb: u64,
    pub utilities: UtilitySettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            splitter_height_dip: 220,
            log_height_dip: 88,
            window_width_dip: 660,
            window_height_dip: 720,
            window_x: None,
            window_y: None,
            gold_ttl_seconds: DEFAULT_GOLD_TTL_SECONDS,
            level_ttl_seconds: DEFAULT_LEVEL_TTL_SECONDS,
            retention_failure_image_days: 7,
            retention_log_days: 30,
            storage_quota_mb: 500,
            utilities: UtilitySettings::default(),
        }
    }
}

impl AppSettings {
    /// Clamps window dimensions and splitter to Compact V5 limits (ATF-01-01, ATF-01-02, ATF-V5-03).
    pub fn clamp_to_work_area(
        &mut self,
        monitor_width: u32,
        monitor_height: u32,
    ) {
        self.window_width_dip = self.window_width_dip.clamp(520, monitor_width.max(520));
        self.window_height_dip = self.window_height_dip.clamp(580, monitor_height.max(580));
        self.splitter_height_dip = self.splitter_height_dip.clamp(120, 360);
        self.log_height_dip = self.log_height_dip.clamp(48, 320);
        if let Some(x) = self.window_x {
            let max_x = (monitor_width as i32 - self.window_width_dip as i32).max(0);
            self.window_x = Some(x.clamp(0, max_x));
        }
        if let Some(y) = self.window_y {
            let max_y = (monitor_height as i32 - self.window_height_dip as i32).max(0);
            self.window_y = Some(y.clamp(0, max_y));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSnapshot {
    pub seq: u64,
    pub devices: Vec<DeviceRecord>,
    pub characters: HashMap<String, CharacterSnapshot>,
    pub gold_aggregate: GoldAggregateSummary,
    pub tasks: Vec<TaskManifest>,
    pub task_preferences: Vec<TaskPreferenceRecord>,
    pub active_runs: Vec<TaskRun>,
    pub recent_events: Vec<EventEnvelope>,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentMutationResult {
    pub accepted_revision: u64,
    pub idempotent_duplicate: bool,
    pub active_run: Option<TaskRun>,
}

// =========================================================================
// Game State Provider Contract v1.1 (ATFarm Core)
// =========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldValidity {
    Valid,
    Expired,
    Unknown,
    Suspect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateField<T> {
    pub value: Option<T>,
    pub source: ObservationSource,
    pub observed_at: String,
    pub confidence: Option<f64>,
    pub ttl_seconds: u64,
    pub validity: FieldValidity,
    pub generation: u64,
    pub evidence_id: Option<String>,
}

impl<T> StateField<T> {
    pub fn unknown(ttl_seconds: u64, generation: u64, timestamp: impl Into<String>) -> Self {
        Self {
            value: None,
            source: ObservationSource::Screen,
            observed_at: timestamp.into(),
            confidence: None,
            ttl_seconds,
            validity: FieldValidity::Unknown,
            generation,
            evidence_id: None,
        }
    }

    pub fn valid(
        value: T,
        source: ObservationSource,
        ttl_seconds: u64,
        generation: u64,
        confidence: f64,
        observed_at: impl Into<String>,
        evidence_id: Option<String>,
    ) -> Self {
        Self {
            value: Some(value),
            source,
            observed_at: observed_at.into(),
            confidence: Some(confidence),
            ttl_seconds,
            validity: FieldValidity::Valid,
            generation,
            evidence_id,
        }
    }

    pub fn check_expiration(&mut self, now_ms: u64, observed_ms: u64) {
        if self.validity == FieldValidity::Valid
            && now_ms.saturating_sub(observed_ms) > self.ttl_seconds * 1000
        {
            self.validity = FieldValidity::Expired;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InventorySummary {
    pub modal_open: bool,
    pub used_slots: Option<u32>,
    pub free_slots: Option<u32>,
    pub is_full: Option<bool>,
    pub equipped_gear_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStateSnapshotV1_1 {
    pub device_id: String,
    pub generation: u64,
    pub level: StateField<u32>,
    pub exp: StateField<String>,
    pub gold: StateField<String>,
    pub silver: StateField<String>,
    pub hp: StateField<u32>,
    pub max_hp: StateField<u32>,
    pub mana: StateField<u32>,
    pub max_mana: StateField<u32>,
    pub character_name: StateField<String>,
    pub map_name: StateField<String>,
    pub active_quest: StateField<String>,
    pub inventory_summary: StateField<InventorySummary>,
}

impl GameStateSnapshotV1_1 {
    pub fn unknown(device_id: &str, generation: u64, timestamp: &str) -> Self {
        Self {
            device_id: device_id.to_string(),
            generation,
            level: StateField::unknown(300, generation, timestamp),
            exp: StateField::unknown(30, generation, timestamp),
            gold: StateField::unknown(30, generation, timestamp),
            silver: StateField::unknown(30, generation, timestamp),
            hp: StateField::unknown(5, generation, timestamp),
            max_hp: StateField::unknown(300, generation, timestamp),
            mana: StateField::unknown(5, generation, timestamp),
            max_mana: StateField::unknown(300, generation, timestamp),
            character_name: StateField::unknown(3600, generation, timestamp),
            map_name: StateField::unknown(60, generation, timestamp),
            active_quest: StateField::unknown(30, generation, timestamp),
            inventory_summary: StateField::unknown(120, generation, timestamp),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_clamping_offscreen_atf_01_01() {
        let mut settings = AppSettings {
            window_width_dip: 660,
            window_height_dip: 720,
            window_x: Some(-2500),
            window_y: Some(4000),
            splitter_height_dip: 50,
            ..Default::default()
        };
        settings.clamp_to_work_area(1920, 1080);
        assert_eq!(settings.window_width_dip, 660);
        assert_eq!(settings.window_height_dip, 720);
        assert_eq!(settings.window_x, Some(0));
        assert_eq!(settings.window_y, Some(360));
        assert_eq!(settings.splitter_height_dip, 120);
    }

    #[test]
    fn test_utility_settings_validation_atf_v5_19() {
        let mut util = UtilitySettings::default();
        assert!(util.validate("corr-1").is_ok());
        util.repair_below_pct = 120;
        assert_eq!(
            util.validate("corr-2").unwrap_err().code,
            "INVALID_PERCENTAGE"
        );
        util.repair_below_pct = 10;
        util.auto_trade_enabled = true;
        assert_eq!(
            util.validate("corr-3").unwrap_err().code,
            "SENSITIVE_UTILITY_DISABLED"
        );
    }
}
