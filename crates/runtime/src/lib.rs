pub mod providers;
pub mod reconciler;
pub mod session_hook;

pub use reconciler::{DeviceReconciler, EmulatorController, ReconcilerConfig, ReconcilerEvent};
pub use session_hook::{
    DeviceReadyContext, DeviceSessionHook, NoopHeartbeatHook, ReadyHeartbeatSessionHook,
    SessionExitReason,
};

use atfarm_capture::{decode_and_verify_png, CapturePipeline, CapturedFrame};
use atfarm_contracts::{
    AppSettings, CharacterSnapshot, DeviceRecord, DeviceStatus, EventEnvelope,
    GoldHistoryEntry, IntentMutationResult, ObservationQuality, RunStatus, RuntimeSnapshot,
    ServiceError, TaskConfigRecord, TaskManifest, TaskPreferenceRecord, TaskRun,
    TutorialTaskConfig, APPROVED_MVP_ENDPOINT,
};
use atfarm_device_adb::{
    parse_canonical_endpoint, verify_and_advance_identity, AdbTransport,
};
use atfarm_diagnostics::{export_support_bundle, validate_and_sanitize_event, SupportBundleManifest};
use atfarm_observations::{
    aggregate_online_gold, expire_character_snapshot_if_needed, parse_exp_observation,
    parse_gold_observation, parse_hp_observation, parse_level_observation,
};
use atfarm_store::SqliteStore;
use atfarm_task_engine::{
    MonotonicClock, TaskEngineRunner, TutorialGoalProofInput,
};
use atfarm_task_registry::TaskRegistry;
use atfarm_vision_client::{OcrCropRequest, VisionWorkerClient};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Allowed typed IPC method names (Section 05, ATF-22-02, ATF-V5-12).
/// Public manual run commands (`start_run`, `pause_run`, `stop_run`) are explicitly excluded.
pub const ALLOWED_IPC_METHODS: &[&str] = &[
    "device_list",
    "device_add",
    "device_connect",
    "device_disconnect",
    "task_list",
    "task_config_get",
    "task_config_save",
    "device_enable_set",
    "task_enable_set",
    "task_order_set",
    "runtime_snapshot",
    "observation_history",
    "observe_character",
    "capture_snapshot",
    "log_export",
    "settings_get",
    "settings_save",
];

pub fn validate_ipc_method_allowed(
    method_name: &str,
    correlation_id: &str,
) -> Result<(), ServiceError> {
    if matches!(
        method_name,
        "start_run" | "pause_run" | "stop_run" | "run_start" | "run_pause" | "run_stop"
    ) {
        return Err(ServiceError::new(
            "MANUAL_RUN_COMMAND_REMOVED",
            "ATFarm V5 chỉ dùng Checkbox Auto Run; không tồn tại lệnh Start/Pause/Stop thủ công",
            false,
            correlation_id,
        ));
    }
    if !ALLOWED_IPC_METHODS.contains(&method_name) {
        return Err(ServiceError::new(
            "FORBIDDEN_IPC_METHOD",
            format!("Phương thức IPC '{method_name}' không nằm trong danh sách cho phép"),
            false,
            correlation_id,
        ));
    }
    Ok(())
}

/// Core runtime service implementing per-device actors, Checkbox Auto Run normative contract (Section 08.2.1),
/// global vision concurrency bounds, and single source of truth for UI snapshots.
#[derive(Clone)]
pub struct AtfarmRuntimeService {
    inner: Arc<Mutex<RuntimeState>>,
    store: SqliteStore,
    adb: Arc<dyn AdbTransport>,
    vision: Arc<dyn VisionWorkerClient>,
    clock: Arc<dyn MonotonicClock>,
    capture_pipeline: CapturePipeline,
}

struct RuntimeState {
    seq: u64,
    devices: Vec<DeviceRecord>,
    focused_device_id: Option<String>,
    characters: HashMap<String, CharacterSnapshot>,
    registry: TaskRegistry,
    task_preferences: HashMap<String, Vec<TaskPreferenceRecord>>, // device_id -> ordered prefs
    active_runners: HashMap<String, TaskEngineRunner>,            // device_id -> exclusive live lease
    completed_one_shot: HashSet<(String, String)>,                // (device_id, task_id)
    processed_request_ids: HashMap<String, IntentMutationResult>,
    recent_events: Vec<EventEnvelope>,
    max_recent_events: usize,
    settings: AppSettings,
    vision_max_concurrency: usize,
    vision_in_flight: usize,
}

impl AtfarmRuntimeService {
    pub fn new(
        store: SqliteStore,
        adb: Arc<dyn AdbTransport>,
        vision: Arc<dyn VisionWorkerClient>,
        clock: Arc<dyn MonotonicClock>,
        capture_pipeline: CapturePipeline,
    ) -> Result<Self, ServiceError> {
        let mut persisted_devices = store.list_devices("startup")?;
        let settings = store.load_settings("startup")?;
        let registry = TaskRegistry::with_default_vhtk2_catalog();
        let now_str = clock.now_rfc3339();

        // Seed the baseline approved S7 record in unknown state if DB is empty (Section 03.2, ATF-02-01)
        if persisted_devices.is_empty() {
            let s7 = DeviceRecord {
                enabled_preference: false,
                armed: false,
                intent_revision: 1,
                id: "dev-s7".to_string(),
                endpoint: APPROVED_MVP_ENDPOINT.to_string(),
                label: "Galaxy S7".to_string(),
                status: DeviceStatus::Unknown,
                generation: 0,
                first_seen_at: now_str.clone(),
                last_seen_at: None,
                identity_fingerprint: None,
                approved: true,
                capabilities: None,
            };
            let stored = store.upsert_device(&s7, "startup")?;
            persisted_devices.push(stored);
        }

        let mut task_preferences = HashMap::new();
        let mut characters = HashMap::new();
        for dev in &mut persisted_devices {
            // Section 08.2.1: armed is always false on startup
            dev.armed = false;
            characters.insert(
                dev.id.clone(),
                CharacterSnapshot::unknown(dev.generation, &now_str),
            );
            let mut prefs = store.list_task_preferences(&dev.id, "startup")?;
            if prefs.is_empty() {
                for (idx, t) in registry.list_tasks().iter().enumerate() {
                    let pref = TaskPreferenceRecord {
                        device_id: dev.id.clone(),
                        task_id: t.id.clone(),
                        enabled: false,
                        priority: (idx + 1) as u32,
                        intent_revision: 1,
                    };
                    store.upsert_task_preference(&pref, "startup")?;
                    prefs.push(pref);
                }
            }
            task_preferences.insert(dev.id.clone(), prefs);
        }

        let focused_device_id = persisted_devices.first().map(|d| d.id.clone());
        let mut state = RuntimeState {
            seq: 1,
            devices: persisted_devices,
            focused_device_id,
            characters,
            registry,
            task_preferences,
            active_runners: HashMap::new(),
            completed_one_shot: HashSet::new(),
            processed_request_ids: HashMap::new(),
            recent_events: Vec::new(),
            max_recent_events: 200,
            settings,
            vision_max_concurrency: 2,
            vision_in_flight: 0,
        };

        Self::emit_event_locked(
            &mut state,
            "system.ready",
            None,
            None,
            serde_json::json!({
                "status": "idle",
                "message": "Chưa xác minh ADB. Tất cả thiết bị mặc định Tắt (Disarmed)."
            }),
            &now_str,
            "startup",
        );

        Ok(Self {
            inner: Arc::new(Mutex::new(state)),
            store,
            adb,
            vision,
            clock,
            capture_pipeline,
        })
    }

