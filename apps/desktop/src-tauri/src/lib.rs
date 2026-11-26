use atfarm_capture::CapturePipeline;
use atfarm_contracts::{
    AppSettings, DeviceRecord, GoldHistoryEntry, IntentMutationResult, RuntimeSnapshot,
    ServiceError, TaskConfigRecord, TaskManifest, TaskPreferenceRecord, TutorialTaskConfig,
};
use atfarm_device_adb::RealAdbTransport;
use atfarm_runtime::{validate_ipc_method_allowed, AtfarmRuntimeService};
use atfarm_store::SqliteStore;
use atfarm_task_engine::SystemClock;
use atfarm_vision_client::SupervisedPythonVisionClient;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub struct DesktopAppHost {
    pub runtime: AtfarmRuntimeService,
}

impl DesktopAppHost {
    pub fn initialize_default(data_dir: impl Into<PathBuf>) -> Result<Self, ServiceError> {
        let root = data_dir.into();
        let db_path = root.join("atfarm.db");
        let evidence_dir = root.join("evidence");
        let store = SqliteStore::open_file(db_path, &evidence_dir)?;
        let adb = Arc::new(RealAdbTransport::default());
        let vision = Arc::new(SupervisedPythonVisionClient::new(
            "python",
            "workers/vision/src/worker.py",
            3,
        ));
        let clock = Arc::new(SystemClock);
        let capture = CapturePipeline::new(&evidence_dir, 2, 500 * 1024 * 1024);
        let runtime = AtfarmRuntimeService::new(store, adb, vision, clock, capture)?;
        Ok(Self { runtime })
    }

