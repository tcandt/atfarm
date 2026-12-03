pub mod emulator_manager;
pub mod ldplayer;
pub mod profile_store;
pub mod runner;

use atfarm_capture::CapturePipeline;
use atfarm_contracts::{
    AppSettings, DeviceLogEntry, DeviceRecord, DeviceRuntimeView, GoldHistoryEntry,
    InstanceProfile, InstanceTaskToggle, IntentMutationResult, LogCategory, LogLevel,
    RuntimeSnapshot, ServiceError, TaskConfigRecord, TaskManifest, TaskPreferenceRecord,
    TutorialTaskConfig,
};
use atfarm_device_adb::{RealAdbReadinessProbe, RealAdbTransport};
use atfarm_diagnostics::{DeviceLogHub, DeviceLogHubConfig};
use atfarm_runtime::{
    validate_ipc_method_allowed, AtfarmRuntimeService, DeviceReconciler, EmulatorController,
    ReadyHeartbeatSessionHook, ReconcilerConfig,
};
use atfarm_store::{InstanceStore, SqliteStore};
use atfarm_task_engine::SystemClock;
use atfarm_vision_client::SupervisedPythonVisionClient;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc;

pub use emulator_manager::{EmulatorDevice, EmulatorManager};
pub use ldplayer::{
    LdInstanceInfo, LdPlayerController, LdPlayerEmulatorController, LdPlayerSettings,
};
pub use profile_store::{
    AccountDetails, AccountsConfig, AppProfile, AppRegistry, CoordEntry, FactionManifest,
    NvBatNhaLonConfig, NvBnctConfig, NvChinhTuyenConfig, NvPhuConfig, NvSuMonConfig,
    ProfileStore, SectDefinition, SideQuestItem, TenSectSupportConfig,
};
pub use runner::{RunnerLogEvent, ScenarioRunner, TaskCustomOptions};

#[derive(Clone)]
pub struct DesktopAppHost {
    pub runtime: AtfarmRuntimeService,
    pub profile_store: Arc<ProfileStore>,
    pub emulator_manager: Arc<EmulatorManager>,
    pub scenario_runner: Arc<ScenarioRunner>,
    pub device_reconciler: Arc<DeviceReconciler>,
    pub log_hub: DeviceLogHub,
}

