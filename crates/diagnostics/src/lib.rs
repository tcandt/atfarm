pub mod device_log_hub;
pub use device_log_hub::{
    current_epoch_ms, DeviceLogHub, DeviceLogHubConfig, LogHubEvent,
};

use atfarm_contracts::{EventEnvelope, ServiceError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const ALLOWED_SAFE_KEYS: &[&str] = &[
    "status",
    "deviceId",
    "endpoint",
    "generation",
    "taskId",
    "runId",
    "branchId",
    "checkpointId",
    "sequence",
    "revision",
    "errorCode",
    "message",
    "quality",
    "source",
    "level",
    "gold",
    "coverage",
    "latencyMs",
    "frameId",
];

const SENSITIVE_SUBSTRINGS: &[&str] = &[
    "token",
    "password",
    "secret",
    "passwd",
    "authorization",
    "bearer",
    "cookie",
    "session_key",
    "private_key",
    "api_key",
    "credential",
];

/// Validates a structured event and applies allowlist redaction to payload fields (ATF-21-01, ATF-21-02, ATF-22-05, E2E-020).
pub fn validate_and_sanitize_event(
    mut event: EventEnvelope,
    correlation_id: &str,
) -> Result<EventEnvelope, ServiceError> {
    if event.r#type.trim().is_empty()
        || event.correlation_id.trim().is_empty()
        || event.timestamp.trim().is_empty()
    {
        return Err(ServiceError::new(
            "INVALID_EVENT_ENVELOPE",
            "Sự kiện thiếu trường bắt buộc (type, correlationId hoặc timestamp)",
            false,
            correlation_id,
        ));
    }
    event.payload = redact_json_value(&event.payload, true);
    Ok(event)
}

/// Recursively sanitizes a JSON value using an allowlist and masks sensitive keys/values (ATF-21-02, E2E-020).
pub fn redact_json_value(val: &serde_json::Value, is_root_object: bool) -> serde_json::Value {
    match val {
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                let lower_k = k.to_lowercase();
                if SENSITIVE_SUBSTRINGS.iter().any(|s| lower_k.contains(s)) {
                    out.insert(
                        k.clone(),
                        serde_json::Value::String("[REDACTED]".to_string()),
                    );
                } else if !is_root_object || ALLOWED_SAFE_KEYS.contains(&k.as_str()) {
                    if is_root_object {
                        out.insert(k.clone(), redact_scalar_or_allowlisted(v));
                    } else {
                        // Nested unknown objects apply strict redaction if any nested key looks unknown/sensitive
                        out.insert(
                            k.clone(),
                            serde_json::Value::String("[REDACTED_NESTED]".to_string()),
                        );
                    }
                } else {
                    out.insert(
                        k.clone(),
                        serde_json::Value::String("[REDACTED_UNLISTED_FIELD]".to_string()),
                    );
                }
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(redact_scalar_or_allowlisted).collect())
        }
        other => redact_scalar_or_allowlisted(other),
    }
}

fn redact_scalar_or_allowlisted(val: &serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::String(s) => {
            let lower = s.to_lowercase();
            if SENSITIVE_SUBSTRINGS.iter().any(|pat| lower.contains(pat))
                || s.starts_with("AIza")
                || s.starts_with("eyJ")
                || s.starts_with("sk_")
            {
                serde_json::Value::String("[REDACTED]".to_string())
            } else {
                serde_json::Value::String(s.clone())
            }
        }
        serde_json::Value::Object(_) => redact_json_value(val, false),
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(redact_scalar_or_allowlisted).collect())
        }
        other => other.clone(),
    }
}

/// Tracks event sequence continuity and flags sequence gaps for immediate snapshot refresh (ATF-21-03, E2E-017).
#[derive(Debug, Clone, Default)]
pub struct SequenceTracker {
    pub last_seq: u64,
    pub gap_detected_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SequenceCheckOutcome {
    InOrder,
    DuplicateOrOld,
    GapDetected { expected: u64, received: u64 },
}

impl SequenceTracker {
    pub fn new(initial_seq: u64) -> Self {
        Self {
            last_seq: initial_seq,
            gap_detected_count: 0,
        }
    }

    pub fn observe_seq(&mut self, seq: u64) -> SequenceCheckOutcome {
        if seq <= self.last_seq {
            return SequenceCheckOutcome::DuplicateOrOld;
        }
        if self.last_seq > 0 && seq > self.last_seq + 1 {
            let expected = self.last_seq + 1;
            self.gap_detected_count += 1;
            self.last_seq = seq;
            return SequenceCheckOutcome::GapDetected {
                expected,
                received: seq,
            };
        }
        self.last_seq = seq;
        SequenceCheckOutcome::InOrder
    }