    /// Dispatches a typed local IPC invocation from the desktop UI, enforcing capability allowlist (Section 05, ATF-22-02, ATF-V5-12).
    pub fn invoke_ipc(
        &self,
        method: &str,
        params: serde_json::Value,
        correlation_id: &str,
    ) -> Result<serde_json::Value, ServiceError> {
        validate_ipc_method_allowed(method, correlation_id)?;

        match method {
            "runtime_snapshot" => {
                let snap: RuntimeSnapshot = self.runtime.runtime_snapshot();
                Ok(serde_json::to_value(snap).unwrap_or_default())
            }
            "device_list" => {
                let snap = self.runtime.runtime_snapshot();
                Ok(serde_json::to_value(snap.devices).unwrap_or_default())
            }
            "device_add" => {
                let endpoint = params
                    .get("endpoint")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let alias = params.get("alias").and_then(|v| v.as_str());
                let rec: DeviceRecord =
                    self.runtime.device_add(endpoint, alias, correlation_id)?;
                Ok(serde_json::to_value(rec).unwrap_or_default())
            }
            "device_connect" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let rec = self.runtime.device_connect(device_id, correlation_id)?;
                Ok(serde_json::to_value(rec).unwrap_or_default())
            }
            "device_disconnect" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let rec = self.runtime.device_disconnect(device_id, correlation_id)?;
                Ok(serde_json::to_value(rec).unwrap_or_default())
            }
            "device_enable_set" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let armed = params
                    .get("armed")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| {
                        ServiceError::new(
                            "INVALID_IPC_ARGS",
                            "Thiếu trường boolean 'armed'",
                            false,
                            correlation_id,
                        )
                    })?;
                let expected_revision = params
                    .get("expectedRevision")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let request_id = params
                    .get("requestId")
                    .and_then(|v| v.as_str())
                    .unwrap_or(correlation_id);
                let res: IntentMutationResult = self.runtime.device_enable_set(
                    device_id,
                    armed,
                    expected_revision,
                    request_id,
                    correlation_id,
                )?;
                Ok(serde_json::to_value(res).unwrap_or_default())
            }
            "task_list" => {
                let snap = self.runtime.runtime_snapshot();
                let tasks: Vec<TaskManifest> = snap.tasks;
                Ok(serde_json::to_value(tasks).unwrap_or_default())
            }
            "task_enable_set" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let task_id = params
                    .get("taskId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("tutorial");
                let enabled = params
                    .get("enabled")
                    .and_then(|v| v.as_bool())
                    .ok_or_else(|| {
                        ServiceError::new(
                            "INVALID_IPC_ARGS",
                            "Thiếu trường boolean 'enabled'",
                            false,
                            correlation_id,
                        )
                    })?;
                let expected_revision = params
                    .get("expectedRevision")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let request_id = params
                    .get("requestId")
                    .and_then(|v| v.as_str())
                    .unwrap_or(correlation_id);
                let res = self.runtime.task_enable_set(
                    device_id,
                    task_id,
                    enabled,
                    expected_revision,
                    request_id,
                    correlation_id,
                )?;
                Ok(serde_json::to_value(res).unwrap_or_default())
            }
            "task_order_set" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let ordered: Vec<String> = params
                    .get("orderedTaskIds")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let prefs: Vec<TaskPreferenceRecord> =
                    self.runtime.task_order_set(device_id, &ordered, correlation_id)?;
                Ok(serde_json::to_value(prefs).unwrap_or_default())
            }
            "task_config_get" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let task_id = params
                    .get("taskId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("tutorial");
                let rec: TaskConfigRecord =
                    self.runtime.task_config_get(device_id, task_id, correlation_id)?;
                Ok(serde_json::to_value(rec).unwrap_or_default())
            }
            "task_config_save" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let task_id = params
                    .get("taskId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("tutorial");
                let expected_revision = params
                    .get("expectedRevision")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0);
                let cfg: TutorialTaskConfig = params
                    .get("config")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .ok_or_else(|| {
                        ServiceError::new(
                            "INVALID_TASK_CONFIG_PAYLOAD",
                            "Payload cấu hình nhiệm vụ không hợp lệ",
                            false,
                            correlation_id,
                        )
                    })?;
                let rec = self.runtime.task_config_save(
                    device_id,
                    task_id,
                    expected_revision,
                    &cfg,
                    correlation_id,
                )?;
                Ok(serde_json::to_value(rec).unwrap_or_default())
            }
            "observation_history" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let limit = params
                    .get("limit")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(50) as usize;
                let hist: Vec<GoldHistoryEntry> =
                    self.runtime.observation_history(device_id, limit, correlation_id)?;
                Ok(serde_json::to_value(hist).unwrap_or_default())
            }
            "capture_snapshot" => {
                let device_id = params
                    .get("deviceId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("dev-s7");
                let frame = self.runtime.capture_snapshot(device_id, correlation_id)?;
                Ok(serde_json::to_value(frame).unwrap_or_default())
            }
            "settings_get" => {
                let s: AppSettings = self.runtime.settings_get();
                Ok(serde_json::to_value(s).unwrap_or_default())
            }
            "settings_save" => {
                let s: AppSettings =
                    serde_json::from_value(params).map_err(|e| {
                        ServiceError::new(
                            "INVALID_SETTINGS_PAYLOAD",
                            format!("Cấu hình không hợp lệ: {e}"),
                            false,
                            correlation_id,
                        )
                    })?;
                let saved = self.runtime.settings_save(s, correlation_id)?;
                Ok(serde_json::to_value(saved).unwrap_or_default())
            }
            "log_export" => {
                let dest = params
                    .get("destinationDir")
                    .and_then(|v| v.as_str())
                    .unwrap_or("artifacts/support-bundle");
                let manifest =
                    self.runtime.log_export(Path::new(dest), correlation_id)?;
                Ok(serde_json::to_value(manifest).unwrap_or_default())
            }
            _ => Err(ServiceError::new(
                "FORBIDDEN_IPC_METHOD",
                format!("Phương thức IPC '{method}' bị từ chối"),
                false,
                correlation_id,
            )),
        }
    }
}
