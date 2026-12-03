use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceState {
    Offline,
    WaitingForTask,
    WaitingLaunchSlot,
    LaunchingEmulator,
    CheckingAdb,
    WaitingAndroidBoot,
    CheckingRootAndApp,
    ReadyMonitoring,
    Running,
    Pausing,
    Paused,
    NeedsAttention,
    Error,
}

impl DeviceState {
    pub fn status_text_vi(&self) -> &'static str {
        match self {
            DeviceState::Offline => "OFFLINE",
            DeviceState::WaitingForTask => "Chờ chọn NV",
            DeviceState::WaitingLaunchSlot => "Chờ lượt mở",
            DeviceState::LaunchingEmulator => "Đang mở LD...",
            DeviceState::CheckingAdb => "Đang kết nối ADB",
            DeviceState::WaitingAndroidBoot => "Đang khởi động Android...",
            DeviceState::CheckingRootAndApp => "Kiểm tra Root & APK",
            DeviceState::ReadyMonitoring => "Sẵn sàng",
            DeviceState::Running => "Đang chạy",
            DeviceState::Pausing => "Đang tạm dừng",
            DeviceState::Paused => "Tạm dừng",
            DeviceState::NeedsAttention => "Cần chú ý",
            DeviceState::Error => "Lỗi",
        }
    }

    pub fn is_active_lifecycle(&self) -> bool {
        matches!(
            self,
            DeviceState::WaitingLaunchSlot
                | DeviceState::LaunchingEmulator
                | DeviceState::CheckingAdb
                | DeviceState::WaitingAndroidBoot
                | DeviceState::CheckingRootAndApp
                | DeviceState::ReadyMonitoring
                | DeviceState::Running
                | DeviceState::Pausing
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmulatorRecord {
    pub device_id: String,          // "ld-0", "ld-1"
    pub ld_index: u32,
    pub display_name: String,       // "LDPlayer", "LDPlayer-1"
    pub powered_on: bool,
    pub pid: Option<u32>,
    pub top_hwnd: Option<isize>,
    pub adb_serial: Option<String>, // Nội bộ dùng cho runtime, không bắt buộc hiện lên bảng chính
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRuntimeView {
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub enabled: bool,              // Trạng thái Checkbox
    pub state: DeviceState,
    pub powered_on: bool,
    pub status_text: String,        // Nhãn tiếng Việt ngắn gọn: "OFFLINE", "Đang mở LD...", "Tạm dừng"
    pub latest_log_line: Option<String>,
    pub active_task_id: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceTaskToggle {
    pub task_id: String,
    pub enabled: bool,
    pub status: String,             // "NOT_STARTED" | "RUNNING" | "DONE" | "PAUSED"
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceProfile {
    pub schema_version: u32,
    pub app_id: String,
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub enabled: bool,
    pub tasks: Vec<InstanceTaskToggle>,
    /// Vùng mở rộng dành riêng cho SPEC_02 / SPEC_03 (SPEC_01 bảo toàn nguyên vẹn khi đọc/ghi)
    #[serde(default)]
    pub extensions: serde_json::Value,
}

impl InstanceProfile {
    pub const CURRENT_SCHEMA_VERSION: u32 = 1;

    pub fn stable_ld_device_id(ld_index: u32) -> String {
        format!("ld-{ld_index}")
    }

    pub fn stable_adb_device_id(serial: &str) -> String {
        let sanitized: String = serial
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("adb-{sanitized}")
    }

    pub fn ld_adb_candidates(ld_index: u32) -> (String, String) {
        let emu_port = 5554 + 2 * ld_index;
        let tcp_port = 5555 + 2 * ld_index;
        (
            format!("emulator-{emu_port}"),
            format!("127.0.0.1:{tcp_port}"),
        )
    }

    pub fn has_runnable_task(&self) -> bool {
        self.tasks
            .iter()
            .any(|t| t.enabled && t.status != "DONE")
    }

    pub fn should_run(&self, allow_without_tasks: bool) -> bool {
        self.enabled && (allow_without_tasks || self.has_runnable_task())
    }

    pub fn first_runnable_task_id(&self) -> Option<String> {
        self.tasks
            .iter()
            .find(|t| t.enabled && t.status != "DONE")
            .map(|t| t.task_id.clone())
    }
}