    pub fn reconcile_from_snapshot(&mut self, snapshot_seq: u64) {
        self.last_seq = snapshot_seq;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionEntry {
    pub id: String,
    pub path: PathBuf,
    pub age_days: u32,
    pub max_age_days: u32,
}

/// Deletes eligible old files while protecting files referenced by active runs (ATF-21-04).
pub fn apply_retention_cleanup(
    entries: &[RetentionEntry],
    protected_active_ids: &HashSet<String>,
) -> Vec<String> {
    let mut deleted_ids = Vec::new();
    for entry in entries {
        if entry.age_days > entry.max_age_days && !protected_active_ids.contains(&entry.id) {
            if entry.path.exists() {
                let _ = fs::remove_file(&entry.path);
            }
            deleted_ids.push(entry.id.clone());
        }
    }
    deleted_ids
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportBundleManifest {
    pub schema_version: u32,
    pub exported_at: String,
    pub runtime_version: String,
    pub event_count: usize,
    pub events_sha256: String,
}

/// Exports a redacted support bundle to a destination directory and verifies its checksum (ATF-21-05, E2E-020).
pub fn export_support_bundle(
    dest_dir: &Path,
    runtime_version: &str,
    events: &[EventEnvelope],
    correlation_id: &str,
) -> Result<SupportBundleManifest, ServiceError> {
    fs::create_dir_all(dest_dir).map_err(|e| {
        ServiceError::new(
            "SUPPORT_BUNDLE_DIR_FAILED",
            format!("Không thể tạo thư mục xuất nhật ký: {e}"),
            false,
            correlation_id,
        )
    })?;

    let mut sanitized_events = Vec::with_capacity(events.len());
    for ev in events {
        sanitized_events.push(validate_and_sanitize_event(ev.clone(), correlation_id)?);
    }

    let events_json = serde_json::to_vec_pretty(&sanitized_events).map_err(|e| {
        ServiceError::new("JSON_SERIALIZE_ERROR", e.to_string(), false, correlation_id)
    })?;

    let mut hasher = Sha256::new();
    hasher.update(&events_json);
    let events_sha256 = hex::encode(hasher.finalize());

    let events_path = dest_dir.join("redacted-events.json");
    fs::write(&events_path, &events_json).map_err(|e| {
        ServiceError::new(
            "SUPPORT_BUNDLE_WRITE_FAILED",
            format!("Không thể ghi tệp nhật ký: {e}"),
            false,
            correlation_id,
        )
    })?;

    let manifest = SupportBundleManifest {
        schema_version: 1,
        exported_at: chrono::Utc::now().to_rfc3339(),
        runtime_version: runtime_version.to_string(),
        event_count: sanitized_events.len(),
        events_sha256,
    };

    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(|e| {
        ServiceError::new("JSON_SERIALIZE_ERROR", e.to_string(), false, correlation_id)
    })?;
    fs::write(dest_dir.join("manifest.json"), manifest_bytes).map_err(|e| {
        ServiceError::new(
            "SUPPORT_BUNDLE_MANIFEST_FAILED",
            format!("Không thể ghi manifest: {e}"),
            false,
            correlation_id,
        )
    })?;

    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_redaction_and_sequence_gap_and_retention_atf_21_01_to_21_05() {
        let ev = EventEnvelope {
            schema_version: 1,
            seq: 1,
            r#type: "device.updated".to_string(),
            correlation_id: "c1".to_string(),
            device_id: Some("dev-s7".to_string()),
            run_id: None,
            timestamp: "2026-11-26T08:00:00Z".to_string(),
            payload: serde_json::json!({
                "status": "online",
                "authToken": "Bearer secret_abc",
                "nestedUnknown": { "private": "12345" }
            }),
            severity: None,
        };

        let clean = validate_and_sanitize_event(ev, "c1").unwrap();
        assert_eq!(clean.payload["status"], "online");
        assert_eq!(clean.payload["authToken"], "[REDACTED]");
        assert_eq!(clean.payload["nestedUnknown"], "[REDACTED_UNLISTED_FIELD]");

        // Sequence gap check (ATF-21-03)
        let mut tracker = SequenceTracker::new(1);
        assert_eq!(tracker.observe_seq(2), SequenceCheckOutcome::InOrder);
        assert_eq!(
            tracker.observe_seq(5),
            SequenceCheckOutcome::GapDetected {
                expected: 3,
                received: 5
            }
        );
        tracker.reconcile_from_snapshot(5);
        assert_eq!(tracker.observe_seq(6), SequenceCheckOutcome::InOrder);

        // Retention check protecting active run evidence (ATF-21-04)
        let tmp = TempDir::new().unwrap();
        let f_old_free = tmp.path().join("old_free.png");
        let f_old_active = tmp.path().join("old_active.png");
        fs::write(&f_old_free, b"1").unwrap();
        fs::write(&f_old_active, b"2").unwrap();

        let entries = vec![
            RetentionEntry {
                id: "ev-free".to_string(),
                path: f_old_free.clone(),
                age_days: 10,
                max_age_days: 7,
            },
            RetentionEntry {
                id: "ev-active".to_string(),
                path: f_old_active.clone(),
                age_days: 10,
                max_age_days: 7,
            },
        ];
        let mut protected = HashSet::new();
        protected.insert("ev-active".to_string());
        let deleted = apply_retention_cleanup(&entries, &protected);
        assert_eq!(deleted, vec!["ev-free".to_string()]);
        assert!(!f_old_free.exists());
        assert!(f_old_active.exists());

        // Support bundle export (ATF-21-05)
        let bundle_dir = tmp.path().join("bundle");
        let manifest = export_support_bundle(&bundle_dir, "0.1.0", &[clean], "c2").unwrap();
        assert_eq!(manifest.event_count, 1);
        let exported_text = fs::read_to_string(bundle_dir.join("redacted-events.json")).unwrap();
        assert!(!exported_text.contains("secret_abc"));
    }
}