    fn emit_event_locked(
        state: &mut RuntimeState,
        event_type: &str,
        device_id: Option<String>,
        run_id: Option<String>,
        payload: serde_json::Value,
        timestamp: &str,
        correlation_id: &str,
    ) {
        state.seq += 1;
        let severity = if event_type.contains("error")
            || event_type.contains("failed")
            || event_type.contains("rejected")
        {
            Some("error".to_string())
        } else if event_type.contains("blocked") || event_type.contains("warn") {
            Some("warn".to_string())
        } else if event_type.contains("ready")
            || event_type.contains("completed")
            || event_type.contains("started")
        {
            Some("success".to_string())
        } else {
            Some("info".to_string())
        };
        let raw = EventEnvelope {
            schema_version: 1,
            seq: state.seq,
            r#type: event_type.to_string(),
            correlation_id: correlation_id.to_string(),
            device_id,
            run_id,
            timestamp: timestamp.to_string(),
            payload,
            severity,
        };
        if let Ok(clean) = validate_and_sanitize_event(raw, correlation_id) {
            state.recent_events.push(clean);
            if state.recent_events.len() > state.max_recent_events {
                let drop_count = state.recent_events.len() - state.max_recent_events;
                state.recent_events.drain(0..drop_count);
            }
        }
    }

    /// Focuses a device row for detail inspection without changing `armed` or triggering runs (ATF-02-02, ATF-V5-04).
    pub fn focus_device(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        if !guard.devices.iter().any(|d| d.id == device_id) {
            return Err(ServiceError::new(
                "DEVICE_NOT_FOUND",
                format!("Không tìm thấy thiết bị '{device_id}'"),
                false,
                correlation_id,
            ));
        }
        guard.focused_device_id = Some(device_id.to_string());
        Ok(())
    }

    pub fn focused_device_id(&self) -> Option<String> {
        self.inner.lock().unwrap().focused_device_id.clone()
    }

