use atfarm_contracts::{DeviceLogEntry, LogCategory, LogLevel};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, mpsc, oneshot};

const SYSTEM_KEY: &str = "__system__";

#[derive(Debug, Clone)]
pub struct DeviceLogHubConfig {
    pub logs_dir: PathBuf,
    pub per_device_capacity: usize,
    pub global_capacity: usize,
    pub dedup_window_ms: u64,
    pub max_file_bytes: u64,
    pub max_rotated_files: usize,
}

impl Default for DeviceLogHubConfig {
    fn default() -> Self {
        Self {
            logs_dir: PathBuf::from("logs").join("devices"),
            per_device_capacity: 500,
            global_capacity: 2000,
            dedup_window_ms: 15_000,
            max_file_bytes: 5 * 1024 * 1024, // 5 MB
            max_rotated_files: 3,            // .jsonl, .jsonl.1, .jsonl.2
        }
    }
}

#[derive(Debug, Clone)]
pub enum LogHubEvent {
    /// Maps to IPC event `log:entry`
    New(DeviceLogEntry),
    /// Maps to IPC event `log:entry-updated`
    Updated(DeviceLogEntry),
}

enum PersistMessage {
    Write {
        file_stem: String,
        line: String,
    },
    Flush(oneshot::Sender<()>),
}

struct HubBuffers {
    per_device: HashMap<String, VecDeque<DeviceLogEntry>>,
    global: VecDeque<DeviceLogEntry>,
}

/// 3-tier per-device logging hub (Section 6.1 & 6.2):
/// 1. Consecutive deduplication window (default 15s)
/// 2. Isolated per-device RingBuffer (500) + global RingBuffer (2000) + async rolling JSONL writer (5MB x 3)
/// 3. Broadcast stream for Tauri IPC events (`log:entry` / `log:entry-updated`)
#[derive(Clone)]
pub struct DeviceLogHub {
    config: Arc<DeviceLogHubConfig>,
    buffers: Arc<Mutex<HubBuffers>>,
    next_id: Arc<AtomicU64>,
    event_tx: broadcast::Sender<LogHubEvent>,
    persist_tx: Option<mpsc::UnboundedSender<PersistMessage>>,
}