impl DesktopAppHost {
    pub fn initialize_default(
        data_dir: impl Into<PathBuf>,
        log_sender: mpsc::UnboundedSender<RunnerLogEvent>,
    ) -> Result<Self, ServiceError> {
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

        let profile_store = Arc::new(ProfileStore::new());
        let ld_settings = profile_store.get_ldplayer_settings();
        let emulator_manager = Arc::new(EmulatorManager::new_with_ld(ld_settings.custom_path.as_deref()));
        let scenario_runner = Arc::new(ScenarioRunner::new(
            (*profile_store).clone(),
            (*emulator_manager).clone(),
            log_sender,
        ));

        // SPEC_01 core wiring: InstanceStore + DeviceLogHub + DeviceReconciler + ReadyHeartbeatSessionHook
        let logs_dir = std::env::var("ATFARM_LOGS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                profile_store
                    .base_dir()
                    .parent()
                    .map(|p| p.join("logs").join("devices"))
                    .unwrap_or_else(|| PathBuf::from("logs").join("devices"))
            });
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir,
            ..Default::default()
        });

        let instance_store = InstanceStore::new(profile_store.base_dir());
        let ld_emu_ctrl = Arc::new(LdPlayerEmulatorController::new(
            emulator_manager.ld_controller.clone(),
        ));
        if let Some(detected) = ld_emu_ctrl.controller_path() {
            log_hub.emit_system(
                LogLevel::Info,
                LogCategory::Emulator,
                format!("[LDPlayer] Đã nhận diện controller: {detected}"),
            );
        } else {
            log_hub.emit_system(
                LogLevel::Error,
                LogCategory::Emulator,
                "[LDPlayer] Không tìm thấy ldconsole.exe. Vui lòng chọn đường dẫn thủ công trong Cài đặt.",
            );
        }

        let adb_probe = Arc::new(RealAdbReadinessProbe::with_binary(
            &emulator_manager.adb_path,
        ));
        let session_hook = Arc::new(ReadyHeartbeatSessionHook::new(log_hub.clone()));
        let device_reconciler = Arc::new(DeviceReconciler::new(
            ReconcilerConfig::default(),
            instance_store,
            log_hub.clone(),
            ld_emu_ctrl,
            adb_probe,
            session_hook,
        ));

        Ok(Self {
            runtime,
            profile_store,
            emulator_manager,
            scenario_runner,
            device_reconciler,
            log_hub,
        })
    }

    /// Registers all known apps from `profiles/registry.json` into `DeviceReconciler`
    /// so every app has its package name and default task list ready for Gate 4 and per-account profiles.
    pub async fn register_known_apps_in_reconciler(&self) {
        if let Ok(registry) = self.profile_store.get_registry() {
            for app in registry.apps {
                if let Ok(profile) = self.profile_store.get_app_profile(&app.id) {
                    let default_tasks: Vec<InstanceTaskToggle> = profile
                        .scenarios
                        .iter()
                        .map(|s| InstanceTaskToggle {
                            task_id: s.id.clone(),
                            enabled: false,
                            status: "NOT_STARTED".to_string(),
                        })
                        .collect();
                    self.device_reconciler
                        .register_app(&profile.id, &profile.package, default_tasks)
                        .await;
                }
            }
        }
    }

    pub async fn spec01_scan_devices(&self, app_id: &str) -> Result<Vec<DeviceRuntimeView>, String> {
        self.register_known_apps_in_reconciler().await;
        self.device_reconciler
            .scan_devices(app_id)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn spec01_toggle_device_enabled(
        &self,
        app_id: &str,
        device_id: &str,
        enabled: bool,
    ) -> Result<DeviceRuntimeView, String> {
        self.device_reconciler
            .toggle_device_enabled(app_id, device_id, enabled)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn spec01_toggle_all_devices(
        &self,
        app_id: &str,
        enabled: bool,
    ) -> Result<Vec<DeviceRuntimeView>, String> {
        self.device_reconciler
            .toggle_all_devices(app_id, enabled)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn spec01_toggle_instance_task(
        &self,
        app_id: &str,
        device_id: &str,
        task_id: &str,
        enabled: bool,
    ) -> Result<DeviceRuntimeView, String> {
        self.device_reconciler
            .toggle_instance_task(app_id, device_id, task_id, enabled)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn spec01_get_instance_profile(
        &self,
        app_id: &str,
        device_id: &str,
    ) -> Result<InstanceProfile, String> {
        self.device_reconciler
            .get_instance_profile(app_id, device_id)
            .await
            .map_err(|e| e.to_string())
    }

    pub async fn spec01_arrange_emulator_windows(&self) -> Result<String, String> {
        self.device_reconciler
            .arrange_emulator_windows()
            .await
            .map_err(|e| e.to_string())
    }

    pub fn spec01_get_device_logs(
        &self,
        device_id: Option<&str>,
        limit: Option<usize>,
    ) -> Vec<DeviceLogEntry> {
        self.log_hub.get_device_logs(device_id, limit)
    }

    pub fn spec01_clear_device_logs(&self, device_id: Option<&str>) {
        self.log_hub.clear_device_logs(device_id);
    }

    /// Dispatches a typed local IPC invocation from the desktop UI, enforcing capability allowlist (Section 05, ATF-22-02, ATF-V5-12).
    pub fn invoke_ipc(
        &self,
        method: &str,
        params: serde_json::Value,
        correlation_id: &str,
    ) -> Result<serde_json::Value, ServiceError> {
        // Multi-Profile & State-Driven Extensions
        match method {
            "get_profile_registry" => {
                let reg = self
                    .profile_store
                    .get_registry()
                    .map_err(|e| ServiceError::new("REGISTRY_ERROR", e, false, correlation_id))?;
                return Ok(serde_json::to_value(reg).unwrap_or_default());
            }
            "load_app_profile" => {
                let app_id = params
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kht2");
                let profile = self
                    .profile_store
                    .get_app_profile(app_id)
                    .map_err(|e| ServiceError::new("PROFILE_ERROR", e, false, correlation_id))?;
                self.log_hub.emit_system(
                    LogLevel::Info,
                    LogCategory::System,
                    format!(
                        "Đã nạp hồ sơ ứng dụng '{}' ({})",
                        profile.name, profile.package
                    ),
                );
                return Ok(serde_json::to_value(profile).unwrap_or_default());
            }
            "get_accounts_config" => {
                let app_id = params
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kht2");
                let accounts = self
                    .profile_store
                    .get_accounts(app_id)
                    .map_err(|e| ServiceError::new("ACCOUNTS_ERROR", e, false, correlation_id))?;
                return Ok(serde_json::to_value(accounts).unwrap_or_default());
            }
            "save_accounts_config" => {
                let app_id = params
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kht2");
                let config: AccountsConfig = serde_json::from_value(
                    params.get("config").cloned().unwrap_or_default(),
                )
                .map_err(|e| ServiceError::new("INVALID_ACCOUNT_PAYLOAD", e.to_string(), false, correlation_id))?;
                self.profile_store
                    .save_accounts(app_id, &config)
                    .map_err(|e| ServiceError::new("SAVE_ACCOUNT_ERROR", e, false, correlation_id))?;
                return Ok(serde_json::json!({ "success": true }));
            }
            "get_factions_list" => {
                let app_id = params
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kht2");
                let factions = self
                    .profile_store
                    .get_factions(app_id)
                    .map_err(|e| ServiceError::new("FACTIONS_ERROR", e, false, correlation_id))?;
                return Ok(serde_json::to_value(factions).unwrap_or_default());
            }
            "get_telemetry_data" => {
                let app_id = params
                    .get("appId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("kht2");
                let telem = self
                    .profile_store
                    .get_telemetry(app_id)
                    .map_err(|e| ServiceError::new("TELEMETRY_ERROR", e, false, correlation_id))?;
                return Ok(telem);
            }
            _ => {}
        }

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