    /// Adds or reuses a canonical endpoint record; new devices start unarmed (ATF-02-01, ATF-07-01, ATF-07-04).
    pub fn device_add(
        &self,
        endpoint: &str,
        alias: Option<&str>,
        correlation_id: &str,
    ) -> Result<DeviceRecord, ServiceError> {
        let canonical = parse_canonical_endpoint(endpoint, correlation_id)?;
        let mut guard = self.inner.lock().unwrap();
        let now_str = self.clock.now_rfc3339();

        if let Some(existing) = guard.devices.iter().find(|d| d.endpoint == canonical) {
            if let Some(new_alias) = alias {
                if !new_alias.trim().is_empty() && new_alias.trim() != existing.label {
                    // Check alias conflict against other devices
                    if guard
                        .devices
                        .iter()
                        .any(|d| d.endpoint != canonical && d.label == new_alias.trim())
                    {
                        return Err(ServiceError::new(
                            "ALIAS_CONFLICT",
                            format!("Tên '{}' đã được dùng cho thiết bị khác", new_alias.trim()),
                            false,
                            correlation_id,
                        ));
                    }
                }
            }
            return Ok(existing.clone());
        }

        let is_approved = canonical == APPROVED_MVP_ENDPOINT;
        let label = alias
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if is_approved {
                    "Galaxy S7".to_string()
                } else {
                    format!("Thiết bị {canonical}")
                }
            });

        let dev_id = if is_approved {
            "dev-s7".to_string()
        } else {
            format!("dev-{}", uuid::Uuid::new_v4().simple())
        };

        let record = DeviceRecord {
            enabled_preference: false,
            armed: false,
            intent_revision: 1,
            id: dev_id.clone(),
            endpoint: canonical,
            label,
            status: DeviceStatus::Unknown,
            generation: 0,
            first_seen_at: now_str.clone(),
            last_seen_at: None,
            identity_fingerprint: None,
            approved: is_approved,
            capabilities: None,
        };

        let saved = self.store.upsert_device(&record, correlation_id)?;
        let mut prefs = Vec::new();
        for (idx, t) in guard.registry.list_tasks().iter().enumerate() {
            let pref = TaskPreferenceRecord {
                device_id: saved.id.clone(),
                task_id: t.id.clone(),
                enabled: false,
                priority: (idx + 1) as u32,
                intent_revision: 1,
            };
            self.store.upsert_task_preference(&pref, correlation_id)?;
            prefs.push(pref);
        }

        guard.characters.insert(
            saved.id.clone(),
            CharacterSnapshot::unknown(0, &now_str),
        );
        guard.task_preferences.insert(saved.id.clone(), prefs);
        guard.devices.push(saved.clone());

        Self::emit_event_locked(
            &mut guard,
            "device.added",
            Some(saved.id.clone()),
            None,
            serde_json::json!({
                "deviceId": saved.id,
                "endpoint": saved.endpoint,
                "status": "unknown"
            }),
            &now_str,
            correlation_id,
        );

        Ok(saved)
    }

    /// Probes and connects an approved device, advancing session generation and verifying identity (ATF-07-03, ATF-08-04, ATF-09-04, ATF-V5-15).
    pub fn device_connect(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<DeviceRecord, ServiceError> {
        let (endpoint, prev_fp, prev_gen, approved) = {
            let guard = self.inner.lock().unwrap();
            let dev = guard
                .devices
                .iter()
                .find(|d| d.id == device_id)
                .ok_or_else(|| {
                    ServiceError::new(
                        "DEVICE_NOT_FOUND",
                        format!("Không tìm thấy thiết bị '{device_id}'"),
                        false,
                        correlation_id,
                    )
                })?;
            (
                dev.endpoint.clone(),
                dev.identity_fingerprint.clone(),
                dev.generation,
                dev.approved,
            )
        };

        if !approved || endpoint != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                format!("Thiết bị '{endpoint}' nằm ngoài allowlist MVP"),
                false,
                correlation_id,
            ));
        }

        let _ = self.adb.connect_endpoint(&endpoint, correlation_id);
        let probe = self.adb.probe_device(&endpoint, correlation_id)?;
        let now_str = self.clock.now_rfc3339();
        let mut guard = self.inner.lock().unwrap();

        let dev_idx = guard
            .devices
            .iter()
            .position(|d| d.id == device_id)
            .unwrap();

        if probe.status == DeviceStatus::Online {
            match verify_and_advance_identity(
                prev_fp.as_deref(),
                &probe.identity_fingerprint,
                prev_gen,
                correlation_id,
            ) {
                Ok(new_gen) => {
                    let dev = &mut guard.devices[dev_idx];
                    dev.status = DeviceStatus::Online;
                    dev.generation = new_gen;
                    dev.identity_fingerprint = Some(probe.identity_fingerprint);
                    dev.capabilities = Some(probe.capabilities);
                    dev.last_seen_at = Some(now_str.clone());
                }
                Err(mismatch_err) => {
                    let dev = &mut guard.devices[dev_idx];
                    dev.status = DeviceStatus::Error;
                    if let Some(runner) = guard.active_runners.get_mut(device_id) {
                        runner.run.status = RunStatus::Blocked;
                        runner.run.error_code = Some(mismatch_err.code.clone());
                    }
                    Self::emit_event_locked(
                        &mut guard,
                        "device.identity_mismatch",
                        Some(device_id.to_string()),
                        None,
                        serde_json::json!({
                            "deviceId": device_id,
                            "errorCode": mismatch_err.code,
                            "message": mismatch_err.user_message
                        }),
                        &now_str,
                        correlation_id,
                    );
                    return Err(mismatch_err);
                }
            }
        } else {
            let dev = &mut guard.devices[dev_idx];
            dev.status = probe.status;
        }

        let updated_dev = guard.devices[dev_idx].clone();
        let _ = self.store.upsert_device(&updated_dev, correlation_id);

        let gold_ttl = guard.settings.gold_ttl_seconds;
        let level_ttl = guard.settings.level_ttl_seconds;
        if let Some(snap) = guard.characters.get_mut(device_id) {
            let now_ts = chrono::Utc::now().timestamp();
            expire_character_snapshot_if_needed(
                snap,
                updated_dev.generation,
                updated_dev.status,
                now_ts,
                gold_ttl,
                level_ttl,
            );
        }

        Self::emit_event_locked(
            &mut guard,
            "device.status_changed",
            Some(device_id.to_string()),
            None,
            serde_json::json!({
                "deviceId": device_id,
                "status": updated_dev.status,
                "generation": updated_dev.generation
            }),
            &now_str,
            correlation_id,
        );

        // Normative contract 08.2.1 & ATF-V5-15: Reconcile auto-run if device remains armed in same process
        let _ = self.reconcile_device_intent_locked(&mut guard, device_id, correlation_id);

        Ok(guard
            .devices
            .iter()
            .find(|d| d.id == device_id)
            .unwrap()
            .clone())
    }

    /// Disconnects a device safely, blocking/stopping any active run first and marking observations stale (ATF-09-03, ATF-V5-06, ATF-V5-15).
    pub fn device_disconnect(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<DeviceRecord, ServiceError> {
        let endpoint = {
            let guard = self.inner.lock().unwrap();
            guard
                .devices
                .iter()
                .find(|d| d.id == device_id)
                .map(|d| d.endpoint.clone())
                .ok_or_else(|| {
                    ServiceError::new(
                        "DEVICE_NOT_FOUND",
                        format!("Không tìm thấy thiết bị '{device_id}'"),
                        false,
                        correlation_id,
                    )
                })?
        };

        let _ = self.adb.disconnect_endpoint(&endpoint, correlation_id);
        let now_str = self.clock.now_rfc3339();
        let mut guard = self.inner.lock().unwrap();

        if let Some(runner) = guard.active_runners.get_mut(device_id) {
            if !runner.run.status.is_terminal() {
                runner.run.status = RunStatus::Blocked;
                runner.run.error_code = Some("DEVICE_DISCONNECTED".to_string());
                let _ = self.store.save_run(&runner.run, correlation_id);
            }
        }

        let dev_idx = guard
            .devices
            .iter()
            .position(|d| d.id == device_id)
            .unwrap();
        guard.devices[dev_idx].status = DeviceStatus::Offline;
        let updated_dev = guard.devices[dev_idx].clone();
        let _ = self.store.upsert_device(&updated_dev, correlation_id);

        let gold_ttl = guard.settings.gold_ttl_seconds;
        let level_ttl = guard.settings.level_ttl_seconds;
        if let Some(snap) = guard.characters.get_mut(device_id) {
            expire_character_snapshot_if_needed(
                snap,
                updated_dev.generation,
                DeviceStatus::Offline,
                chrono::Utc::now().timestamp(),
                gold_ttl,
                level_ttl,
            );
        }

        Self::emit_event_locked(
            &mut guard,
            "device.disconnected",
            Some(device_id.to_string()),
            None,
            serde_json::json!({
                "deviceId": device_id,
                "status": "offline"
            }),
            &now_str,
            correlation_id,
        );

        Ok(updated_dev)
    }

    /// Sets device checkbox (`armed`) explicitly with revision & idempotency checks (Section 08.2.1, ATF-05-01, ATF-05-03, ATF-V5-11, ATF-V5-14).
    pub fn device_enable_set(
        &self,
        device_id: &str,
        armed: bool,
        expected_revision: u64,
        request_id: &str,
        correlation_id: &str,
    ) -> Result<IntentMutationResult, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        if let Some(cached) = guard.processed_request_ids.get(request_id) {
            let mut dup = cached.clone();
            dup.idempotent_duplicate = true;
            return Ok(dup);
        }

        let dev_idx = guard
            .devices
            .iter()
            .position(|d| d.id == device_id)
            .ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    correlation_id,
                )
            })?;

        if armed && (!guard.devices[dev_idx].approved || guard.devices[dev_idx].endpoint != APPROVED_MVP_ENDPOINT) {
            return Err(ServiceError::new(
                "DEVICE_NOT_APPROVED_FOR_LIVE_RUN",
                "Chỉ thiết bị S7 đã duyệt trong allowlist mới được phép bật chạy trong MVP",
                false,
                correlation_id,
            ));
        }

        let current_rev = guard.devices[dev_idx].intent_revision;
        if current_rev != expected_revision {
            return Err(ServiceError::new(
                "STALE_INTENT_REVISION",
                format!(
                    "Revision checkbox thiết bị đã cũ (mong đợi {expected_revision}, hiện tại {current_rev})"
                ),
                true,
                correlation_id,
            ));
        }

        let next_rev = current_rev + 1;
        guard.devices[dev_idx].armed = armed;
        guard.devices[dev_idx].enabled_preference = armed;
        guard.devices[dev_idx].intent_revision = next_rev;

        let now_str = self.clock.now_rfc3339();
        if !armed {
            // Unchecking device revokes dispatch lease immediately, even if vision worker is unresponsive (ATF-05-03, ATF-V5-14)
            if let Some(mut runner) = guard.active_runners.remove(device_id) {
                runner.cancel_by_checkbox_uncheck(&now_str);
                runner.reconcile_stopping_to_cancelled(&now_str);
                let _ = self.store.save_run(&runner.run, correlation_id);
                Self::emit_event_locked(
                    &mut guard,
                    "run.cancelled_by_device_uncheck",
                    Some(device_id.to_string()),
                    Some(runner.run.id.clone()),
                    serde_json::json!({
                        "deviceId": device_id,
                        "runId": runner.run.id,
                        "status": runner.run.status
                    }),
                    &now_str,
                    correlation_id,
                );
            }
        } else {
            let _ = self.reconcile_device_intent_locked(&mut guard, device_id, correlation_id);
        }

        let active_run = guard
            .active_runners
            .get(device_id)
            .map(|r| r.run.clone());
        let res = IntentMutationResult {
            accepted_revision: next_rev,
            idempotent_duplicate: false,
            active_run,
        };
        guard
            .processed_request_ids
            .insert(request_id.to_string(), res.clone());
        Ok(res)
    }

    /// Bulk header checkbox toggle: only modifies approved eligible devices, leaving unsupported devices unarmed (ATF-V5-20).
    pub fn device_bulk_enable_set(
        &self,
        armed: bool,
        correlation_id: &str,
    ) -> Result<Vec<String>, ServiceError> {
        let eligible_ids: Vec<(String, u64)> = {
            let guard = self.inner.lock().unwrap();
            guard
                .devices
                .iter()
                .filter(|d| d.approved && d.endpoint == APPROVED_MVP_ENDPOINT)
                .map(|d| (d.id.clone(), d.intent_revision))
                .collect()
        };

        let mut changed = Vec::new();
        for (id, rev) in eligible_ids {
            let req_id = format!("bulk-{id}-{rev}-{armed}");
            self.device_enable_set(&id, armed, rev, &req_id, correlation_id)?;
            changed.push(id);
        }
        Ok(changed)
    }

    /// Sets task checkbox (`enabled`) explicitly with revision & release checks, reconciling auto-run or task cancellation (ATF-05-02, ATF-V5-11, ATF-V5-13, ATF-V5-18).
    pub fn task_enable_set(
        &self,
        device_id: &str,
        task_id: &str,
        enabled: bool,
        expected_revision: u64,
        request_id: &str,
        correlation_id: &str,
    ) -> Result<IntentMutationResult, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        if let Some(cached) = guard.processed_request_ids.get(request_id) {
            let mut dup = cached.clone();
            dup.idempotent_duplicate = true;
            return Ok(dup);
        }

        if enabled {
            guard
                .registry
                .ensure_task_selectable(task_id, None, correlation_id)?;
        }

        let prefs = guard
            .task_preferences
            .get_mut(device_id)
            .ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    correlation_id,
                )
            })?;

        let pref = prefs
            .iter_mut()
            .find(|p| p.task_id == task_id)
            .ok_or_else(|| {
                ServiceError::new(
                    "TASK_NOT_FOUND",
                    format!("Không tìm thấy nhiệm vụ '{task_id}'"),
                    false,
                    correlation_id,
                )
            })?;

        if pref.intent_revision != expected_revision {
            return Err(ServiceError::new(
                "STALE_INTENT_REVISION",
                format!(
                    "Revision checkbox nhiệm vụ đã cũ (mong đợi {expected_revision}, hiện tại {})",
                    pref.intent_revision
                ),
                true,
                correlation_id,
            ));
        }

        let next_rev = pref.intent_revision + 1;
        pref.enabled = enabled;
        pref.intent_revision = next_rev;
        let updated_pref = pref.clone();
        self.store
            .upsert_task_preference(&updated_pref, correlation_id)?;

        let now_str = self.clock.now_rfc3339();
        if !enabled {
            let should_cancel = guard
                .active_runners
                .get(device_id)
                .map(|r| r.run.task_id == task_id && !r.run.status.is_terminal())
                .unwrap_or(false);

            if should_cancel {
                let mut runner = guard.active_runners.remove(device_id).unwrap();
                let st = runner.cancel_by_checkbox_uncheck(&now_str);
                if st == RunStatus::Stopping {
                    // Pending outcome unknown -> keep runner in Stopping/Blocked until reconciled (ATF-V5-13-T02)
                    runner.run.status = RunStatus::Blocked;
                    let _ = self.store.save_run(&runner.run, correlation_id);
                    guard.active_runners.insert(device_id.to_string(), runner);
                } else {
                    let _ = self.store.save_run(&runner.run, correlation_id);
                    Self::emit_event_locked(
                        &mut guard,
                        "run.cancelled_by_task_uncheck",
                        Some(device_id.to_string()),
                        Some(runner.run.id.clone()),
                        serde_json::json!({
                            "deviceId": device_id,
                            "taskId": task_id,
                            "runId": runner.run.id,
                            "status": "cancelled"
                        }),
                        &now_str,
                        correlation_id,
                    );
                    // Advance to next eligible task if device remains armed (ATF-05-02-T03, ATF-V5-13-T01)
                    let _ =
                        self.reconcile_device_intent_locked(&mut guard, device_id, correlation_id);
                }
            }
        } else {
            let _ = self.reconcile_device_intent_locked(&mut guard, device_id, correlation_id);
        }

        let active_run = guard
            .active_runners
            .get(device_id)
            .map(|r| r.run.clone());
        let res = IntentMutationResult {
            accepted_revision: next_rev,
            idempotent_duplicate: false,
            active_run,
        };
        guard
            .processed_request_ids
            .insert(request_id.to_string(), res.clone());
        Ok(res)
    }

    /// Reconciles desired checkbox state (`device.armed` + top priority `task.enabled`) into at most one exclusive live run per device
    /// (Section 08.2.1, ATF-05-01, ATF-09-01, ATF-V5-11, ATF-V5-17).
    fn reconcile_device_intent_locked(
        &self,
        state: &mut RuntimeState,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<Option<TaskRun>, ServiceError> {
        let Some(device) = state.devices.iter().find(|d| d.id == device_id).cloned() else {
            return Ok(None);
        };
        if !device.armed {
            return Ok(None);
        }

        // Exclusive live lease check (ATF-09-01)
        if let Some(existing) = state.active_runners.get(device_id) {
            if !existing.run.status.is_terminal() {
                return Ok(Some(existing.run.clone()));
            }
        }

        let Some(prefs) = state.task_preferences.get(device_id).cloned() else {
            return Ok(None);
        };

        let mut sorted_prefs = prefs;
        sorted_prefs.sort_by_key(|p| p.priority);

        // Pick top priority enabled & released task that has not already completed as one-shot
        let mut chosen_manifest: Option<TaskManifest> = None;
        for pref in &sorted_prefs {
            if !pref.enabled {
                continue;
            }
            if state
                .completed_one_shot
                .contains(&(device_id.to_string(), pref.task_id.clone()))
            {
                // Normative contract 08.2.1 & ATF-V5-17: Completed one-shot task not repeated while checked
                continue;
            }
            if let Ok(manifest) =
                state
                    .registry
                    .ensure_task_selectable(&pref.task_id, None, correlation_id)
            {
                chosen_manifest = Some(manifest.clone());
                break;
            }
        }

        let Some(manifest) = chosen_manifest else {
            return Ok(None);
        };

        // Load latest immutable config revision for this run (ATF-04-04, E2E-010)
        let (cfg_rev, tutorial_cfg) = match self.store.get_latest_task_config(
            device_id,
            &manifest.id,
            correlation_id,
        )? {
            Some(rec) => {
                let parsed: TutorialTaskConfig =
                    serde_json::from_value(rec.config_json).unwrap_or_default();
                (rec.revision, parsed)
            }
            None => (1, TutorialTaskConfig::default()),
        };

        let now_ms = self.clock.now_ms();
        let now_str = self.clock.now_rfc3339();
        let run_id = format!("run-{}", uuid::Uuid::new_v4().simple());

        let mut runner = TaskEngineRunner::new_preflight(
            &run_id,
            device_id,
            device.generation,
            &manifest.id,
            &manifest.revision_hash,
            cfg_rev,
            now_ms,
            &now_str,
        );

        let preflight_res =
            runner.transition_to_running(&device, &manifest, &tutorial_cfg, now_ms, correlation_id);
        let _ = self.store.save_run(&runner.run, correlation_id);

        match preflight_res {
            Ok(()) => {
                Self::emit_event_locked(
                    state,
                    "run.started",
                    Some(device_id.to_string()),
                    Some(runner.run.id.clone()),
                    serde_json::json!({
                        "deviceId": device_id,
                        "taskId": manifest.id,
                        "runId": runner.run.id,
                        "status": "running",
                        "branchId": runner.run.branch_id,
                        "revision": cfg_rev
                    }),
                    &now_str,
                    correlation_id,
                );
            }
            Err(ref err) => {
                Self::emit_event_locked(
                    state,
                    "run.preflight_blocked",
                    Some(device_id.to_string()),
                    Some(runner.run.id.clone()),
                    serde_json::json!({
                        "deviceId": device_id,
                        "taskId": manifest.id,
                        "runId": runner.run.id,
                        "status": "blocked",
                        "errorCode": err.code,
                        "message": err.user_message
                    }),
                    &now_str,
                    correlation_id,
                );
            }
        }

        let run_snapshot = runner.run.clone();
        state
            .active_runners
            .insert(device_id.to_string(), runner);
        Ok(Some(run_snapshot))
    }

    pub fn task_order_set(
        &self,
        device_id: &str,
        ordered_task_ids: &[String],
        correlation_id: &str,
    ) -> Result<Vec<TaskPreferenceRecord>, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        guard
            .registry
            .validate_task_order(ordered_task_ids, correlation_id)?;

        let prefs = guard
            .task_preferences
            .get_mut(device_id)
            .ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    correlation_id,
                )
            })?;

        for (idx, tid) in ordered_task_ids.iter().enumerate() {
            if let Some(p) = prefs.iter_mut().find(|p| p.task_id == *tid) {
                p.priority = (idx + 1) as u32;
                p.intent_revision += 1;
                self.store.upsert_task_preference(p, correlation_id)?;
            }
        }
        prefs.sort_by_key(|p| p.priority);
        Ok(prefs.clone())
    }

    pub fn task_config_get(
        &self,
        device_id: &str,
        task_id: &str,
        correlation_id: &str,
    ) -> Result<TaskConfigRecord, ServiceError> {
        if let Some(rec) = self
            .store
            .get_latest_task_config(device_id, task_id, correlation_id)?
        {
            return Ok(rec);
        }
        let default_cfg = TutorialTaskConfig::default();
        Ok(TaskConfigRecord {
            device_id: device_id.to_string(),
            task_id: task_id.to_string(),
            revision: 0,
            schema_version: 1,
            config_json: serde_json::to_value(default_cfg).unwrap_or_default(),
            updated_at: self.clock.now_rfc3339(),
        })
    }

    /// Saves a validated task config revision. Active runs keep their immutable config revision until restarted (ATF-04-04, E2E-010).
    pub fn task_config_save(
        &self,
        device_id: &str,
        task_id: &str,
        expected_revision: u64,
        config: &TutorialTaskConfig,
        correlation_id: &str,
    ) -> Result<TaskConfigRecord, ServiceError> {
        {
            let guard = self.inner.lock().unwrap();
            guard
                .registry
                .validate_tutorial_config(config, correlation_id)?;
        }
        let val = serde_json::to_value(config).map_err(|e| {
            ServiceError::new("JSON_SERIALIZE_ERROR", e.to_string(), false, correlation_id)
        })?;
        let saved = self.store.save_task_config(
            device_id,
            task_id,
            expected_revision,
            config.schema_version,
            &val,
            correlation_id,
        )?;

        let mut guard = self.inner.lock().unwrap();
        let now_str = self.clock.now_rfc3339();
        Self::emit_event_locked(
            &mut guard,
            "task.config_saved",
            Some(device_id.to_string()),
            None,
            serde_json::json!({
                "deviceId": device_id,
                "taskId": task_id,
                "revision": saved.revision
            }),
            &now_str,
            correlation_id,
        );
        Ok(saved)
    }

    /// Captures a screenshot from an online approved device and persists evidence (ATF-06-01, ATF-10-01..10-05).
    pub fn capture_snapshot(
        &self,
        device_id: &str,
        correlation_id: &str,
    ) -> Result<CapturedFrame, ServiceError> {
        let (endpoint, status, gen, rotation) = {
            let guard = self.inner.lock().unwrap();
            let dev = guard
                .devices
                .iter()
                .find(|d| d.id == device_id)
                .ok_or_else(|| {
                    ServiceError::new(
                        "DEVICE_NOT_FOUND",
                        format!("Không tìm thấy thiết bị '{device_id}'"),
                        false,
                        correlation_id,
                    )
                })?;
            if dev.status != DeviceStatus::Online {
                return Err(ServiceError::new(
                    "DEVICE_OFFLINE_CANNOT_CAPTURE",
                    "Thiết bị đang Offline hoặc chưa kết nối; vui lòng kết nối lại trước khi chụp màn hình",
                    true,
                    correlation_id,
                ));
            }
            let rot = dev
                .capabilities
                .as_ref()
                .and_then(|c| c.rotation)
                .unwrap_or(1);
            (dev.endpoint.clone(), dev.status, dev.generation, rot)
        };
        let _ = status;

        self.capture_pipeline.try_acquire_slot(correlation_id)?;
        let capture_res = (|| {
            let png_bytes = self.adb.capture_screencap_png(&endpoint, correlation_id)?;
            let mut frame = decode_and_verify_png(
                &png_bytes,
                device_id,
                gen,
                self.clock.now_ms(),
                rotation,
                correlation_id,
            )?;
            let _ = self.capture_pipeline.observe_geometry(&frame);
            let rel_path =
                self.capture_pipeline
                    .persist_frame_evidence(&mut frame, &png_bytes, correlation_id)?;
            self.store.register_evidence(
                &frame.sha256,
                "image/png",
                &rel_path,
                "failure",
                correlation_id,
            )?;
            Ok(frame)
        })();
        self.capture_pipeline.release_slot();

        let frame = capture_res?;
        let mut guard = self.inner.lock().unwrap();
        let now_str = self.clock.now_rfc3339();
        Self::emit_event_locked(
            &mut guard,
            "capture.completed",
            Some(device_id.to_string()),
            None,
            serde_json::json!({
                "deviceId": device_id,
                "frameId": frame.frame_id,
                "generation": frame.session_generation
            }),
            &now_str,
            correlation_id,
        );
        Ok(frame)
    }

    /// Observes character HUD fields via bounded vision worker and updates CharacterSnapshot & SQLite observations
    /// (ATF-06-03, ATF-06-05, ATF-12-01..12-05, ATF-26-02).
    #[allow(clippy::too_many_arguments)]
    pub fn observe_character_from_crops(
        &self,
        device_id: &str,
        frame_id: &str,
        frame_generation: u64,
        level_crop_req: Option<OcrCropRequest>,
        gold_crop_req: Option<OcrCropRequest>,
        hp_crop_req: Option<OcrCropRequest>,
        exp_crop_req: Option<OcrCropRequest>,
        character_key: Option<String>,
        correlation_id: &str,
    ) -> Result<CharacterSnapshot, ServiceError> {
        // Check active session generation first (ATF-02-03-T02, E2E-006, ATF-V5-06-T02)
        {
            let guard = self.inner.lock().unwrap();
            let dev = guard
                .devices
                .iter()
                .find(|d| d.id == device_id)
                .ok_or_else(|| {
                    ServiceError::new(
                        "DEVICE_NOT_FOUND",
                        format!("Không tìm thấy thiết bị '{device_id}'"),
                        false,
                        correlation_id,
                    )
                })?;
            if frame_generation != dev.generation {
                return Err(ServiceError::new(
                    "STALE_GENERATION_OBSERVATION_IGNORED",
                    format!(
                        "Bỏ qua kết quả quan sát từ generation cũ ({frame_generation} != {})",
                        dev.generation
                    ),
                    true,
                    correlation_id,
                ));
            }
        }

        // Global vision semaphore check (ATF-24-04, ATF-26-02)
        {
            let mut guard = self.inner.lock().unwrap();
            if guard.vision_in_flight >= guard.vision_max_concurrency {
                return Err(ServiceError::new(
                    "VISION_SEMAPHORE_BUSY",
                    "Hàng đợi xử lý ảnh toàn cục đang đầy, vui lòng thử lại",
                    true,
                    correlation_id,
                ));
            }
            guard.vision_in_flight += 1;
        }

        let now_str = self.clock.now_rfc3339();
        let obs_res = (|| -> Result<CharacterSnapshot, ServiceError> {
            let mut snap = CharacterSnapshot::unknown(frame_generation, &now_str);
            snap.character_key = character_key.clone();

            if let Some(req) = level_crop_req {
                let resp = self.vision.ocr_crop(&req, correlation_id)?;
                snap.level = parse_level_observation(
                    resp.raw_text.as_deref(),
                    resp.confidence,
                    true,
                    Some(frame_id.to_string()),
                    &now_str,
                    vec![frame_id.to_string()],
                );
                let val_str = snap.level.value.map(|v| v.to_string());
                self.store.insert_observation(
                    device_id,
                    frame_generation,
                    Some(frame_id),
                    "level",
                    val_str.as_deref(),
                    None,
                    character_key.as_deref(),
                    snap.level.source,
                    snap.level.quality,
                    &now_str,
                    &snap.level.evidence_ids,
                    correlation_id,
                )?;
            }

            if let Some(req) = gold_crop_req {
                let resp = self.vision.ocr_crop(&req, correlation_id)?;
                let (gold_obs, curr_kind) = parse_gold_observation(
                    resp.raw_text.as_deref(),
                    resp.confidence,
                    Some(frame_id.to_string()),
                    &now_str,
                    vec![frame_id.to_string()],
                );
                snap.gold = gold_obs;
                snap.currency_kind = curr_kind.clone();
                self.store.insert_observation(
                    device_id,
                    frame_generation,
                    Some(frame_id),
                    "gold",
                    snap.gold.value.as_deref(),
                    curr_kind.as_deref(),
                    character_key.as_deref(),
                    snap.gold.source,
                    snap.gold.quality,
                    &now_str,
                    &snap.gold.evidence_ids,
                    correlation_id,
                )?;
            }

            if let Some(req) = hp_crop_req {
                let resp = self.vision.ocr_crop(&req, correlation_id)?;
                let (hp_obs, max_hp) = parse_hp_observation(
                    resp.raw_text.as_deref(),
                    resp.confidence,
                    Some(frame_id.to_string()),
                    &now_str,
                    vec![frame_id.to_string()],
                );
                snap.hp = hp_obs;
                snap.max_hp = max_hp;
            }

            if let Some(req) = exp_crop_req {
                let resp = self.vision.ocr_crop(&req, correlation_id)?;
                snap.exp = parse_exp_observation(
                    resp.raw_text.as_deref(),
                    resp.confidence,
                    Some(frame_id.to_string()),
                    &now_str,
                    vec![frame_id.to_string()],
                );
            }

            Ok(snap)
        })();

        {
            let mut guard = self.inner.lock().unwrap();
            guard.vision_in_flight = guard.vision_in_flight.saturating_sub(1);
        }

        let snap = obs_res?;
        let mut guard = self.inner.lock().unwrap();
        // Re-verify generation did not change while vision was in-flight (ATF-09-04, ATF-V5-06-T02)
        if let Some(dev) = guard.devices.iter().find(|d| d.id == device_id) {
            if dev.generation != frame_generation {
                return Err(ServiceError::new(
                    "STALE_GENERATION_LATE_RESPONSE",
                    "Phiên thiết bị đã đổi trong lúc OCR đang chạy, loại bỏ kết quả cũ",
                    true,
                    correlation_id,
                ));
            }
        }
        guard.characters.insert(device_id.to_string(), snap.clone());
        Ok(snap)
    }

    /// Evaluates tutorial completion for an active device run and records one-shot completion so it never loops (ATF-18-05, ATF-V5-17).
    pub fn evaluate_active_tutorial_completion(
        &self,
        device_id: &str,
        da_tau_completed_verified: bool,
        evidence_digest: Option<&str>,
        correlation_id: &str,
    ) -> Result<RunStatus, ServiceError> {
        let evidence_ok = match evidence_digest {
            Some(d) => self.store.verify_evidence_digest(d, correlation_id)?,
            None => true,
        };

        let mut guard = self.inner.lock().unwrap();
        let snap = guard.characters.get(device_id).cloned();
        let now_str = self.clock.now_rfc3339();

        let Some(runner) = guard.active_runners.get_mut(device_id) else {
            return Err(ServiceError::new(
                "NO_ACTIVE_RUN",
                "Không có phiên chạy đang hoạt động trên thiết bị này",
                false,
                correlation_id,
            ));
        };

        let (obs_lv, lv_qual) = match snap {
            Some(s) if s.session_generation == runner.run.generation => {
                (s.level.value, s.level.quality)
            }
            _ => (None, ObservationQuality::Unknown),
        };

        let proof = TutorialGoalProofInput {
            observed_level: obs_lv,
            level_quality: lv_qual,
            da_tau_completed_verified,
            started_at_goal_level_without_quest_proof: false,
            evidence_integrity_verified: evidence_ok,
            goal_level: 10,
        };

        let res = runner.try_complete_tutorial(&proof, &now_str, correlation_id);
        let run_clone = runner.run.clone();
        let _ = self.store.save_run(&run_clone, correlation_id);

        match res {
            Ok(true) => {
                guard
                    .completed_one_shot
                    .insert((device_id.to_string(), run_clone.task_id.clone()));
                guard.active_runners.remove(device_id);
                Self::emit_event_locked(
                    &mut guard,
                    "run.completed",
                    Some(device_id.to_string()),
                    Some(run_clone.id),
                    serde_json::json!({
                        "deviceId": device_id,
                        "status": "completed",
                        "level": obs_lv
                    }),
                    &now_str,
                    correlation_id,
                );
                Ok(RunStatus::Completed)
            }
            Ok(false) => Ok(run_clone.status),
            Err(err) => {
                Self::emit_event_locked(
                    &mut guard,
                    "run.blocked",
                    Some(device_id.to_string()),
                    Some(run_clone.id),
                    serde_json::json!({
                        "deviceId": device_id,
                        "status": "blocked",
                        "errorCode": err.code,
                        "message": err.user_message
                    }),
                    &now_str,
                    correlation_id,
                );
                Err(err)
            }
        }
    }

    pub fn observation_history(
        &self,
        device_id: &str,
        limit: usize,
        correlation_id: &str,
    ) -> Result<Vec<GoldHistoryEntry>, ServiceError> {
        self.store.list_gold_history(device_id, limit, correlation_id)
    }

    pub fn settings_get(&self) -> AppSettings {
        self.inner.lock().unwrap().settings.clone()
    }

    pub fn settings_save(
        &self,
        mut new_settings: AppSettings,
        correlation_id: &str,
    ) -> Result<AppSettings, ServiceError> {
        new_settings.clamp_to_work_area(3840, 2160);
        self.store.save_settings(&new_settings, correlation_id)?;
        let mut guard = self.inner.lock().unwrap();
        guard.settings = new_settings.clone();
        Ok(new_settings)
    }

    pub fn log_export(
        &self,
        dest_dir: &Path,
        correlation_id: &str,
    ) -> Result<SupportBundleManifest, ServiceError> {
        let events = {
            let guard = self.inner.lock().unwrap();
            guard.recent_events.clone()
        };
        export_support_bundle(dest_dir, "0.1.0", &events, correlation_id)
    }

    pub fn runtime_snapshot(&self) -> RuntimeSnapshot {
        let mut guard = self.inner.lock().unwrap();
        let now_ts = chrono::Utc::now().timestamp();
        let gold_ttl = guard.settings.gold_ttl_seconds;
        let level_ttl = guard.settings.level_ttl_seconds;

        let dev_clone = guard.devices.clone();
        for dev in &dev_clone {
            if let Some(snap) = guard.characters.get_mut(&dev.id) {
                expire_character_snapshot_if_needed(
                    snap,
                    dev.generation,
                    dev.status,
                    now_ts,
                    gold_ttl,
                    level_ttl,
                );
            }
        }

        let gold_aggregate =
            aggregate_online_gold(&guard.devices, &guard.characters, now_ts, gold_ttl);

        let focused = guard
            .focused_device_id
            .clone()
            .or_else(|| guard.devices.first().map(|d| d.id.clone()))
            .unwrap_or_else(|| "dev-s7".to_string());

        let task_preferences = guard
            .task_preferences
            .get(&focused)
            .cloned()
            .unwrap_or_default();

        let active_runs: Vec<TaskRun> = guard
            .active_runners
            .values()
            .map(|r| r.run.clone())
            .collect();

        RuntimeSnapshot {
            seq: guard.seq,
            devices: guard.devices.clone(),
            characters: guard.characters.clone(),
            gold_aggregate,
            tasks: guard.registry.list_tasks().to_vec(),
            task_preferences,
            active_runs,
            recent_events: guard.recent_events.clone(),
            settings: guard.settings.clone(),
        }
    }

    /// Cancels and joins all owned background workers on app exit (ATF-09-05, E2E-022).
    pub fn shutdown(&self) {
        let now_str = self.clock.now_rfc3339();
        let mut guard = self.inner.lock().unwrap();
        for (_, mut runner) in guard.active_runners.drain() {
            runner.cancel_by_checkbox_uncheck(&now_str);
            runner.reconcile_stopping_to_cancelled(&now_str);
            let _ = self.store.save_run(&runner.run, "shutdown");
        }
        for dev in &mut guard.devices {
            dev.armed = false;
        }
        self.vision.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_capture::make_minimal_valid_png;
    use atfarm_device_adb::FakeAdbTransport;
    use atfarm_task_engine::FakeClock;
    use atfarm_vision_client::FakeVisionWorkerClient;
    use tempfile::TempDir;

    fn build_test_runtime() -> (
        AtfarmRuntimeService,
        Arc<FakeAdbTransport>,
        Arc<FakeVisionWorkerClient>,
        Arc<FakeClock>,
        TempDir,
    ) {
        let tmp = TempDir::new().unwrap();
        let store = SqliteStore::open_in_memory(tmp.path()).unwrap();
        let adb = Arc::new(FakeAdbTransport::new());
        adb.set_frame(APPROVED_MVP_ENDPOINT, make_minimal_valid_png(960, 540));
        let vision = Arc::new(FakeVisionWorkerClient::new());
        let clock = Arc::new(FakeClock::new(10_000));
        let capture = CapturePipeline::new(tmp.path(), 2, 10_000_000);
        let svc = AtfarmRuntimeService::new(
            store,
            adb.clone(),
            vision.clone(),
            clock.clone(),
            capture,
        )
        .unwrap();
        (svc, adb, vision, clock, tmp)
    }

    #[test]
    fn test_checkbox_order_independence_and_no_manual_start_atf_v5_11_atf_v5_12() {
        assert_eq!(
            validate_ipc_method_allowed("start_run", "c0")
                .unwrap_err()
                .code,
            "MANUAL_RUN_COMMAND_REMOVED"
        );
        assert!(validate_ipc_method_allowed("device_enable_set", "c0").is_ok());

        // Order A: Enable task first, then device -> creates exactly 1 Running run
        let (svc1, _, _, _, _tmp1) = build_test_runtime();
        svc1.device_connect("dev-s7", "c1").unwrap();
        let r_task = svc1
            .task_enable_set("dev-s7", "tutorial", true, 1, "req-t1", "c1")
            .unwrap();
        assert!(r_task.active_run.is_none());
        let r_dev = svc1
            .device_enable_set("dev-s7", true, 1, "req-d1", "c1")
            .unwrap();
        assert_eq!(r_dev.active_run.unwrap().status, RunStatus::Running);

        // Duplicate request is idempotent
        let r_dev_dup = svc1
            .device_enable_set("dev-s7", true, 1, "req-d1", "c1")
            .unwrap();
        assert!(r_dev_dup.idempotent_duplicate);
        assert_eq!(svc1.runtime_snapshot().active_runs.len(), 1);

        // Order B: Enable device first, then task -> creates exactly 1 Running run
        let (svc2, _, _, _, _tmp2) = build_test_runtime();
        svc2.device_connect("dev-s7", "c2").unwrap();
        let r_dev2 = svc2
            .device_enable_set("dev-s7", true, 1, "req-d2", "c2")
            .unwrap();
        assert!(r_dev2.active_run.is_none());
        let r_task2 = svc2
            .task_enable_set("dev-s7", "tutorial", true, 1, "req-t2", "c2")
            .unwrap();
        assert_eq!(r_task2.active_run.unwrap().status, RunStatus::Running);
        assert_eq!(svc2.runtime_snapshot().active_runs.len(), 1);
    }

    #[test]
    fn test_uncheck_cancellation_and_one_shot_no_repeat_atf_v5_13_atf_v5_14_atf_v5_17() {
        let (svc, _, vision, _, _tmp) = build_test_runtime();
        svc.device_connect("dev-s7", "c1").unwrap();
        svc.task_enable_set("dev-s7", "tutorial", true, 1, "req-t1", "c1")
            .unwrap();
        svc.device_enable_set("dev-s7", true, 1, "req-d1", "c1")
            .unwrap();

        // Observe Level 10 and Gold 128650
        let frame = svc.capture_snapshot("dev-s7", "c2").unwrap();
        let lv_req = OcrCropRequest {
            request_id: "ocr-lv".to_string(),
            frame_id: frame.frame_id.clone(),
            field: "level".to_string(),
            image_path: None,
            crop: None,
            synthetic_text: Some("Lv.10".to_string()),
            synthetic_confidence: Some(0.99),
        };
        let gold_req = OcrCropRequest {
            request_id: "ocr-gold".to_string(),
            frame_id: frame.frame_id.clone(),
            field: "gold".to_string(),
            image_path: None,
            crop: None,
            synthetic_text: Some("Vàng: 128.650".to_string()),
            synthetic_confidence: Some(0.99),
        };
        let snap = svc
            .observe_character_from_crops(
                "dev-s7",
                &frame.frame_id,
                frame.session_generation,
                Some(lv_req),
                Some(gold_req),
                None,
                None,
                Some("hero_1".to_string()),
                "c3",
            )
            .unwrap();
        assert_eq!(snap.level.value, Some(10));
        assert_eq!(snap.gold.value.as_deref(), Some("128650"));

        // Complete tutorial with dual proof
        let st = svc
            .evaluate_active_tutorial_completion(
                "dev-s7",
                true,
                Some(&frame.sha256),
                "c4",
            )
            .unwrap();
        assert_eq!(st, RunStatus::Completed);
        assert!(svc.runtime_snapshot().active_runs.is_empty());

        // ATF-V5-17: Reconcile or reconnect while still checked must NOT re-run completed one-shot tutorial
        svc.device_connect("dev-s7", "c5").unwrap();
        assert!(
            svc.runtime_snapshot().active_runs.is_empty(),
            "Completed one-shot tutorial must not repeat automatically"
        );

        // ATF-V5-14: Unchecking device succeeds even if vision worker becomes unresponsive
        vision.set_simulate_unresponsive(true);
        let res = svc
            .device_enable_set("dev-s7", false, 2, "req-d-off", "c6")
            .unwrap();
        assert_eq!(res.accepted_revision, 3);
    }

    #[test]
    fn test_focus_vs_arm_and_partial_bulk_select_atf_v5_04_atf_v5_20() {
        let (svc, _, _, _, _tmp) = build_test_runtime();
        // Add an unapproved second device
        let dev2 = svc
            .device_add("192.168.1.200:5555", Some("Second Phone"), "c1")
            .unwrap();
        assert!(!dev2.approved);
        assert!(!dev2.armed);

        // Focusing dev2 does not arm dev2 or disarm dev-s7 (ATF-V5-04)
        svc.focus_device(&dev2.id, "c2").unwrap();
        assert_eq!(svc.focused_device_id(), Some(dev2.id.clone()));

        // Bulk select only arms approved S7, leaving unapproved dev2 unarmed (ATF-V5-20)
        let changed = svc.device_bulk_enable_set(true, "c3").unwrap();
        assert_eq!(changed, vec!["dev-s7".to_string()]);
        let snap = svc.runtime_snapshot();
        let s7 = snap.devices.iter().find(|d| d.id == "dev-s7").unwrap();
        let d2 = snap.devices.iter().find(|d| d.id == dev2.id).unwrap();
        assert!(s7.armed);
        assert!(!d2.armed);
    }
}