impl DeviceLogHub {
    pub fn new(config: DeviceLogHubConfig) -> Self {
        let _ = fs::create_dir_all(&config.logs_dir);
        let config = Arc::new(config);
        let (event_tx, _) = broadcast::channel(1024);

        let persist_tx = if tokio::runtime::Handle::try_current().is_ok() {
            let (tx, rx) = mpsc::unbounded_channel();
            let writer_cfg = config.clone();
            tokio::spawn(async move {
                run_async_jsonl_writer(writer_cfg, rx).await;
            });
            Some(tx)
        } else {
            // Spawn a lightweight dedicated std::thread writer so persistence NEVER blocks
            // DeviceWorker or UI even when constructed outside a Tokio runtime (e.g. Tauri main init).
            let (tx, mut rx) = mpsc::unbounded_channel::<PersistMessage>();
            let writer_cfg = config.clone();
            std::thread::Builder::new()
                .name("atfarm-log-writer".to_string())
                .spawn(move || {
                    while let Some(msg) = rx.blocking_recv() {
                        match msg {
                            PersistMessage::Write { file_stem, line } => {
                                let _ = append_rolling_jsonl(&writer_cfg, &file_stem, &line);
                            }
                            PersistMessage::Flush(ack) => {
                                let _ = ack.send(());
                            }
                        }
                    }
                })
                .ok();
            Some(tx)
        };

        Self {
            config,
            buffers: Arc::new(Mutex::new(HubBuffers {
                per_device: HashMap::new(),
                global: VecDeque::new(),
            })),
            next_id: Arc::new(AtomicU64::new(1)),
            event_tx,
            persist_tx,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<LogHubEvent> {
        self.event_tx.subscribe()
    }

    pub fn logs_dir(&self) -> &Path {
        &self.config.logs_dir
    }

    pub fn emit(
        &self,
        device_id: Option<&str>,
        device_name: impl Into<String>,
        level: LogLevel,
        category: LogCategory,
        message: impl Into<String>,
    ) -> (DeviceLogEntry, bool) {
        let now_ms = current_epoch_ms();
        self.emit_at(device_id, device_name, level, category, message, now_ms)
    }

    pub fn emit_system(
        &self,
        level: LogLevel,
        category: LogCategory,
        message: impl Into<String>,
    ) -> (DeviceLogEntry, bool) {
        self.emit(None, "Hệ thống", level, category, message)
    }

    /// Emits a log entry with an explicit timestamp (useful for deterministic unit tests).
    pub fn emit_at(
        &self,
        device_id: Option<&str>,
        device_name: impl Into<String>,
        level: LogLevel,
        category: LogCategory,
        message: impl Into<String>,
        now_ms: u64,
    ) -> (DeviceLogEntry, bool) {
        let key = device_id.unwrap_or(SYSTEM_KEY).to_string();
        let file_stem = device_id
            .map(sanitize_file_stem)
            .unwrap_or_else(|| "system".to_string());
        let dev_name = device_name.into();
        let msg = message.into();

        let (entry, was_deduped) = {
            let mut guard = self.buffers.lock().unwrap();
            let dev_queue = guard.per_device.entry(key.clone()).or_default();

            let mut dedup_updated: Option<DeviceLogEntry> = None;
            if let Some(last) = dev_queue.back_mut() {
                let within_window =
                    now_ms.saturating_sub(last.last_timestamp_ms) <= self.config.dedup_window_ms;
                if within_window
                    && last.level == level
                    && last.category == category
                    && last.message == msg
                {
                    last.repeat_count = last.repeat_count.saturating_add(1);
                    last.last_timestamp_ms = now_ms;
                    if !dev_name.is_empty() {
                        last.device_name = dev_name.clone();
                    }
                    dedup_updated = Some(last.clone());
                }
            }

            if let Some(updated) = dedup_updated {
                if let Some(g_entry) = guard.global.iter_mut().rev().find(|e| e.id == updated.id) {
                    g_entry.repeat_count = updated.repeat_count;
                    g_entry.last_timestamp_ms = updated.last_timestamp_ms;
                    g_entry.device_name = updated.device_name.clone();
                }
                (updated, true)
            } else {
                let id = self.next_id.fetch_add(1, Ordering::Relaxed);
                let new_entry = DeviceLogEntry {
                    id,
                    timestamp_ms: now_ms,
                    last_timestamp_ms: now_ms,
                    device_id: device_id.map(|s| s.to_string()),
                    device_name: dev_name,
                    level,
                    category,
                    message: msg,
                    repeat_count: 1,
                };
                dev_queue.push_back(new_entry.clone());
                while dev_queue.len() > self.config.per_device_capacity {
                    dev_queue.pop_front();
                }
                guard.global.push_back(new_entry.clone());
                while guard.global.len() > self.config.global_capacity {
                    guard.global.pop_front();
                }
                (new_entry, false)
            }
        };

        // Queue non-blocking JSONL persistence
        if let Ok(json_line) = serde_json::to_string(&entry) {
            if let Some(ref tx) = self.persist_tx {
                let _ = tx.send(PersistMessage::Write {
                    file_stem,
                    line: json_line,
                });
            }
        }

        // Notify IPC subscribers
        let ev = if was_deduped {
            LogHubEvent::Updated(entry.clone())
        } else {
            LogHubEvent::New(entry.clone())
        };
        let _ = self.event_tx.send(ev);

        (entry, was_deduped)
    }

    pub fn get_device_logs(
        &self,
        device_id: Option<&str>,
        limit: Option<usize>,
    ) -> Vec<DeviceLogEntry> {
        let guard = self.buffers.lock().unwrap();
        let slice_iter: Vec<DeviceLogEntry> = match device_id {
            Some(id) => guard
                .per_device
                .get(id)
                .map(|q| q.iter().cloned().collect())
                .unwrap_or_default(),
            None => guard.global.iter().cloned().collect(),
        };

        if let Some(lim) = limit {
            if slice_iter.len() > lim {
                return slice_iter[slice_iter.len() - lim..].to_vec();
            }
        }
        slice_iter
    }

    /// Clears only the in-memory display buffer; disk `.jsonl` files are never deleted.
    pub fn clear_device_logs(&self, device_id: Option<&str>) {
        let mut guard = self.buffers.lock().unwrap();
        match device_id {
            Some(id) => {
                guard.per_device.remove(id);
                guard.global.retain(|e| e.device_id.as_deref() != Some(id));
            }
            None => {
                guard.per_device.clear();
                guard.global.clear();
            }
        }
    }

    pub fn latest_line_for(&self, device_id: &str) -> Option<String> {
        let guard = self.buffers.lock().unwrap();
        guard
            .per_device
            .get(device_id)
            .and_then(|q| q.back())
            .map(|e| e.formatted_short_message())
    }

    /// Flushes all pending background JSONL writes (used in tests and graceful shutdown).
    pub async fn flush(&self) {
        if let Some(ref tx) = self.persist_tx {
            let (ack_tx, ack_rx) = oneshot::channel();
            if tx.send(PersistMessage::Flush(ack_tx)).is_ok() {
                let _ = ack_rx.await;
            }
        }
    }
}

async fn run_async_jsonl_writer(
    config: Arc<DeviceLogHubConfig>,
    mut rx: mpsc::UnboundedReceiver<PersistMessage>,
) {
    while let Some(msg) = rx.recv().await {
        match msg {
            PersistMessage::Write { file_stem, line } => {
                let cfg = config.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = append_rolling_jsonl(&cfg, &file_stem, &line);
                })
                .await;
            }
            PersistMessage::Flush(ack) => {
                let _ = ack.send(());
            }
        }
    }
}

