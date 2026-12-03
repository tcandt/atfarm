use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LogLevel {
    Debug,
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LogCategory {
    System,
    Emulator,
    Adb,
    Reconciler,
    Session,
    Ui,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceLogEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    pub last_timestamp_ms: u64,
    pub device_id: Option<String>, // None = log hệ thống chung
    pub device_name: String,       // "LDPlayer", "LDPlayer-1", hoặc "Hệ thống"
    pub level: LogLevel,
    pub category: LogCategory,
    pub message: String,
    pub repeat_count: u32,
}

impl DeviceLogEntry {
    pub fn formatted_short_message(&self) -> String {
        if self.repeat_count > 1 {
            format!("{} (x{})", self.message, self.repeat_count)
        } else {
            self.message.clone()
        }
    }
}
