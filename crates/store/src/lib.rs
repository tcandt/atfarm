pub mod account_store;
pub mod instance_store;
pub mod quest_execution;
pub mod quest_progress_evidence;
pub use account_store::{AccountCredential, AccountStore, AccountsLocalFile};
pub use instance_store::InstanceStore;

use atfarm_contracts::{
    AppSettings, CheckpointRecord, DeviceCapabilities, DeviceRecord, DeviceStatus, EventEnvelope,
    GoldHistoryEntry, ObservationQuality, ObservationSource, RunStatus, ServiceError,
    TaskConfigRecord, TaskPreferenceRecord, TaskRun,
};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const CURRENT_SCHEMA_VERSION: i64 = 3;

#[derive(Clone)]
pub struct SqliteStore {
    conn: Arc<Mutex<Connection>>,
    db_path: Option<PathBuf>,
    evidence_root: PathBuf,
}

impl SqliteStore {
    pub fn open_in_memory(evidence_root: impl Into<PathBuf>) -> Result<Self, ServiceError> {
        let conn = Connection::open_in_memory().map_err(|e| {
            ServiceError::new(
                "DB_OPEN_FAILED",
                format!("Không thể mở SQLite: {e}"),
                false,
                "init",
            )
        })?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: None,
            evidence_root: evidence_root.into(),
        };
        store.initialize_and_migrate("init")?;
        Ok(store)
    }

    pub fn open_file(
        db_path: impl Into<PathBuf>,
        evidence_root: impl Into<PathBuf>,
    ) -> Result<Self, ServiceError> {
        let db_path = db_path.into();
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                ServiceError::new(
                    "DB_DIR_FAILED",
                    format!("Không thể tạo thư mục DB: {e}"),
                    false,
                    "init",
                )
            })?;
        }
        let conn = Connection::open(&db_path).map_err(|e| {
            ServiceError::new(
                "DB_OPEN_FAILED",
                format!("Không thể mở SQLite: {e}"),
                false,
                "init",
            )
        })?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path: Some(db_path),
            evidence_root: evidence_root.into(),
        };
        store.initialize_and_migrate("init")?;
        Ok(store)
    }

    pub fn initialize_and_migrate(&self, correlation_id: &str) -> Result<(), ServiceError> {
        let mut conn = self.conn.lock().map_err(|_| {
            ServiceError::new(
                "DB_LOCK_POISONED",
                "Lỗi khóa cơ sở dữ liệu",
                false,
                correlation_id,
            )
        })?;

        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
            .map_err(|e| {
                ServiceError::new(
                    "DB_PRAGMA_FAILED",
                    format!("Không thể cấu hình WAL/FK: {e}"),
                    false,
                    correlation_id,
                )
            })?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            )",
            [],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_MIGRATION_TABLE_FAILED",
                format!("Lỗi bảng schema_migrations: {e}"),
                false,
                correlation_id,
            )
        })?;

        let current_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .map_err(|e| {
                ServiceError::new(
                    "DB_VERSION_QUERY_FAILED",
                    format!("Lỗi kiểm tra phiên bản DB: {e}"),
                    false,
                    correlation_id,
                )
            })?;

        if current_version > CURRENT_SCHEMA_VERSION {
            return Err(ServiceError::new(
                "DB_NEWER_SCHEMA_UNSUPPORTED",
                format!(
                    "Cơ sở dữ liệu có schema v{current_version} mới hơn runtime hiện tại (v{CURRENT_SCHEMA_VERSION})"
                ),
                false,
                correlation_id,
            ));
        }

        if current_version < CURRENT_SCHEMA_VERSION {
            if let Some(ref db_path) = self.db_path {
                if db_path.exists() && current_version > 0 {
                    // SQLite copies a coherent database, including committed WAL pages.
                    let backup_path = db_path.with_extension(format!(
                        "v{current_version}-{}.bak", uuid::Uuid::new_v4()
                    ));
                    conn.execute("VACUUM INTO ?1", [backup_path.to_string_lossy().as_ref()])
                        .and_then(|_| {
                            fs::OpenOptions::new().read(true).write(true).open(&backup_path)
                                .and_then(|file| file.sync_all())
                                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))
                        })
                        .map_err(|e| ServiceError::new(
                            "DB_MIGRATION_BACKUP_FAILED", e.to_string(), false, correlation_id,
                        ))?;
                }
            }

            let tx = conn.transaction().map_err(|e| {
                ServiceError::new(
                    "DB_TX_FAILED",
                    format!("Không thể bắt đầu transaction migration: {e}"),
                    false,
                    correlation_id,
                )
            })?;

            tx.execute_batch(
                "
                CREATE TABLE IF NOT EXISTS devices (
                    id TEXT PRIMARY KEY,
                    endpoint TEXT NOT NULL UNIQUE,
                    alias TEXT NOT NULL,
                    identity TEXT,
                    approved INTEGER NOT NULL DEFAULT 0,
                    enabled_preference INTEGER NOT NULL DEFAULT 0,
                    intent_revision INTEGER NOT NULL DEFAULT 1,
                    first_seen_at TEXT NOT NULL,
                    last_seen_at TEXT,
                    last_status TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS device_sessions (
                    device_id TEXT NOT NULL,
                    generation INTEGER NOT NULL,
                    connected_at TEXT NOT NULL,
                    ended_at TEXT,
                    capability_json TEXT,
                    PRIMARY KEY (device_id, generation),
                    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS task_catalog (
                    id TEXT PRIMARY KEY,
                    version TEXT NOT NULL,
                    title TEXT NOT NULL,
                    availability TEXT NOT NULL,
                    revision_hash TEXT NOT NULL,
                    manifest_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS task_configs (
                    device_id TEXT NOT NULL,
                    task_id TEXT NOT NULL,
                    revision INTEGER NOT NULL,
                    schema_version INTEGER NOT NULL,
                    config_json TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    PRIMARY KEY (device_id, task_id, revision)
                );

                CREATE TABLE IF NOT EXISTS task_preferences (
                    device_id TEXT NOT NULL,
                    task_id TEXT NOT NULL,
                    enabled INTEGER NOT NULL,
                    priority INTEGER NOT NULL,
                    intent_revision INTEGER NOT NULL,
                    PRIMARY KEY (device_id, task_id)
                );

                CREATE TABLE IF NOT EXISTS runs (
                    id TEXT PRIMARY KEY,
                    device_id TEXT NOT NULL,
                    generation INTEGER NOT NULL,
                    task_id TEXT NOT NULL,
                    task_revision TEXT NOT NULL,
                    config_revision INTEGER NOT NULL,
                    state TEXT NOT NULL,
                    branch_id TEXT,
                    checkpoint_id TEXT,
                    start_at TEXT NOT NULL,
                    end_at TEXT,
                    failure_code TEXT,
                    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS checkpoints (
                    run_id TEXT NOT NULL,
                    sequence INTEGER NOT NULL,
                    branch_id TEXT NOT NULL,
                    revision TEXT NOT NULL,
                    evidence_refs_json TEXT NOT NULL,
                    pending_intent TEXT,
                    committed_at TEXT NOT NULL,
                    PRIMARY KEY (run_id, sequence),
                    FOREIGN KEY (run_id) REFERENCES runs(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS observations (
                    id TEXT PRIMARY KEY,
                    device_id TEXT NOT NULL,
                    generation INTEGER NOT NULL,
                    frame_id TEXT,
                    field TEXT NOT NULL,
                    value_text TEXT,
                    currency_kind TEXT,
                    character_key TEXT,
                    source TEXT NOT NULL,
                    quality TEXT NOT NULL,
                    observed_at TEXT NOT NULL,
                    evidence_refs_json TEXT NOT NULL,
                    FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE
                );

                CREATE TABLE IF NOT EXISTS events (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    run_id TEXT,
                    device_id TEXT,
                    seq INTEGER NOT NULL,
                    time TEXT NOT NULL,
                    code TEXT NOT NULL,
                    correlation_id TEXT NOT NULL,
                    safe_payload_json TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS evidence (
                    digest TEXT PRIMARY KEY,
                    mime TEXT NOT NULL,
                    relative_path TEXT NOT NULL,
                    bytes INTEGER NOT NULL,
                    captured_at TEXT NOT NULL,
                    retention_class TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    version INTEGER NOT NULL,
                    value_json TEXT NOT NULL
                );
                ",
            )
            .map_err(|e| {
                ServiceError::new(
                    "DB_MIGRATION_EXEC_FAILED",
                    format!("Lỗi thực thi migration v1: {e}"),
                    false,
                    correlation_id,
                )
            })?;

            tx.execute_batch(include_str!("quest_execution.sql")).map_err(|e| {
                ServiceError::new("DB_QUEST_MIGRATION_FAILED", e.to_string(), false, correlation_id)
            })?;
            tx.execute_batch(include_str!("quest_progress_evidence.sql")).map_err(|e| {
                ServiceError::new("DB_PROGRESS_EVIDENCE_MIGRATION_FAILED", e.to_string(), false, correlation_id)
            })?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![CURRENT_SCHEMA_VERSION, chrono::Utc::now().to_rfc3339()],
            )
            .map_err(|e| {
                ServiceError::new(
                    "DB_MIGRATION_RECORD_FAILED",
                    format!("Lỗi ghi nhận version migration: {e}"),
                    false,
                    correlation_id,
                )
            })?;

            tx.commit().map_err(|e| {
                ServiceError::new(
                    "DB_MIGRATION_COMMIT_FAILED",
                    format!("Lỗi commit migration: {e}"),
                    false,
                    correlation_id,
                )
            })?;
        }

        conn.execute_batch(include_str!("event_safety.sql")).map_err(|e|
            ServiceError::new("DB_EVENT_SAFETY_MIGRATION_FAILED", e.to_string(), false, correlation_id))?;
        drop(conn);
        // Crash reconciliation: mark any active runs from prior process as Blocked (INTERRUPTED_BY_RESTART).
        self.reconcile_interrupted_runs_on_startup(correlation_id)?;
        Ok(())
    }

    /// Marks any non-terminal runs from a previous process as Blocked with INTERRUPTED_BY_RESTART (ATF-19-04, ATF-V5-16).
    pub fn reconcile_interrupted_runs_on_startup(
        &self,
        correlation_id: &str,
    ) -> Result<usize, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let now = chrono::Utc::now().to_rfc3339();
        let affected = conn
            .execute(
                "UPDATE runs
                 SET state = 'blocked',
                     failure_code = 'INTERRUPTED_BY_RESTART',
                     end_at = ?1
                 WHERE state IN ('preflight', 'running', 'pausing', 'paused', 'stopping')",
                params![now],
            )
            .map_err(|e| {
                ServiceError::new(
                    "DB_CRASH_RECONCILE_FAILED",
                    format!("Lỗi phục hồi trạng thái run sau khởi động: {e}"),
                    false,
                    correlation_id,
                )
            })?;
        Ok(affected)
    }

    pub fn upsert_device(
        &self,
        record: &DeviceRecord,
        correlation_id: &str,
    ) -> Result<DeviceRecord, ServiceError> {
        let mut conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;

        // Check alias conflict for distinct endpoints (ATF-07-04)
        let alias_conflict: Option<String> = conn
            .query_row(
                "SELECT endpoint FROM devices WHERE alias = ?1 AND endpoint != ?2",
                params![record.label, record.endpoint],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        if let Some(conflicting_ep) = alias_conflict {
            return Err(ServiceError::new(
                "ALIAS_CONFLICT",
                format!(
                    "Tên gợi nhớ '{}' đã được dùng cho endpoint {}",
                    record.label, conflicting_ep
                ),
                false,
                correlation_id,
            ));
        }

        let tx = conn
            .transaction()
            .map_err(|e| ServiceError::new("DB_TX_FAILED", e.to_string(), false, correlation_id))?;

        let status_str = serde_json::to_value(record.status)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "unknown".to_string());

        tx.execute(
            "INSERT INTO devices (
                id, endpoint, alias, identity, approved, enabled_preference, intent_revision,
                first_seen_at, last_seen_at, last_status
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(endpoint) DO UPDATE SET
                alias = excluded.alias,
                identity = COALESCE(excluded.identity, devices.identity),
                approved = excluded.approved,
                enabled_preference = excluded.enabled_preference,
                intent_revision = excluded.intent_revision,
                last_seen_at = COALESCE(excluded.last_seen_at, devices.last_seen_at),
                last_status = excluded.last_status",
            params![
                record.id,
                record.endpoint,
                record.label,
                record.identity_fingerprint,
                record.approved as i32,
                record.enabled_preference as i32,
                record.intent_revision as i64,
                record.first_seen_at,
                record.last_seen_at,
                status_str,
            ],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_DEVICE_UPSERT_FAILED",
                format!("Không thể lưu thiết bị: {e}"),
                false,
                correlation_id,
            )
        })?;

        let stored_id: String = tx
            .query_row(
                "SELECT id FROM devices WHERE endpoint = ?1",
                params![record.endpoint],
                |row| row.get(0),
            )
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        if record.generation > 0 {
            let cap_json = record
                .capabilities
                .as_ref()
                .and_then(|c| serde_json::to_string(c).ok());
            tx.execute(
                "INSERT INTO device_sessions (device_id, generation, connected_at, capability_json)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(device_id, generation) DO UPDATE SET
                    capability_json = COALESCE(excluded.capability_json, device_sessions.capability_json)",
                params![
                    stored_id,
                    record.generation as i64,
                    record.last_seen_at.clone().unwrap_or_else(|| record.first_seen_at.clone()),
                    cap_json
                ],
            )
            .map_err(|e| {
                ServiceError::new("DB_SESSION_UPSERT_FAILED", e.to_string(), false, correlation_id)
            })?;
        }

        tx.commit().map_err(|e| {
            ServiceError::new("DB_COMMIT_FAILED", e.to_string(), false, correlation_id)
        })?;

        drop(conn);
        self.get_device_by_endpoint(&record.endpoint, correlation_id)?
            .ok_or_else(|| {
                ServiceError::new(
                    "DB_DEVICE_NOT_FOUND",
                    "Không tìm thấy thiết bị vừa lưu",
                    false,
                    correlation_id,
                )
            })
    }

    pub fn get_device_by_endpoint(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<Option<DeviceRecord>, ServiceError> {
        let all = self.list_devices(correlation_id)?;
        Ok(all.into_iter().find(|d| d.endpoint == endpoint))
    }

    /// Loads persisted devices. Note: `armed` is always false on load from SQLite (Section 08.2.1 / ATF-V5-16).
    pub fn list_devices(&self, correlation_id: &str) -> Result<Vec<DeviceRecord>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;

        let mut stmt = conn
            .prepare(
                "SELECT d.id, d.endpoint, d.alias, d.identity, d.approved, d.enabled_preference,
                        d.intent_revision, d.first_seen_at, d.last_seen_at, d.last_status,
                        COALESCE((SELECT MAX(s.generation) FROM device_sessions s WHERE s.device_id = d.id), 0) as gen,
                        (SELECT s.capability_json FROM device_sessions s WHERE s.device_id = d.id ORDER BY s.generation DESC LIMIT 1) as cap_json
                 FROM devices d
                 ORDER BY d.first_seen_at ASC",
            )
            .map_err(|e| {
                ServiceError::new("DB_PREPARE_FAILED", e.to_string(), false, correlation_id)
            })?;

        let rows = stmt
            .query_map([], |row| {
                let status_str: String = row.get(9)?;
                let status: DeviceStatus =
                    serde_json::from_value(serde_json::Value::String(status_str))
                        .unwrap_or(DeviceStatus::Unknown);
                let cap_json: Option<String> = row.get(11)?;
                let capabilities: Option<DeviceCapabilities> =
                    cap_json.and_then(|s| serde_json::from_str(&s).ok());
                Ok(DeviceRecord {
                    id: row.get(0)?,
                    endpoint: row.get(1)?,
                    label: row.get(2)?,
                    identity_fingerprint: row.get(3)?,
                    approved: row.get::<_, i32>(4)? != 0,
                    enabled_preference: row.get::<_, i32>(5)? != 0,
                    // Normative contract 08.2.1: armed never persists across restarts
                    armed: false,
                    intent_revision: row.get::<_, i64>(6)? as u64,
                    first_seen_at: row.get(7)?,
                    last_seen_at: row.get(8)?,
                    status,
                    generation: row.get::<_, i64>(10)? as u64,
                    capabilities,
                })
            })
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let mut devices = Vec::new();
        for r in rows {
            devices.push(r.map_err(|e| {
                ServiceError::new("DB_ROW_FAILED", e.to_string(), false, correlation_id)
            })?);
        }
        Ok(devices)
    }

    pub fn save_task_config(
        &self,
        device_id: &str,
        task_id: &str,
        expected_revision: u64,
        schema_version: u32,
        config_json: &serde_json::Value,
        correlation_id: &str,
    ) -> Result<TaskConfigRecord, ServiceError> {
        let mut conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let tx = conn
            .transaction()
            .map_err(|e| ServiceError::new("DB_TX_FAILED", e.to_string(), false, correlation_id))?;

        let current_rev: u64 = tx
            .query_row(
                "SELECT COALESCE(MAX(revision), 0) FROM task_configs WHERE device_id = ?1 AND task_id = ?2",
                params![device_id, task_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(|e| ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id))?
            as u64;

        if current_rev != expected_revision {
            return Err(ServiceError::new(
                "REVISION_CONFLICT",
                format!(
                    "Xung đột phiên bản cấu hình: mong đợi revision {expected_revision}, hiện tại là {current_rev}"
                ),
                true,
                correlation_id,
            ));
        }

        let next_rev = current_rev + 1;
        let now = chrono::Utc::now().to_rfc3339();
        let serialized = serde_json::to_string(config_json).map_err(|e| {
            ServiceError::new(
                "JSON_SERIALIZE_FAILED",
                e.to_string(),
                false,
                correlation_id,
            )
        })?;

        tx.execute(
            "INSERT INTO task_configs (device_id, task_id, revision, schema_version, config_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                device_id,
                task_id,
                next_rev as i64,
                schema_version as i64,
                serialized,
                now
            ],
        )
        .map_err(|e| {
            ServiceError::new("DB_CONFIG_SAVE_FAILED", e.to_string(), false, correlation_id)
        })?;

        tx.commit().map_err(|e| {
            ServiceError::new("DB_COMMIT_FAILED", e.to_string(), false, correlation_id)
        })?;

        Ok(TaskConfigRecord {
            device_id: device_id.to_string(),
            task_id: task_id.to_string(),
            revision: next_rev,
            schema_version,
            config_json: config_json.clone(),
            updated_at: now,
        })
    }

    pub fn get_latest_task_config(
        &self,
        device_id: &str,
        task_id: &str,
        correlation_id: &str,
    ) -> Result<Option<TaskConfigRecord>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;

        conn.query_row(
            "SELECT device_id, task_id, revision, schema_version, config_json, updated_at
             FROM task_configs
             WHERE device_id = ?1 AND task_id = ?2
             ORDER BY revision DESC
             LIMIT 1",
            params![device_id, task_id],
            |row| {
                let raw: String = row.get(4)?;
                let config_json: serde_json::Value =
                    serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
                Ok(TaskConfigRecord {
                    device_id: row.get(0)?,
                    task_id: row.get(1)?,
                    revision: row.get::<_, i64>(2)? as u64,
                    schema_version: row.get::<_, i64>(3)? as u32,
                    config_json,
                    updated_at: row.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id))
    }

    pub fn get_task_config_by_revision(
        &self,
        device_id: &str,
        task_id: &str,
        revision: u64,
        correlation_id: &str,
    ) -> Result<Option<TaskConfigRecord>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;

        conn.query_row(
            "SELECT device_id, task_id, revision, schema_version, config_json, updated_at
             FROM task_configs
             WHERE device_id = ?1 AND task_id = ?2 AND revision = ?3",
            params![device_id, task_id, revision as i64],
            |row| {
                let raw: String = row.get(4)?;
                let config_json: serde_json::Value =
                    serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
                Ok(TaskConfigRecord {
                    device_id: row.get(0)?,
                    task_id: row.get(1)?,
                    revision: row.get::<_, i64>(2)? as u64,
                    schema_version: row.get::<_, i64>(3)? as u32,
                    config_json,
                    updated_at: row.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id))
    }

    pub fn upsert_task_preference(
        &self,
        pref: &TaskPreferenceRecord,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        conn.execute(
            "INSERT INTO task_preferences (device_id, task_id, enabled, priority, intent_revision)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(device_id, task_id) DO UPDATE SET
                enabled = excluded.enabled,
                priority = excluded.priority,
                intent_revision = excluded.intent_revision",
            params![
                pref.device_id,
                pref.task_id,
                pref.enabled as i32,
                pref.priority as i64,
                pref.intent_revision as i64,
            ],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_PREF_UPSERT_FAILED",
                e.to_string(),
                false,
                correlation_id,
            )
        })?;
        Ok(())
    }

    pub fn list_task_preferences(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<Vec<TaskPreferenceRecord>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let mut stmt = conn
            .prepare(
                "SELECT device_id, task_id, enabled, priority, intent_revision
                 FROM task_preferences
                 WHERE device_id = ?1
                 ORDER BY priority ASC, task_id ASC",
            )
            .map_err(|e| {
                ServiceError::new("DB_PREPARE_FAILED", e.to_string(), false, correlation_id)
            })?;
        let rows = stmt
            .query_map(params![device_id], |row| {
                Ok(TaskPreferenceRecord {
                    device_id: row.get(0)?,
                    task_id: row.get(1)?,
                    enabled: row.get::<_, i32>(2)? != 0,
                    priority: row.get::<_, i64>(3)? as u32,
                    intent_revision: row.get::<_, i64>(4)? as u64,
                })
            })
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let mut prefs = Vec::new();
        for r in rows {
            prefs.push(r.map_err(|e| {
                ServiceError::new("DB_ROW_FAILED", e.to_string(), false, correlation_id)
            })?);
        }
        Ok(prefs)
    }

    pub fn save_run(&self, run: &TaskRun, correlation_id: &str) -> Result<(), ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let state_str = serde_json::to_value(run.status)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "idle".to_string());
        conn.execute(
            "INSERT INTO runs (
                id, device_id, generation, task_id, task_revision, config_revision,
                state, branch_id, checkpoint_id, start_at, end_at, failure_code
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                state = excluded.state,
                branch_id = excluded.branch_id,
                checkpoint_id = excluded.checkpoint_id,
                end_at = excluded.end_at,
                failure_code = excluded.failure_code",
            params![
                run.id,
                run.device_id,
                run.generation as i64,
                run.task_id,
                run.revision,
                run.config_revision as i64,
                state_str,
                run.branch_id,
                run.checkpoint_id,
                run.started_at,
                run.ended_at,
                run.error_code,
            ],
        )
        .map_err(|e| {
            ServiceError::new("DB_RUN_SAVE_FAILED", e.to_string(), false, correlation_id)
        })?;
        Ok(())
    }

    pub fn list_runs_for_device(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<Vec<TaskRun>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let mut stmt = conn
            .prepare(
                "SELECT id, device_id, generation, task_id, task_revision, config_revision,
                        state, branch_id, checkpoint_id, start_at, end_at, failure_code
                 FROM runs
                 WHERE device_id = ?1
                 ORDER BY start_at DESC",
            )
            .map_err(|e| {
                ServiceError::new("DB_PREPARE_FAILED", e.to_string(), false, correlation_id)
            })?;
        let rows = stmt
            .query_map(params![device_id], |row| {
                let state_str: String = row.get(6)?;
                let status: RunStatus =
                    serde_json::from_value(serde_json::Value::String(state_str))
                        .unwrap_or(RunStatus::Idle);
                Ok(TaskRun {
                    id: row.get(0)?,
                    device_id: row.get(1)?,
                    generation: row.get::<_, i64>(2)? as u64,
                    task_id: row.get(3)?,
                    revision: row.get(4)?,
                    config_revision: row.get::<_, i64>(5)? as u64,
                    status,
                    branch_id: row.get(7)?,
                    checkpoint_id: row.get(8)?,
                    started_at: row.get(9)?,
                    ended_at: row.get(10)?,
                    error_code: row.get(11)?,
                    is_mock: false,
                })
            })
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let mut runs = Vec::new();
        for r in rows {
            runs.push(r.map_err(|e| {
                ServiceError::new("DB_ROW_FAILED", e.to_string(), false, correlation_id)
            })?);
        }
        Ok(runs)
    }

    /// Commits a checkpoint and an ordered event atomically in one transaction (ATF-20-04).
    /// Idempotent if `(run_id, sequence)` already exists with identical branch_id and revision.
    pub fn commit_checkpoint_with_event(
        &self,
        checkpoint: &CheckpointRecord,
        event: &EventEnvelope,
        correlation_id: &str,
    ) -> Result<bool, ServiceError> {
        let mut conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let tx = conn
            .transaction()
            .map_err(|e| ServiceError::new("DB_TX_FAILED", e.to_string(), false, correlation_id))?;

        let existing: Option<(String, String)> = tx
            .query_row(
                "SELECT branch_id, revision FROM checkpoints WHERE run_id = ?1 AND sequence = ?2",
                params![checkpoint.run_id, checkpoint.sequence as i64],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        if let Some((b_id, rev)) = existing {
            if b_id == checkpoint.branch_id && rev == checkpoint.revision {
                return Ok(true); // Idempotent duplicate write
            }
            return Err(ServiceError::new(
                "CHECKPOINT_SEQUENCE_CONFLICT",
                format!(
                    "Sequence {} đã tồn tại với branch/revision khác",
                    checkpoint.sequence
                ),
                false,
                correlation_id,
            ));
        }

        let refs_json = serde_json::to_string(&checkpoint.evidence_refs).unwrap_or_default();
        tx.execute(
            "INSERT INTO checkpoints (
                run_id, sequence, branch_id, revision, evidence_refs_json, pending_intent, committed_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                checkpoint.run_id,
                checkpoint.sequence as i64,
                checkpoint.branch_id,
                checkpoint.revision,
                refs_json,
                checkpoint.pending_intent,
                checkpoint.committed_at,
            ],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_CHECKPOINT_WRITE_FAILED",
                format!("Lỗi ghi checkpoint: {e}"),
                true,
                correlation_id,
            )
        })?;

        let payload_json = serde_json::to_string(&event.payload).unwrap_or_else(|_| "{}".into());
        tx.execute(
            "INSERT INTO events (run_id, device_id, seq, time, code, correlation_id, safe_payload_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event.run_id,
                event.device_id,
                event.seq as i64,
                event.timestamp,
                event.r#type,
                event.correlation_id,
                payload_json,
            ],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_EVENT_WRITE_FAILED",
                format!("Lỗi ghi event cùng checkpoint: {e}"),
                true,
                correlation_id,
            )
        })?;

        tx.commit().map_err(|e| {
            ServiceError::new("DB_COMMIT_FAILED", e.to_string(), true, correlation_id)
        })?;
        Ok(false)
    }

    pub fn list_checkpoints(
        &self,
        run_id: &str,
        correlation_id: &str,
    ) -> Result<Vec<CheckpointRecord>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let mut stmt = conn
            .prepare(
                "SELECT run_id, sequence, branch_id, revision, evidence_refs_json, pending_intent, committed_at
                 FROM checkpoints
                 WHERE run_id = ?1
                 ORDER BY sequence ASC",
            )
            .map_err(|e| {
                ServiceError::new("DB_PREPARE_FAILED", e.to_string(), false, correlation_id)
            })?;
        let rows = stmt
            .query_map(params![run_id], |row| {
                let refs_str: String = row.get(4)?;
                let evidence_refs: Vec<String> =
                    serde_json::from_str(&refs_str).unwrap_or_default();
                Ok(CheckpointRecord {
                    run_id: row.get(0)?,
                    sequence: row.get::<_, i64>(1)? as u64,
                    branch_id: row.get(2)?,
                    revision: row.get(3)?,
                    evidence_refs,
                    pending_intent: row.get(5)?,
                    committed_at: row.get(6)?,
                })
            })
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let mut list = Vec::new();
        for r in rows {
            list.push(r.map_err(|e| {
                ServiceError::new("DB_ROW_FAILED", e.to_string(), false, correlation_id)
            })?);
        }
        Ok(list)
    }

    /// Records an observation. Unknown values MUST be stored as SQL NULL (`value_text = None`), never numeric zero (Section 09).
    #[allow(clippy::too_many_arguments)]
    pub fn insert_observation(
        &self,
        device_id: &str,
        generation: u64,
        frame_id: Option<&str>,
        field: &str,
        value_text: Option<&str>,
        currency_kind: Option<&str>,
        character_key: Option<&str>,
        source: ObservationSource,
        quality: ObservationQuality,
        observed_at: &str,
        evidence_ids: &[String],
        correlation_id: &str,
    ) -> Result<String, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let id = uuid::Uuid::new_v4().to_string();
        let source_str = serde_json::to_value(source)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "screen".to_string());
        let quality_str = serde_json::to_value(quality)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| "unknown".to_string());
        let stored_value = if quality == ObservationQuality::Unknown {
            None
        } else {
            value_text
        };
        let refs_json = serde_json::to_string(evidence_ids).unwrap_or_else(|_| "[]".to_string());

        conn.execute(
            "INSERT INTO observations (
                id, device_id, generation, frame_id, field, value_text,
                currency_kind, character_key, source, quality, observed_at, evidence_refs_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id,
                device_id,
                generation as i64,
                frame_id,
                field,
                stored_value,
                currency_kind,
                character_key,
                source_str,
                quality_str,
                observed_at,
                refs_json,
            ],
        )
        .map_err(|e| {
            ServiceError::new(
                "DB_OBSERVATION_FAILED",
                e.to_string(),
                false,
                correlation_id,
            )
        })?;
        Ok(id)
    }

    /// Queries gold history for a device and computes comparable deltas only between consecutive
    /// verified observations of the same currency_kind and character_key (Section 03.5 / ATF-V5-10).
    pub fn list_gold_history(
        &self,
        device_id: &str,
        limit: usize,
        correlation_id: &str,
    ) -> Result<Vec<GoldHistoryEntry>, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let mut stmt = conn
            .prepare(
                "SELECT id, device_id, generation, frame_id, value_text, currency_kind,
                        character_key, source, quality, observed_at
                 FROM observations
                 WHERE device_id = ?1 AND field = 'gold'
                 ORDER BY observed_at ASC",
            )
            .map_err(|e| {
                ServiceError::new("DB_PREPARE_FAILED", e.to_string(), false, correlation_id)
            })?;
        let rows = stmt
            .query_map(params![device_id], |row| {
                let val_opt: Option<String> = row.get(4)?;
                let curr_opt: Option<String> = row.get(5)?;
                let src_str: String = row.get(7)?;
                let qual_str: String = row.get(8)?;
                let source: ObservationSource =
                    serde_json::from_value(serde_json::Value::String(src_str))
                        .unwrap_or(ObservationSource::Screen);
                let quality: ObservationQuality =
                    serde_json::from_value(serde_json::Value::String(qual_str))
                        .unwrap_or(ObservationQuality::Unknown);
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)? as u64,
                    row.get::<_, Option<String>>(3)?,
                    val_opt.unwrap_or_else(|| "—".to_string()),
                    curr_opt.unwrap_or_else(|| "unknown".to_string()),
                    row.get::<_, Option<String>>(6)?,
                    source,
                    quality,
                    row.get::<_, String>(9)?,
                ))
            })
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let mut entries: Vec<GoldHistoryEntry> = Vec::new();
        let mut prev_comparable: Option<(u128, String, Option<String>)> = None;

        for r in rows {
            let (
                id,
                dev_id,
                gen,
                frame_id,
                amount_str,
                currency_kind,
                character_key,
                source,
                quality,
                observed_at,
            ) = r.map_err(|e| {
                ServiceError::new("DB_ROW_FAILED", e.to_string(), false, correlation_id)
            })?;

            let mut comparable_delta = None;
            if quality == ObservationQuality::Verified && currency_kind != "unknown" {
                if let Ok(curr_val) = amount_str.parse::<u128>() {
                    if let Some((prev_val, ref prev_curr, ref prev_char)) = prev_comparable {
                        if *prev_curr == currency_kind
                            && prev_char.is_some()
                            && *prev_char == character_key
                        {
                            if curr_val >= prev_val {
                                comparable_delta = Some(format!("+{}", curr_val - prev_val));
                            } else {
                                comparable_delta = Some(format!("-{}", prev_val - curr_val));
                            }
                        }
                    }
                    prev_comparable =
                        Some((curr_val, currency_kind.clone(), character_key.clone()));
                }
            } else {
                prev_comparable = None;
            }

            entries.push(GoldHistoryEntry {
                id,
                device_id: dev_id,
                generation: gen,
                amount_decimal: amount_str,
                currency_kind,
                character_key,
                quality,
                source,
                observed_at,
                frame_id,
                comparable_delta,
            });
        }

        entries.reverse();
        entries.truncate(limit);
        Ok(entries)
    }

    /// Registers an evidence file within `evidence_root`, rejecting path traversal or hash mismatch (ATF-20-05, E2E-025).
    pub fn register_evidence(
        &self,
        expected_digest: &str,
        mime: &str,
        relative_path: &str,
        retention_class: &str,
        correlation_id: &str,
    ) -> Result<PathBuf, ServiceError> {
        let rel = Path::new(relative_path);
        if rel.is_absolute()
            || relative_path.contains('\\')
            || rel.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::Prefix(_) | Component::RootDir
                )
            })
        {
            return Err(ServiceError::new(
                "EVIDENCE_PATH_TRAVERSAL",
                "Đường dẫn evidence không hợp lệ hoặc vượt khỏi thư mục gốc",
                false,
                correlation_id,
            ));
        }

        let full_path = self.evidence_root.join(rel);
        let bytes = fs::read(&full_path).map_err(|e| {
            ServiceError::new(
                "EVIDENCE_FILE_MISSING",
                format!("Không tìm thấy tệp evidence: {e}"),
                false,
                correlation_id,
            )
        })?;

        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual_digest = hex::encode(hasher.finalize());

        if !actual_digest.eq_ignore_ascii_case(expected_digest) {
            return Err(ServiceError::new(
                "EVIDENCE_HASH_MISMATCH",
                format!(
                    "SHA-256 của evidence không khớp (mong đợi {expected_digest}, thực tế {actual_digest})"
                ),
                false,
                correlation_id,
            ));
        }

        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        conn.execute(
            "INSERT INTO evidence (digest, mime, relative_path, bytes, captured_at, retention_class)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(digest) DO UPDATE SET
                relative_path = excluded.relative_path,
                bytes = excluded.bytes",
            params![
                actual_digest,
                mime,
                relative_path,
                bytes.len() as i64,
                chrono::Utc::now().to_rfc3339(),
                retention_class,
            ],
        )
        .map_err(|e| {
            ServiceError::new("DB_EVIDENCE_FAILED", e.to_string(), false, correlation_id)
        })?;

        Ok(full_path)
    }

    pub fn verify_evidence_digest(
        &self,
        digest: &str,
        correlation_id: &str,
    ) -> Result<bool, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let rel_path: Option<String> = conn
            .query_row(
                "SELECT relative_path FROM evidence WHERE digest = ?1",
                params![digest],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        let Some(rel_path) = rel_path else {
            return Ok(false);
        };
        let full_path = self.evidence_root.join(rel_path);
        let Ok(bytes) = fs::read(full_path) else {
            return Ok(false);
        };
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = hex::encode(hasher.finalize());
        Ok(actual.eq_ignore_ascii_case(digest))
    }

    pub fn save_settings(
        &self,
        settings: &AppSettings,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        settings.utilities.validate(correlation_id)?;
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let json_str = serde_json::to_string(settings).map_err(|e| {
            ServiceError::new(
                "JSON_SERIALIZE_FAILED",
                e.to_string(),
                false,
                correlation_id,
            )
        })?;
        conn.execute(
            "INSERT INTO settings (key, version, value_json) VALUES ('app_settings', 1, ?1)
             ON CONFLICT(key) DO UPDATE SET version = version + 1, value_json = excluded.value_json",
            params![json_str],
        )
        .map_err(|e| {
            ServiceError::new("DB_SETTINGS_SAVE_FAILED", e.to_string(), false, correlation_id)
        })?;
        Ok(())
    }

    pub fn load_settings(&self, correlation_id: &str) -> Result<AppSettings, ServiceError> {
        let conn = self.conn.lock().map_err(|_| {
            ServiceError::new("DB_LOCK_POISONED", "Lỗi khóa DB", false, correlation_id)
        })?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| {
                ServiceError::new("DB_QUERY_FAILED", e.to_string(), false, correlation_id)
            })?;

        match raw {
            Some(s) => serde_json::from_str(&s).map_err(|e| {
                ServiceError::new(
                    "SETTINGS_PARSE_FAILED",
                    e.to_string(),
                    false,
                    correlation_id,
                )
            }),
            None => Ok(AppSettings::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_contracts::APPROVED_MVP_ENDPOINT;
    use tempfile::TempDir;

    #[test]
    fn test_device_persistence_and_restart_disarm_atf_20_01_atf_v5_16() {
        let tmp = TempDir::new().unwrap();
        let db_file = tmp.path().join("atfarm.db");
        let ev_dir = tmp.path().join("evidence");
        fs::create_dir_all(&ev_dir).unwrap();

        {
            let store = SqliteStore::open_file(&db_file, &ev_dir).unwrap();
            let dev = DeviceRecord {
                enabled_preference: true,
                armed: true, // process-scoped armed
                intent_revision: 3,
                id: "dev-s7".to_string(),
                endpoint: APPROVED_MVP_ENDPOINT.to_string(),
                label: "Galaxy S7".to_string(),
                status: DeviceStatus::Online,
                generation: 2,
                first_seen_at: "2026-11-26T08:00:00Z".to_string(),
                last_seen_at: Some("2026-11-26T08:05:00Z".to_string()),
                identity_fingerprint: Some("SM-G930F:herolte".to_string()),
                approved: true,
                capabilities: Some(DeviceCapabilities {
                    api_level: Some(29),
                    width: Some(960),
                    height: Some(540),
                    physical_width: Some(1440),
                    physical_height: Some(2560),
                    override_width: Some(540),
                    override_height: Some(960),
                    rotation: Some(1),
                    model: Some("SM-G930F".to_string()),
                    abi: Some("arm64-v8a".to_string()),
                    foreground_package: Some("com.blackhole.jx2mobile".to_string()),
                    game_version: Some("1.0.32".to_string()),
                }),
            };
            store.upsert_device(&dev, "corr-1").unwrap();

            // Simulate active run before crash
            let run = TaskRun {
                id: "run-1".to_string(),
                device_id: "dev-s7".to_string(),
                generation: 2,
                task_id: "tutorial".to_string(),
                revision: "rev-1".to_string(),
                config_revision: 1,
                status: RunStatus::Running,
                branch_id: Some("tutorial.da_tau".to_string()),
                checkpoint_id: None,
                error_code: None,
                started_at: "2026-11-26T08:05:00Z".to_string(),
                ended_at: None,
                is_mock: false,
            };
            store.save_run(&run, "corr-1").unwrap();
        }

        // Reopen DB (simulating process restart)
        let store2 = SqliteStore::open_file(&db_file, &ev_dir).unwrap();
        let loaded = store2
            .get_device_by_endpoint(APPROVED_MVP_ENDPOINT, "corr-2")
            .unwrap()
            .unwrap();
        assert_eq!(loaded.id, "dev-s7");
        assert_eq!(loaded.first_seen_at, "2026-11-26T08:00:00Z");
        assert!(
            !loaded.armed,
            "Armed MUST be false after restart (ATF-V5-16)"
        );

        let runs = store2.list_runs_for_device("dev-s7", "corr-2").unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Blocked);
        assert_eq!(
            runs[0].error_code.as_deref(),
            Some("INTERRUPTED_BY_RESTART")
        );
    }

    #[test]
    fn test_task_config_revision_conflict_atf_20_03() {
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open_in_memory(tmp.path()).unwrap();

        let cfg1 = serde_json::json!({"goalLevel": 10, "skipFinalLetter": false});
        let saved1 = store
            .save_task_config("dev-s7", "tutorial", 0, 1, &cfg1, "corr-1")
            .unwrap();
        assert_eq!(saved1.revision, 1);

        // Concurrent edit with stale expected_revision = 0 must fail
        let err = store
            .save_task_config("dev-s7", "tutorial", 0, 1, &cfg1, "corr-2")
            .unwrap_err();
        assert_eq!(err.code, "REVISION_CONFLICT");

        // Reload and save with expected_revision = 1 succeeds
        let saved2 = store
            .save_task_config("dev-s7", "tutorial", 1, 1, &cfg1, "corr-3")
            .unwrap();
        assert_eq!(saved2.revision, 2);
    }

    #[test]
    fn test_checkpoint_idempotent_commit_and_evidence_traversal_atf_20_04_atf_20_05() {
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open_in_memory(tmp.path()).unwrap();

        let dev = DeviceRecord {
            enabled_preference: false,
            armed: false,
            intent_revision: 1,
            id: "dev-s7".to_string(),
            endpoint: APPROVED_MVP_ENDPOINT.to_string(),
            label: "Galaxy S7".to_string(),
            status: DeviceStatus::Online,
            generation: 1,
            first_seen_at: "2026-11-26T08:00:00Z".to_string(),
            last_seen_at: None,
            identity_fingerprint: None,
            approved: true,
            capabilities: None,
        };
        store.upsert_device(&dev, "corr-1").unwrap();

        let run = TaskRun {
            id: "run-1".to_string(),
            device_id: "dev-s7".to_string(),
            generation: 1,
            task_id: "tutorial".to_string(),
            revision: "1.0.0".to_string(),
            config_revision: 1,
            status: RunStatus::Running,
            branch_id: Some("tutorial.preflight".to_string()),
            checkpoint_id: None,
            error_code: None,
            started_at: "2026-11-26T08:00:00Z".to_string(),
            ended_at: None,
            is_mock: false,
        };
        store.save_run(&run, "corr-1").unwrap();

        let cp = CheckpointRecord {
            run_id: "run-1".to_string(),
            sequence: 1,
            branch_id: "tutorial.preflight".to_string(),
            revision: "1.0.0".to_string(),
            evidence_refs: vec!["ev-1".to_string()],
            pending_intent: None,
            committed_at: "2026-11-26T08:00:01Z".to_string(),
        };
        let ev = EventEnvelope {
            schema_version: 1,
            seq: 1,
            r#type: "checkpoint.committed".to_string(),
            correlation_id: "corr-1".to_string(),
            device_id: Some("dev-s7".to_string()),
            run_id: Some("run-1".to_string()),
            timestamp: "2026-11-26T08:00:01Z".to_string(),
            payload: serde_json::json!({"sequence": 1}),
            severity: None,
        };

        let dup1 = store
            .commit_checkpoint_with_event(&cp, &ev, "corr-1")
            .unwrap();
        assert!(!dup1);
        let dup2 = store
            .commit_checkpoint_with_event(&cp, &ev, "corr-1")
            .unwrap();
        assert!(dup2);
        assert_eq!(store.list_checkpoints("run-1", "corr-1").unwrap().len(), 1);

        // Path traversal must be rejected (ATF-20-05)
        let err = store
            .register_evidence("abcd", "image/png", "../outside.png", "failure", "corr-1")
            .unwrap_err();
        assert_eq!(err.code, "EVIDENCE_PATH_TRAVERSAL");

        // Valid evidence registration and tamper detection (E2E-025)
        let frame_path = tmp.path().join("frames/f1.bin");
        fs::create_dir_all(frame_path.parent().unwrap()).unwrap();
        fs::write(&frame_path, b"TELEMETRY_DATA_123").unwrap();
        let mut hasher = Sha256::new();
        hasher.update(b"TELEMETRY_DATA_123");
        let digest = hex::encode(hasher.finalize());

        store
            .register_evidence(&digest, "application/octet-stream", "frames/f1.bin", "failure", "corr-1")
            .unwrap();
        assert!(store.verify_evidence_digest(&digest, "corr-1").unwrap());

        // Tamper with file
        fs::write(&frame_path, b"TAMPERED_DATA").unwrap();
        assert!(!store.verify_evidence_digest(&digest, "corr-1").unwrap());
    }
}