fn append_rolling_jsonl(
    config: &DeviceLogHubConfig,
    file_stem: &str,
    line: &str,
) -> std::io::Result<()> {
    fs::create_dir_all(&config.logs_dir)?;
    let active_path = config.logs_dir.join(format!("{file_stem}.jsonl"));
    let line_bytes = line.len() as u64 + 1;

    if active_path.exists() {
        if let Ok(meta) = fs::metadata(&active_path) {
            if meta.len().saturating_add(line_bytes) > config.max_file_bytes {
                rotate_jsonl_files(&config.logs_dir, file_stem, config.max_rotated_files)?;
            }
        }
    }

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&active_path)?;
    writeln!(file, "{line}")?;
    Ok(())
}

fn rotate_jsonl_files(
    logs_dir: &Path,
    file_stem: &str,
    max_rotated_files: usize,
) -> std::io::Result<()> {
    if max_rotated_files <= 1 {
        let active = logs_dir.join(format!("{file_stem}.jsonl"));
        if active.exists() {
            let _ = fs::remove_file(&active);
        }
        return Ok(());
    }

    // max_rotated_files = 3 => keep active (.jsonl), .jsonl.1, .jsonl.2
    let highest_backup = max_rotated_files - 1;
    let oldest = logs_dir.join(format!("{file_stem}.jsonl.{highest_backup}"));
    if oldest.exists() {
        let _ = fs::remove_file(&oldest);
    }

    for idx in (1..highest_backup).rev() {
        let src = logs_dir.join(format!("{file_stem}.jsonl.{idx}"));
        let dst = logs_dir.join(format!("{file_stem}.jsonl.{}", idx + 1));
        if src.exists() {
            let _ = fs::rename(&src, &dst);
        }
    }

    let active = logs_dir.join(format!("{file_stem}.jsonl"));
    let first_bak = logs_dir.join(format!("{file_stem}.jsonl.1"));
    if active.exists() {
        let _ = fs::rename(&active, &first_bak);
    }
    Ok(())
}

fn sanitize_file_stem(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn current_epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// U08: DeviceLogHub Isolation & Consecutive Deduplication & Rolling JSONL Rotation
    #[tokio::test]
    async fn u08_device_log_hub_isolation_dedup_and_rotation() {
        let tmp = TempDir::new().unwrap();
        let hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().to_path_buf(),
            per_device_capacity: 500,
            global_capacity: 2000,
            dedup_window_ms: 15_000,
            max_file_bytes: 512, // Small threshold to test rotation deterministically
            max_rotated_files: 3,
        });

        // 1. Isolation: ld-0 vs ld-1
        hub.emit_at(
            Some("ld-0"),
            "LDPlayer",
            LogLevel::Info,
            LogCategory::Emulator,
            "Chỉ dành cho ld-0",
            1_000,
        );
        hub.emit_at(
            Some("ld-1"),
            "LDPlayer-1",
            LogLevel::Info,
            LogCategory::Adb,
            "Chỉ dành cho ld-1",
            1_100,
        );

        let logs_ld0 = hub.get_device_logs(Some("ld-0"), None);
        let logs_ld1 = hub.get_device_logs(Some("ld-1"), None);
        assert_eq!(logs_ld0.len(), 1);
        assert_eq!(logs_ld1.len(), 1);
        assert_eq!(logs_ld0[0].message, "Chỉ dành cho ld-0");
        assert_eq!(logs_ld1[0].message, "Chỉ dành cho ld-1");
        assert!(!logs_ld1.iter().any(|e| e.device_id.as_deref() == Some("ld-0")));

        // 2. Consecutive Deduplication: 5 identical messages within 10s -> 1 entry with repeat_count = 5
        for i in 0..5 {
            let (entry, deduped) = hub.emit_at(
                Some("ld-1"),
                "LDPlayer-1",
                LogLevel::Info,
                LogCategory::Adb,
                "Đang chờ Android khởi động xong...",
                2_000 + i * 2_000,
            );
            assert_eq!(deduped, i > 0);
            assert_eq!(entry.repeat_count, (i + 1) as u32);
        }
        let logs_ld1_after = hub.get_device_logs(Some("ld-1"), None);
        assert_eq!(logs_ld1_after.len(), 2);
        assert_eq!(logs_ld1_after[1].repeat_count, 5);
        assert_eq!(
            hub.latest_line_for("ld-1").as_deref(),
            Some("Đang chờ Android khởi động xong... (x5)")
        );

        // 3. Rolling JSONL file rotation (max 3 files: .jsonl, .jsonl.1, .jsonl.2)
        for i in 0..25 {
            hub.emit_at(
                Some("ld-0"),
                "LDPlayer",
                LogLevel::Info,
                LogCategory::Session,
                format!("Dòng nhật ký kiểm thử xoay vòng #{i} với nội dung đủ dài để vượt ngưỡng 512 byte"),
                20_000 + i * 1_000,
            );
        }
        hub.flush().await;

        let active = tmp.path().join("ld-0.jsonl");
        let bak1 = tmp.path().join("ld-0.jsonl.1");
        let bak2 = tmp.path().join("ld-0.jsonl.2");
        let bak3 = tmp.path().join("ld-0.jsonl.3");
        assert!(active.exists(), "ld-0.jsonl must exist");
        assert!(bak1.exists(), "ld-0.jsonl.1 must exist after rotation");
        assert!(bak2.exists(), "ld-0.jsonl.2 must exist after rotation");
        assert!(!bak3.exists(), "ld-0.jsonl.3 must NOT exist (max 3 files)");

        // Each line in active ld-0.jsonl must be valid JSON DeviceLogEntry
        let content = fs::read_to_string(&active).unwrap();
        assert!(!content.trim().is_empty());
        for line in content.lines() {
            let parsed: DeviceLogEntry = serde_json::from_str(line).unwrap();
            assert_eq!(parsed.device_id.as_deref(), Some("ld-0"));
        }

        // 4. Clear display buffer must NOT delete .jsonl files on disk
        hub.clear_device_logs(Some("ld-0"));
        assert!(hub.get_device_logs(Some("ld-0"), None).is_empty());
        assert!(active.exists(), "clearing UI logs must not delete disk jsonl");
    }
}
