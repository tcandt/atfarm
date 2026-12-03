use crate::session_hook::{
    DeviceReadyContext, DeviceSessionHook, SessionExitReason, READY_MONITORING_SUMMARY,
};
use async_trait::async_trait;
use atfarm_contracts::{
    DeviceRuntimeView, DeviceState, EmulatorRecord, InstanceProfile, InstanceTaskToggle,
    LogCategory, LogLevel, ServiceError,
};
use atfarm_device_adb::{resolve_ld_adb_serial, AdbReadinessProbe, AdbTransportState};
use atfarm_diagnostics::{current_epoch_ms, DeviceLogHub};
use atfarm_store::InstanceStore;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

#[async_trait]
pub trait EmulatorController: Send + Sync {
    async fn list_emulators(&self) -> Result<Vec<EmulatorRecord>, String>;
    async fn launch_emulator(&self, ld_index: u32) -> Result<String, String>;
    async fn arrange_windows(&self) -> Result<String, String>;
    /// Optional diagnostic probe returning `vbox_pid` from `ldconsole list2` (Fix 6 COM hang detection).
    async fn get_vbox_pid(&self, _ld_index: u32) -> Option<i32> {
        None
    }
    fn controller_path(&self) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct ReconcilerConfig {
    pub max_concurrent_boots: usize,
    pub stagger_delay: Duration,
    pub poll_interval: Duration,
    pub gate1_timeout: Duration,
    pub gate2_timeout: Duration,
    pub gate2_connect_interval: Duration,
    pub gate3_timeout: Duration,
    pub gate4_timeout: Duration,
    pub pause_ack_timeout: Duration,
    /// Threshold after `launch` before emitting a single early Ld9BoxSVC COM hang WARN if `vbox_pid <= 0`.
    pub vbox_hang_warn_after: Duration,
    /// Test flag from Section 4.1: default `false` in production (requires >= 1 runnable task).
    pub allow_device_ready_without_tasks: bool,
}

impl Default for ReconcilerConfig {
    fn default() -> Self {
        Self {
            max_concurrent_boots: 2,
            stagger_delay: Duration::from_secs(8),
            poll_interval: Duration::from_secs(1),
            gate1_timeout: Duration::from_secs(45),
            gate2_timeout: Duration::from_secs(90),
            gate2_connect_interval: Duration::from_secs(5),
            gate3_timeout: Duration::from_secs(90),
            gate4_timeout: Duration::from_secs(15),
            pause_ack_timeout: Duration::from_millis(500),
            vbox_hang_warn_after: Duration::from_secs(20),
            allow_device_ready_without_tasks: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ReconcilerEvent {
    /// Maps to Tauri IPC event `device:state-changed`
    StateChanged(DeviceRuntimeView),
    /// Maps to Tauri IPC event `device:list-updated`
    ListUpdated(Vec<DeviceRuntimeView>),
}

struct ManagedDevice {
    record: EmulatorRecord,
    profile: InstanceProfile,
    state: DeviceState,
    active_task_id: Option<String>,
    generation: u64,
    updated_at_ms: u64,
    cancel_token: Option<CancellationToken>,
    active_task_token: Option<CancellationToken>,
    worker_handle: Option<JoinHandle<()>>,
}

impl ManagedDevice {
    fn to_view(&self, log_hub: &DeviceLogHub) -> DeviceRuntimeView {
        DeviceRuntimeView {
            device_id: self.record.device_id.clone(),
            ld_index: self.record.ld_index,
            display_name: self.record.display_name.clone(),
            enabled: self.profile.enabled,
            state: self.state,
            powered_on: self.record.powered_on,
            status_text: self.state.status_text_vi().to_string(),
            latest_log_line: log_hub.latest_line_for(&self.record.device_id),
            active_task_id: self.active_task_id.clone(),
            updated_at_ms: self.updated_at_ms,
        }
    }
}

struct ReconcilerState {
    app_packages: HashMap<String, String>,
    app_default_tasks: HashMap<String, Vec<InstanceTaskToggle>>,
    devices: HashMap<String, ManagedDevice>, // key = device_id
    last_emitted_list: Vec<DeviceRuntimeView>,
}

struct BootRateLimiter {
    semaphore: Arc<Semaphore>,
    last_launch_started: Mutex<Option<Instant>>,
    stagger_delay: Duration,
}

impl BootRateLimiter {
    fn new(max_concurrent_boots: usize, stagger_delay: Duration) -> Self {
        Self {
            semaphore: Arc::new(Semaphore::new(max_concurrent_boots.max(1))),
            last_launch_started: Mutex::new(None),
            stagger_delay,
        }
    }

    async fn acquire(
        &self,
        cancel_token: &CancellationToken,
    ) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let permit = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => return None,
            acquired = self.semaphore.clone().acquire_owned() => {
                acquired.ok()?
            }
        };

        if !self.stagger_delay.is_zero() {
            let wait_dur = {
                let guard = self.last_launch_started.lock().await;
                guard.and_then(|last| {
                    let elapsed = last.elapsed();
                    if elapsed < self.stagger_delay {
                        Some(self.stagger_delay - elapsed)
                    } else {
                        None
                    }
                })
            };

            if let Some(dur) = wait_dur {
                tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => {
                        drop(permit);
                        return None;
                    }
                    _ = tokio::time::sleep(dur) => {}
                }
            }

            let mut guard = self.last_launch_started.lock().await;
            *guard = Some(Instant::now());
        }

        Some(permit)
    }
}

/// Reactive Checkbox Reconciler implementing SPEC_01 Sections 3, 4, and 5:
/// - Unified `ShouldRun(D) = D.enabled && D.has_runnable_task`
/// - Monotonic `generation_id` guard against rapid toggle races
/// - Staggered `BootSemaphore` (`max_concurrent_boots = 2`, `stagger_delay = 8s`)
/// - 4-Gate Device Readiness Pipeline (Power -> ADB Transport -> Android Boot -> Root & Package)
/// - <= 500ms clean pause SLA without closing LDPlayer
/// - Fixed extension point `DeviceSessionHook` for SPEC_02/03
#[derive(Clone)]
pub struct DeviceReconciler {
    inner: Arc<ReconcilerInner>,
}

struct ReconcilerInner {
    config: ReconcilerConfig,
    store: InstanceStore,
    log_hub: DeviceLogHub,
    emulator: Arc<dyn EmulatorController>,
    adb: Arc<dyn AdbReadinessProbe>,
    session_hook: Arc<dyn DeviceSessionHook>,
    boot_limiter: BootRateLimiter,
    state: Mutex<ReconcilerState>,
    event_tx: broadcast::Sender<ReconcilerEvent>,
}

impl DeviceReconciler {
    pub fn new(
        config: ReconcilerConfig,
        store: InstanceStore,
        log_hub: DeviceLogHub,
        emulator: Arc<dyn EmulatorController>,
        adb: Arc<dyn AdbReadinessProbe>,
        session_hook: Arc<dyn DeviceSessionHook>,
    ) -> Self {
        let (event_tx, _) = broadcast::channel(512);
        let boot_limiter =
            BootRateLimiter::new(config.max_concurrent_boots, config.stagger_delay);
        Self {
            inner: Arc::new(ReconcilerInner {
                config,
                store,
                log_hub,
                emulator,
                adb,
                session_hook,
                boot_limiter,
                state: Mutex::new(ReconcilerState {
                    app_packages: HashMap::new(),
                    app_default_tasks: HashMap::new(),
                    devices: HashMap::new(),
                    last_emitted_list: Vec::new(),
                }),
                event_tx,
            }),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ReconcilerEvent> {
        self.inner.event_tx.subscribe()
    }

    pub fn log_hub(&self) -> &DeviceLogHub {
        &self.inner.log_hub
    }

    pub fn store(&self) -> &InstanceStore {
        &self.inner.store
    }

    pub async fn register_app(
        &self,
        app_id: &str,
        package_name: &str,
        default_tasks: Vec<InstanceTaskToggle>,
    ) {
        let mut st = self.inner.state.lock().await;
        st.app_packages
            .insert(app_id.to_string(), package_name.to_string());
        st.app_default_tasks
            .insert(app_id.to_string(), default_tasks);
    }

    /// Scans LDPlayer instances, syncs `InstanceStore`, detects external stops, and emits diff-only `device:list-updated`.
    pub async fn scan_devices(&self, app_id: &str) -> Result<Vec<DeviceRuntimeView>, ServiceError> {
        let emulators = self.inner.emulator.list_emulators().await.map_err(|e| {
            ServiceError::new("EMULATOR_SCAN_FAILED", e, true, "scan_devices")
        })?;

        let adb_entries = self.inner.adb.list_adb_devices().await.unwrap_or_default();
        let default_tasks = {
            let st = self.inner.state.lock().await;
            st.app_default_tasks
                .get(app_id)
                .cloned()
                .unwrap_or_default()
        };

        let mut external_stops: Vec<(String, String, CancellationToken)> = Vec::new();
        let mut recovered_warnings: Vec<(String, String)> = Vec::new();
        let now_ms = current_epoch_ms();

        let (views, should_emit_list) = {
            let mut st = self.inner.state.lock().await;
            let mut seen_ids = std::collections::HashSet::new();

            for mut rec in emulators {
                seen_ids.insert(rec.device_id.clone());
                if rec.adb_serial.is_none() {
                    rec.adb_serial = resolve_ld_adb_serial(rec.ld_index, &adb_entries);
                }

                let (profile, recovered) = self.inner.store.load_or_create(
                    app_id,
                    &rec.device_id,
                    rec.ld_index,
                    &rec.display_name,
                    &default_tasks,
                )?;
                if recovered {
                    recovered_warnings
                        .push((rec.device_id.clone(), rec.display_name.clone()));
                }

                if let Some(existing) = st.devices.get_mut(&rec.device_id) {
                    let was_running_or_ready = matches!(
                        existing.state,
                        DeviceState::ReadyMonitoring | DeviceState::Running
                    );
                    let externally_stopped = was_running_or_ready && !rec.powered_on;

                    // Update power/hwnd/pid/display_name without overwriting orchestration state (Section 3.4)
                    existing.record = rec.clone();
                    existing.profile.display_name = rec.display_name.clone();
                    existing.profile.ld_index = rec.ld_index;

                    if externally_stopped {
                        if let Some(tok) = existing.cancel_token.take() {
                            external_stops.push((
                                existing.record.device_id.clone(),
                                existing.record.display_name.clone(),
                                tok,
                            ));
                        }
                        existing.generation = existing.generation.saturating_add(1);
                        existing.state = DeviceState::Offline;
                        existing.active_task_id = None;
                        existing.updated_at_ms = now_ms;
                    } else if !existing.state.is_active_lifecycle()
                        && existing.state != DeviceState::Paused
                        && existing.state != DeviceState::WaitingForTask
                        && existing.state != DeviceState::NeedsAttention
                        && existing.state != DeviceState::Error
                    {
                        existing.state = if rec.powered_on {
                            DeviceState::ReadyMonitoring
                        } else {
                            DeviceState::Offline
                        };
                    }
                } else {
                    // Freshly discovered in this process: never auto-arm from stale disk file on first load
                    // unless explicitly toggled in this session (keeps startup safe & predictable).
                    let mut initial_profile = profile;
                    if initial_profile.enabled {
                        initial_profile.enabled = false;
                        let _ = self.inner.store.save(&initial_profile);
                    }
                    let initial_state = if rec.powered_on {
                        DeviceState::ReadyMonitoring
                    } else {
                        DeviceState::Offline
                    };
                    st.devices.insert(
                        rec.device_id.clone(),
                        ManagedDevice {
                            record: rec,
                            profile: initial_profile,
                            state: initial_state,
                            active_task_id: None,
                            generation: 0,
                            updated_at_ms: now_ms,
                            cancel_token: None,
                            active_task_token: None,
                            worker_handle: None,
                        },
                    );
                }
            }

            // Remove vanished emulators if they have no live worker
            st.devices
                .retain(|id, dev| seen_ids.contains(id) || dev.worker_handle.is_some());

            let mut list: Vec<DeviceRuntimeView> = st
                .devices
                .values()
                .map(|d| d.to_view(&self.inner.log_hub))
                .collect();
            list.sort_by_key(|v| v.ld_index);

            let diff = !views_structurally_equal(&st.last_emitted_list, &list);
            if diff {
                st.last_emitted_list = list.clone();
            }
            (list, diff)
        };

        for (dev_id, dev_name) in recovered_warnings {
            self.inner.log_hub.emit(
                Some(&dev_id),
                dev_name,
                LogLevel::Warn,
                LogCategory::System,
                "Hồ sơ cấu hình bị lỗi, đã tự khôi phục từ bản sao lưu",
            );
        }

        for (dev_id, dev_name, tok) in external_stops {
            tok.cancel();
            self.inner.log_hub.emit(
                Some(&dev_id),
                dev_name,
                LogLevel::Warn,
                LogCategory::Emulator,
                "Giả lập đã bị đóng từ bên ngoài",
            );
            if let Some(view) = self.get_device_view(&dev_id).await {
                let _ = self.inner.event_tx.send(ReconcilerEvent::StateChanged(view));
            }
        }

        if should_emit_list {
            let _ = self
                .inner
                .event_tx
                .send(ReconcilerEvent::ListUpdated(views.clone()));
        }

        Ok(views)
    }

    pub async fn get_device_view(&self, device_id: &str) -> Option<DeviceRuntimeView> {
        let st = self.inner.state.lock().await;
        st.devices
            .get(device_id)
            .map(|d| d.to_view(&self.inner.log_hub))
    }

    pub async fn list_device_views(&self) -> Vec<DeviceRuntimeView> {
        let st = self.inner.state.lock().await;
        let mut list: Vec<DeviceRuntimeView> = st
            .devices
            .values()
            .map(|d| d.to_view(&self.inner.log_hub))
            .collect();
        list.sort_by_key(|v| v.ld_index);
        list
    }

    pub async fn get_instance_profile(
        &self,
        app_id: &str,
        device_id: &str,
    ) -> Result<InstanceProfile, ServiceError> {
        {
            let st = self.inner.state.lock().await;
            if let Some(dev) = st.devices.get(device_id) {
                if dev.profile.app_id == app_id {
                    return Ok(dev.profile.clone());
                }
            }
        }
        let default_tasks = {
            let st = self.inner.state.lock().await;
            st.app_default_tasks
                .get(app_id)
                .cloned()
                .unwrap_or_default()
        };
        let ld_index = parse_ld_index_from_device_id(device_id).unwrap_or(0);
        let (profile, recovered) = self.inner.store.load_or_create(
            app_id,
            device_id,
            ld_index,
            device_id,
            &default_tasks,
        )?;
        if recovered {
            self.inner.log_hub.emit(
                Some(device_id),
                &profile.display_name,
                LogLevel::Warn,
                LogCategory::System,
                "Hồ sơ cấu hình bị lỗi, đã tự khôi phục từ bản sao lưu",
            );
        }
        Ok(profile)
    }

    /// Toggles device checkbox (`enabled`), saves atomically, and reconciles worker lifecycle.
    pub async fn toggle_device_enabled(
        &self,
        app_id: &str,
        device_id: &str,
        enabled: bool,
    ) -> Result<DeviceRuntimeView, ServiceError> {
        let profile_to_save = {
            let mut st = self.inner.state.lock().await;
            let dev = st.devices.get_mut(device_id).ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    "toggle_device_enabled",
                )
            })?;
            dev.profile.app_id = app_id.to_string();
            dev.profile.enabled = enabled;
            dev.profile.clone()
        };

        self.inner.store.save(&profile_to_save)?;
        self.reconcile_device(app_id, device_id, ToggleOrigin::DeviceCheckbox)
            .await
    }

    pub async fn toggle_all_devices(
        &self,
        app_id: &str,
        enabled: bool,
    ) -> Result<Vec<DeviceRuntimeView>, ServiceError> {
        let ids: Vec<String> = {
            let st = self.inner.state.lock().await;
            let mut pairs: Vec<(u32, String)> = st
                .devices
                .values()
                .map(|d| (d.record.ld_index, d.record.device_id.clone()))
                .collect();
            pairs.sort_by_key(|(idx, _)| *idx);
            pairs.into_iter().map(|(_, id)| id).collect()
        };

        let mut results = Vec::with_capacity(ids.len());
        for id in ids {
            let view = self.toggle_device_enabled(app_id, &id, enabled).await?;
            results.push(view);
        }
        Ok(results)
    }

    /// Toggles a single task checkbox strictly inside `device_id`'s `InstanceProfile` (zero cross-device leakage).
    pub async fn toggle_instance_task(
        &self,
        app_id: &str,
        device_id: &str,
        task_id: &str,
        enabled: bool,
    ) -> Result<DeviceRuntimeView, ServiceError> {
        let (profile_to_save, was_active_task, remaining_next_task, dev_name, task_token_to_cancel) = {
            let mut st = self.inner.state.lock().await;
            let dev = st.devices.get_mut(device_id).ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    "toggle_instance_task",
                )
            })?;
            dev.profile.app_id = app_id.to_string();
            if let Some(t) = dev.profile.tasks.iter_mut().find(|t| t.task_id == task_id) {
                t.enabled = enabled;
                if enabled && t.status == "DONE" {
                    t.status = "NOT_STARTED".to_string();
                }
            } else {
                dev.profile.tasks.push(InstanceTaskToggle {
                    task_id: task_id.to_string(),
                    enabled,
                    status: "NOT_STARTED".to_string(),
                });
            }

            let was_active = !enabled && dev.active_task_id.as_deref() == Some(task_id);
            let next_task = dev.profile.first_runnable_task_id();
            let worker_alive = dev.worker_handle.is_some();

            // Section 4.2 row 6: If unchecked active task A while task B remains enabled,
            // keep DeviceWorker alive and cancel only `active_task_token`.
            let task_tok = if was_active && worker_alive && next_task.is_some() {
                let old_tok = dev.active_task_token.take();
                dev.active_task_token = Some(CancellationToken::new());
                dev.active_task_id = next_task.clone();
                dev.updated_at_ms = current_epoch_ms();
                old_tok
            } else {
                None
            };

            (
                dev.profile.clone(),
                was_active && worker_alive && next_task.is_some(),
                next_task,
                dev.record.display_name.clone(),
                task_tok,
            )
        };

        self.inner.store.save(&profile_to_save)?;

        if was_active_task {
            if let Some(tok) = task_token_to_cancel {
                tok.cancel();
            }
            self.inner.log_hub.emit(
                Some(device_id),
                dev_name,
                LogLevel::Info,
                LogCategory::Reconciler,
                format!(
                    "Đã bỏ chọn nhiệm vụ {task_id} — chuyển kiểm tra nhiệm vụ kế tiếp ({}).",
                    remaining_next_task.unwrap_or_default()
                ),
            );
            let view = self.get_device_view(device_id).await.ok_or_else(|| {
                ServiceError::new("DEVICE_NOT_FOUND", "Không tìm thấy thiết bị", false, "task")
            })?;
            let _ = self
                .inner
                .event_tx
                .send(ReconcilerEvent::StateChanged(view.clone()));
            return Ok(view);
        }

        self.reconcile_device(app_id, device_id, ToggleOrigin::TaskCheckbox)
            .await
    }

    pub async fn arrange_emulator_windows(&self) -> Result<String, ServiceError> {
        let msg = self.inner.emulator.arrange_windows().await.map_err(|e| {
            self.inner.log_hub.emit_system(
                LogLevel::Error,
                LogCategory::Emulator,
                format!("[LDPlayer] Lỗi sắp xếp cửa sổ: {e}"),
            );
            ServiceError::new("ARRANGE_WINDOWS_FAILED", e, true, "arrange_windows")
        })?;
        self.inner
            .log_hub
            .emit_system(LogLevel::Success, LogCategory::Emulator, &msg);
        Ok(msg)
    }

    async fn reconcile_device(
        &self,
        app_id: &str,
        device_id: &str,
        origin: ToggleOrigin,
    ) -> Result<DeviceRuntimeView, ServiceError> {
        enum Action {
            Spawn {
                gen: u64,
                record: EmulatorRecord,
                package_name: String,
                cancel_token: CancellationToken,
                was_paused: bool,
                prev_handle: Option<JoinHandle<()>>,
            },
            Stop {
                target_state: DeviceState,
                gen: u64,
                display_name: String,
                log_level: LogLevel,
                log_message: String,
                prev_token: Option<CancellationToken>,
                prev_handle: Option<JoinHandle<()>>,
            },
            WaitForTask {
                display_name: String,
            },
            Noop,
        }

        let action = {
            let mut st = self.inner.state.lock().await;
            let package_name = st
                .app_packages
                .get(app_id)
                .cloned()
                .unwrap_or_else(|| "com.tepaylink.kiemhieptinh2mobile".to_string());

            let dev = st.devices.get_mut(device_id).ok_or_else(|| {
                ServiceError::new(
                    "DEVICE_NOT_FOUND",
                    format!("Không tìm thấy thiết bị '{device_id}'"),
                    false,
                    "reconcile",
                )
            })?;

            let should_run = dev
                .profile
                .should_run(self.inner.config.allow_device_ready_without_tasks);
            let has_worker = dev.cancel_token.is_some();

            if should_run {
                if has_worker {
                    // Already running/starting under current generation; just refresh active task id
                    dev.active_task_id = dev.profile.first_runnable_task_id();
                    Action::Noop
                } else {
                    let was_paused = dev.state == DeviceState::Paused;
                    dev.generation = dev.generation.saturating_add(1);
                    let gen = dev.generation;
                    let tok = CancellationToken::new();
                    let prev_handle = dev.worker_handle.take();
                    dev.cancel_token = Some(tok.clone());
                    dev.active_task_token = Some(CancellationToken::new());
                    dev.active_task_id = dev.profile.first_runnable_task_id();
                    dev.state = if dev.record.powered_on {
                        DeviceState::CheckingAdb
                    } else {
                        DeviceState::WaitingLaunchSlot
                    };
                    dev.updated_at_ms = current_epoch_ms();
                    Action::Spawn {
                        gen,
                        record: dev.record.clone(),
                        package_name,
                        cancel_token: tok,
                        was_paused,
                        prev_handle,
                    }
                }
            } else if !dev.profile.enabled {
                // Fix 3 (SPEC_01.1): Only transition to PAUSED & emit WARN when an active session is running.
                // When already OFFLINE / PAUSED / NEEDS_ATTENTION / ERROR with no active worker,
                // keep current state and emit ZERO pause WARN logs.
                let has_active_session = has_worker || dev.state.is_active_lifecycle();
                if has_active_session {
                    dev.generation = dev.generation.saturating_add(1);
                    let gen = dev.generation;
                    let prev_token = dev.cancel_token.take();
                    let prev_handle = dev.worker_handle.take();
                    dev.active_task_token = None;
                    dev.active_task_id = None;
                    if prev_token.is_some() {
                        dev.state = DeviceState::Pausing;
                    } else {
                        dev.state = DeviceState::Paused;
                    }
                    dev.updated_at_ms = current_epoch_ms();
                    Action::Stop {
                        target_state: DeviceState::Paused,
                        gen,
                        display_name: dev.record.display_name.clone(),
                        log_level: LogLevel::Warn,
                        log_message:
                            "Người dùng đã bỏ chọn — tạm dừng an toàn (giữ nguyên giả lập)."
                                .to_string(),
                        prev_token,
                        prev_handle,
                    }
                } else {
                    dev.active_task_token = None;
                    dev.active_task_id = None;
                    if dev.state == DeviceState::WaitingForTask && !dev.record.powered_on {
                        dev.state = DeviceState::Offline;
                    }
                    dev.updated_at_ms = current_epoch_ms();
                    Action::Noop
                }
            } else {
                // Device is enabled, but has NO runnable task
                if has_worker {
                    dev.generation = dev.generation.saturating_add(1);
                    let gen = dev.generation;
                    let prev_token = dev.cancel_token.take();
                    let prev_handle = dev.worker_handle.take();
                    dev.active_task_token = None;
                    dev.active_task_id = None;
                    dev.state = DeviceState::Pausing;
                    dev.updated_at_ms = current_epoch_ms();
                    Action::Stop {
                        target_state: DeviceState::WaitingForTask,
                        gen,
                        display_name: dev.record.display_name.clone(),
                        log_level: LogLevel::Warn,
                        log_message: "Không còn nhiệm vụ nào được chọn — tạm dừng chờ.".to_string(),
                        prev_token,
                        prev_handle,
                    }
                } else {
                    dev.state = DeviceState::WaitingForTask;
                    dev.active_task_id = None;
                    dev.updated_at_ms = current_epoch_ms();
                    if origin == ToggleOrigin::DeviceCheckbox {
                        Action::WaitForTask {
                            display_name: dev.record.display_name.clone(),
                        }
                    } else {
                        Action::Noop
                    }
                }
            }
        };

        match action {
            Action::WaitForTask { display_name } => {
                self.inner.log_hub.emit(
                    Some(device_id),
                    display_name,
                    LogLevel::Info,
                    LogCategory::Reconciler,
                    "Đã bật tài khoản — đang chờ chọn ít nhất 1 nhiệm vụ để bắt đầu.",
                );
            }
            Action::Stop {
                target_state,
                gen,
                display_name,
                log_level,
                log_message,
                prev_token,
                prev_handle,
            } => {
                if let Some(tok) = prev_token {
                    tok.cancel();
                }
                if let Some(handle) = prev_handle {
                    // Enforce <= 500ms clean exit SLA without blocking indefinitely
                    if tokio::time::timeout(self.inner.config.pause_ack_timeout, handle)
                        .await
                        .is_err()
                    {
                        self.inner.log_hub.emit(
                            Some(device_id),
                            &display_name,
                            LogLevel::Warn,
                            LogCategory::Reconciler,
                            "Worker quá 500ms khi tạm dừng — đã cưỡng chế thu hồi thế hệ cũ.",
                        );
                    }
                }
                // Apply final state ONLY if generation has not advanced again (rapid-toggle race guard!)
                let mut should_emit_log = false;
                {
                    let mut st = self.inner.state.lock().await;
                    if let Some(dev) = st.devices.get_mut(device_id) {
                        if dev.generation == gen {
                            dev.state = target_state;
                            dev.updated_at_ms = current_epoch_ms();
                            should_emit_log = true;
                        }
                    }
                }
                if should_emit_log {
                    self.inner.log_hub.emit(
                        Some(device_id),
                        display_name,
                        log_level,
                        LogCategory::Reconciler,
                        log_message,
                    );
                }
            }
            Action::Spawn {
                gen,
                record,
                package_name,
                cancel_token,
                was_paused,
                prev_handle,
            } => {
                if let Some(h) = prev_handle {
                    h.abort();
                }
                let start_msg = if was_paused {
                    "Tiếp tục phiên làm việc từ trạng thái hiện tại."
                } else {
                    "Bắt đầu khởi chạy phiên làm việc."
                };
                self.inner.log_hub.emit(
                    Some(device_id),
                    &record.display_name,
                    LogLevel::Info,
                    LogCategory::Reconciler,
                    start_msg,
                );

                let reconciler = self.clone();
                let app_id_owned = app_id.to_string();
                let device_id_owned = device_id.to_string();
                let handle = tokio::spawn(async move {
                    reconciler
                        .run_device_worker(
                            app_id_owned,
                            device_id_owned,
                            gen,
                            record,
                            package_name,
                            cancel_token,
                        )
                        .await;
                });

                let mut st = self.inner.state.lock().await;
                if let Some(dev) = st.devices.get_mut(device_id) {
                    if dev.generation == gen {
                        dev.worker_handle = Some(handle);
                    } else {
                        handle.abort();
                    }
                } else {
                    handle.abort();
                }
            }
            Action::Noop => {}
        }

        let view = self.get_device_view(device_id).await.ok_or_else(|| {
            ServiceError::new("DEVICE_NOT_FOUND", "Không tìm thấy thiết bị", false, "reconcile")
        })?;
        let _ = self
            .inner
            .event_tx
            .send(ReconcilerEvent::StateChanged(view.clone()));
        Ok(view)
    }

    async fn set_worker_state(&self, device_id: &str, worker_gen: u64, new_state: DeviceState) -> bool {
        let view_opt = {
            let mut st = self.inner.state.lock().await;
            let Some(dev) = st.devices.get_mut(device_id) else {
                return false;
            };
            // Monotonic Generation Guard (Section 4.4): discard any stale worker updates
            if dev.generation != worker_gen {
                return false;
            }
            dev.state = new_state;
            dev.updated_at_ms = current_epoch_ms();
            Some(dev.to_view(&self.inner.log_hub))
        };
        if let Some(view) = view_opt {
            let _ = self.inner.event_tx.send(ReconcilerEvent::StateChanged(view));
            true
        } else {
            false
        }
    }

    async fn set_worker_powered_on(&self, device_id: &str, worker_gen: u64, powered_on: bool, serial: Option<String>) {
        let mut st = self.inner.state.lock().await;
        if let Some(dev) = st.devices.get_mut(device_id) {
            if dev.generation == worker_gen {
                dev.record.powered_on = powered_on;
                if let Some(s) = serial {
                    dev.record.adb_serial = Some(s);
                }
                dev.updated_at_ms = current_epoch_ms();
            }
        }
    }

    async fn emit_worker_log(
        &self,
        device_id: &str,
        display_name: &str,
        worker_gen: u64,
        level: LogLevel,
        category: LogCategory,
        message: impl Into<String>,
    ) {
        let still_current = {
            let st = self.inner.state.lock().await;
            st.devices
                .get(device_id)
                .map(|d| d.generation == worker_gen)
                .unwrap_or(false)
        };
        if !still_current {
            return;
        }
        self.inner
            .log_hub
            .emit(Some(device_id), display_name, level, category, message);
        if let Some(view) = self.get_device_view(device_id).await {
            let _ = self.inner.event_tx.send(ReconcilerEvent::StateChanged(view));
        }
    }

    async fn clear_finished_worker(&self, device_id: &str, worker_gen: u64) {
        let mut st = self.inner.state.lock().await;
        if let Some(dev) = st.devices.get_mut(device_id) {
            if dev.generation == worker_gen {
                dev.cancel_token = None;
                dev.active_task_token = None;
                dev.worker_handle = None;
            }
        }
    }

    async fn check_vbox_com_hang_once(
        &self,
        meta: WorkerMeta<'_>,
        launch_started_at: Option<Instant>,
        warned_vbox_hang: &mut bool,
        cancel_token: &CancellationToken,
    ) -> bool {
        if *warned_vbox_hang {
            return false;
        }
        let Some(started_at) = launch_started_at else {
            return false;
        };
        if started_at.elapsed() < self.inner.config.vbox_hang_warn_after {
            return false;
        }
        let vpid = tokio::select! {
            biased;
            _ = cancel_token.cancelled() => return true,
            res = self.inner.emulator.get_vbox_pid(meta.ld_index) => res,
        };
        if let Some(pid) = vpid {
            if pid <= 0 {
                *warned_vbox_hang = true;
                self.emit_worker_log(
                    meta.device_id,
                    meta.display_name,
                    meta.worker_gen,
                    LogLevel::Warn,
                    LogCategory::Emulator,
                    "Cảnh báo: Ld9BoxSVC có dấu hiệu treo COM (vbox_pid=-1) sau 20s — hãy kiểm tra hoặc khởi động lại dịch vụ LDPlayer.",
                )
                .await;
            }
        }
        false
    }

    /// 4-Gate Device Readiness Pipeline + DeviceSessionHook invocation (Sections 4.3 & 5).
    async fn run_device_worker(
        &self,
        app_id: String,
        device_id: String,
        worker_gen: u64,
        initial_record: EmulatorRecord,
        package_name: String,
        cancel_token: CancellationToken,
    ) {
        self.run_device_worker_inner(
            app_id,
            device_id.clone(),
            worker_gen,
            initial_record,
            package_name,
            cancel_token,
        )
        .await;
        self.clear_finished_worker(&device_id, worker_gen).await;
    }

    async fn run_device_worker_inner(
        &self,
        app_id: String,
        device_id: String,
        worker_gen: u64,
        initial_record: EmulatorRecord,
        package_name: String,
        cancel_token: CancellationToken,
    ) {
        let ld_index = initial_record.ld_index;
        let display_name = initial_record.display_name.clone();
        let mut launch_started_at: Option<Instant> = None;
        let mut warned_vbox_hang = false;

        self.emit_worker_log(
            &device_id,
            &display_name,
            worker_gen,
            LogLevel::Info,
            LogCategory::Emulator,
            format!("Bắt đầu kiểm tra trạng thái giả lập {display_name}"),
        )
        .await;

        // Refresh current power state from list2 before deciding whether Gate 1 launch is needed
        let currently_powered_on = match tokio::select! {
            biased;
            _ = cancel_token.cancelled() => return,
            res = self.inner.emulator.list_emulators() => res,
        } {
            Ok(list) => list
                .iter()
                .find(|e| e.ld_index == ld_index)
                .map(|e| e.powered_on && e.pid.unwrap_or(0) > 0)
                .unwrap_or(initial_record.powered_on),
            Err(_) => initial_record.powered_on,
        };

        // ============================================================
        // GATE 1: Emulator Power (only acquires BootSemaphore if OFF)
        // ============================================================
        let mut boot_permit = None;
        if !currently_powered_on {
            if !self
                .set_worker_state(&device_id, worker_gen, DeviceState::WaitingLaunchSlot)
                .await
            {
                return;
            }
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Info,
                LogCategory::Emulator,
                "Giả lập đang tắt — chờ lượt khởi động...",
            )
            .await;

            let Some(permit) = self.inner.boot_limiter.acquire(&cancel_token).await else {
                return;
            };
            boot_permit = Some(permit);

            if !self
                .set_worker_state(&device_id, worker_gen, DeviceState::LaunchingEmulator)
                .await
            {
                return;
            }
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Info,
                LogCategory::Emulator,
                format!("Đang mở giả lập {display_name} (chế độ ẩn CMD)..."),
            )
            .await;

            // Launch with up to 1 retry if exit != 0 (Section 5 Gate 1)
            let mut launched_ok = false;
            for attempt in 1..=2 {
                let launch_res = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => return,
                    res = self.inner.emulator.launch_emulator(ld_index) => res,
                };
                match launch_res {
                    Ok(_) => {
                        launched_ok = true;
                        break;
                    }
                    Err(e) => {
                        if attempt == 1 {
                            self.emit_worker_log(
                                &device_id,
                                &display_name,
                                worker_gen,
                                LogLevel::Warn,
                                LogCategory::Emulator,
                                format!("Lệnh mở giả lập thử lần 1 gặp lỗi ({e}), thử lại..."),
                            )
                            .await;
                        } else {
                            self.emit_worker_log(
                                &device_id,
                                &display_name,
                                worker_gen,
                                LogLevel::Error,
                                LogCategory::Emulator,
                                format!("Không thể khởi động LDPlayer sau 2 lần thử: {e}"),
                            )
                            .await;
                            self.set_worker_state(&device_id, worker_gen, DeviceState::Error)
                                .await;
                            return;
                        }
                    }
                }
            }
            if !launched_ok {
                return;
            }

            let gate1_start = Instant::now();
            launch_started_at = Some(gate1_start);
            let mut powered = false;
            while gate1_start.elapsed() < self.inner.config.gate1_timeout {
                if cancel_token.is_cancelled() {
                    return;
                }
                let check = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => return,
                    res = self.inner.emulator.list_emulators() => res,
                };
                if let Ok(list) = check {
                    if let Some(inst) = list.iter().find(|e| e.ld_index == ld_index) {
                        if inst.powered_on && inst.pid.unwrap_or(0) > 0 {
                            powered = true;
                            break;
                        }
                    }
                }
                if self
                    .check_vbox_com_hang_once(
                        WorkerMeta {
                            device_id: &device_id,
                            display_name: &display_name,
                            ld_index,
                            worker_gen,
                        },
                        launch_started_at,
                        &mut warned_vbox_hang,
                        &cancel_token,
                    )
                    .await
                {
                    return;
                }
                tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => return,
                    _ = tokio::time::sleep(self.inner.config.poll_interval) => {}
                }
            }

            if !powered {
                let gate1_secs = self.inner.config.gate1_timeout.as_secs();
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Error,
                    LogCategory::Emulator,
                    format!("Không thể khởi động LDPlayer sau {gate1_secs}s."),
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::Error)
                    .await;
                return;
            }
            self.set_worker_powered_on(&device_id, worker_gen, true, None)
                .await;
        } else {
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Info,
                LogCategory::Emulator,
                "Giả lập đã mở sẵn — kiểm tra kết nối ADB...",
            )
            .await;
        }

        // ============================================================
        // GATE 2: ADB Transport (45s timeout, auto adb connect every 5s)
        // ============================================================
        if !self
            .set_worker_state(&device_id, worker_gen, DeviceState::CheckingAdb)
            .await
        {
            return;
        }
        let (serial_emu, serial_tcp) = InstanceProfile::ld_adb_candidates(ld_index);
        let gate2_start = Instant::now();
        let mut last_connect_attempt: Option<Instant> = None;
        let mut resolved_serial: Option<String> = None;

        while gate2_start.elapsed() < self.inner.config.gate2_timeout {
            if cancel_token.is_cancelled() {
                return;
            }
            // Priority 1: emulator-(5554+2i)
            let st_emu = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.get_state(&serial_emu) => res.unwrap_or(AdbTransportState::NotFound),
            };
            if st_emu == AdbTransportState::Device {
                resolved_serial = Some(serial_emu.clone());
                break;
            }
            if st_emu == AdbTransportState::Unauthorized {
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Error,
                    LogCategory::Adb,
                    "ADB chưa được cấp quyền (unauthorized).",
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::NeedsAttention)
                    .await;
                return;
            }

            // Priority 2: 127.0.0.1:(5555+2i)
            let st_tcp = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.get_state(&serial_tcp) => res.unwrap_or(AdbTransportState::NotFound),
            };
            if st_tcp == AdbTransportState::Device {
                resolved_serial = Some(serial_tcp.clone());
                break;
            }
            if st_tcp == AdbTransportState::Unauthorized {
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Error,
                    LogCategory::Adb,
                    "ADB chưa được cấp quyền (unauthorized).",
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::NeedsAttention)
                    .await;
                return;
            }

            // Every 5s proactively issue `adb connect 127.0.0.1:{5555+2i}`
            let should_connect = last_connect_attempt
                .map(|t| t.elapsed() >= self.inner.config.gate2_connect_interval)
                .unwrap_or(true);
            if should_connect {
                last_connect_attempt = Some(Instant::now());
                let _ = tokio::select! {
                    biased;
                    _ = cancel_token.cancelled() => return,
                    res = self.inner.adb.connect(&serial_tcp) => res,
                };
            }

            if self
                .check_vbox_com_hang_once(
                    WorkerMeta {
                        device_id: &device_id,
                        display_name: &display_name,
                        ld_index,
                        worker_gen,
                    },
                    launch_started_at,
                    &mut warned_vbox_hang,
                    &cancel_token,
                )
                .await
            {
                return;
            }

            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                _ = tokio::time::sleep(self.inner.config.poll_interval) => {}
            }
        }

        let Some(adb_serial) = resolved_serial else {
            let gate2_secs = self.inner.config.gate2_timeout.as_secs();
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Error,
                LogCategory::Adb,
                format!("Không thể kết nối ADB sau {gate2_secs}s."),
            )
            .await;
            self.set_worker_state(&device_id, worker_gen, DeviceState::Error)
                .await;
            return;
        };

        self.set_worker_powered_on(&device_id, worker_gen, true, Some(adb_serial.clone()))
            .await;
        self.emit_worker_log(
            &device_id,
            &display_name,
            worker_gen,
            LogLevel::Info,
            LogCategory::Adb,
            "ADB kết nối thành công",
        )
        .await;

        // ============================================================
        // GATE 3: Android Boot (sys.boot_completed == "1" & bootanim == "stopped"|empty, 90s)
        // ============================================================
        if !self
            .set_worker_state(&device_id, worker_gen, DeviceState::WaitingAndroidBoot)
            .await
        {
            return;
        }
        let gate3_start = Instant::now();
        let mut booted = false;

        while gate3_start.elapsed() < self.inner.config.gate3_timeout {
            if cancel_token.is_cancelled() {
                return;
            }
            let boot_completed = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.get_prop(&adb_serial, "sys.boot_completed") => res.unwrap_or_default(),
            };
            let bootanim = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.get_prop(&adb_serial, "init.svc.bootanim") => res.unwrap_or_default(),
            };

            let bc = boot_completed.trim();
            let ba = bootanim.trim();
            if bc == "1" && (ba == "stopped" || ba.is_empty()) {
                booted = true;
                break;
            }

            // Dedup-friendly progress message (identical string merges into (xN) within 15s window)
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Info,
                LogCategory::Adb,
                "Đang chờ Android khởi động xong...",
            )
            .await;

            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                _ = tokio::time::sleep(self.inner.config.poll_interval) => {}
            }
        }

        // Release BootSemaphore permit immediately after Gate 3 (Section 5)
        drop(boot_permit);

        if !booted {
            let gate3_secs = self.inner.config.gate3_timeout.as_secs();
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Error,
                LogCategory::Adb,
                format!("Android khởi động quá thời gian ({gate3_secs}s)."),
            )
            .await;
            self.set_worker_state(&device_id, worker_gen, DeviceState::Error)
                .await;
            return;
        }

        // ============================================================
        // GATE 4: Root (`su -c id` -> uid=0(root)) & Game APK (`pm path <pkg>` -> package:)
        // ============================================================
        if !self
            .set_worker_state(&device_id, worker_gen, DeviceState::CheckingRootAndApp)
            .await
        {
            return;
        }
        let gate4_start = Instant::now();
        let mut root_ok = false;
        let mut pkg_ok = false;

        while gate4_start.elapsed() < self.inner.config.gate4_timeout {
            if cancel_token.is_cancelled() {
                return;
            }
            let root_out = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.check_root_id(&adb_serial) => res.unwrap_or_default(),
            };
            root_ok = root_out.contains("uid=0(root)") || root_out.contains("uid=0");

            let pkg_out = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                res = self.inner.adb.check_package_path(&adb_serial, &package_name) => res.unwrap_or_default(),
            };
            pkg_ok = pkg_out.contains("package:");

            if root_ok && pkg_ok {
                break;
            }
            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => return,
                _ = tokio::time::sleep(self.inner.config.poll_interval) => {}
            }
        }

        if !root_ok {
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Error,
                LogCategory::Adb,
                "Thiếu quyền Root — mở Cài đặt LDPlayer > Khác > Bật Root.",
            )
            .await;
            self.set_worker_state(&device_id, worker_gen, DeviceState::NeedsAttention)
                .await;
            return;
        }

        if !pkg_ok {
            self.emit_worker_log(
                &device_id,
                &display_name,
                worker_gen,
                LogLevel::Error,
                LogCategory::Adb,
                format!("Chưa cài đặt game {package_name} trên giả lập này."),
            )
            .await;
            self.set_worker_state(&device_id, worker_gen, DeviceState::NeedsAttention)
                .await;
            return;
        }

        // ============================================================
        // ALL 4 GATES PASSED -> Sync ready summary + state in one atomic event, then invoke DeviceSessionHook
        // ============================================================
        let ready_view_opt = {
            let mut st = self.inner.state.lock().await;
            let Some(dev) = st.devices.get_mut(&device_id) else {
                return;
            };
            if dev.generation != worker_gen {
                return;
            }
            self.inner.log_hub.emit(
                Some(&device_id),
                &display_name,
                LogLevel::Success,
                LogCategory::Session,
                READY_MONITORING_SUMMARY,
            );
            dev.state = DeviceState::ReadyMonitoring;
            dev.updated_at_ms = current_epoch_ms();
            Some(dev.to_view(&self.inner.log_hub))
        };
        if let Some(view) = ready_view_opt {
            let _ = self
                .inner
                .event_tx
                .send(ReconcilerEvent::StateChanged(view));
        } else {
            return;
        }

        let ctx = DeviceReadyContext {
            app_id,
            device_id: device_id.clone(),
            ld_index,
            display_name: display_name.clone(),
            adb_serial,
            package_name,
        };

        let exit_reason = self
            .inner
            .session_hook
            .run_session(ctx, cancel_token.clone())
            .await;

        match exit_reason {
            SessionExitReason::CancelledByUser => {
                // Reconciler handles final Paused/WaitingForTask transition
            }
            SessionExitReason::AllTasksCompleted => {
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Success,
                    LogCategory::Session,
                    "Đã hoàn tất toàn bộ nhiệm vụ được chọn.",
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::WaitingForTask)
                    .await;
            }
            SessionExitReason::EmulatorLost => {
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Warn,
                    LogCategory::Emulator,
                    "Giả lập đã bị đóng từ bên ngoài",
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::Offline)
                    .await;
            }
            SessionExitReason::FatalError(err) => {
                self.emit_worker_log(
                    &device_id,
                    &display_name,
                    worker_gen,
                    LogLevel::Error,
                    LogCategory::Session,
                    format!("Lỗi phiên chạy: {err}"),
                )
                .await;
                self.set_worker_state(&device_id, worker_gen, DeviceState::Error)
                    .await;
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct WorkerMeta<'a> {
    device_id: &'a str,
    display_name: &'a str,
    ld_index: u32,
    worker_gen: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToggleOrigin {
    DeviceCheckbox,
    TaskCheckbox,
}

fn parse_ld_index_from_device_id(device_id: &str) -> Option<u32> {
    device_id
        .strip_prefix("ld-")
        .and_then(|s| s.parse::<u32>().ok())
}

fn views_structurally_equal(a: &[DeviceRuntimeView], b: &[DeviceRuntimeView]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b.iter()).all(|(x, y)| {
        x.device_id == y.device_id
            && x.ld_index == y.ld_index
            && x.display_name == y.display_name
            && x.enabled == y.enabled
            && x.state == y.state
            && x.powered_on == y.powered_on
            && x.status_text == y.status_text
            && x.latest_log_line == y.latest_log_line
            && x.active_task_id == y.active_task_id
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_hook::ReadyHeartbeatSessionHook;
    use atfarm_device_adb::AdbDeviceEntry;
    use atfarm_diagnostics::DeviceLogHubConfig;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::TempDir;

    struct MockEmulator {
        records: Mutex<Vec<EmulatorRecord>>,
        launch_delay: Duration,
        in_flight_launches: Arc<AtomicUsize>,
        max_observed_concurrent_launches: Arc<AtomicUsize>,
        vbox_pid_override: Option<i32>,
        launch_sets_powered_on: bool,
    }

    impl MockEmulator {
        fn new(count: u32, powered_on: bool, launch_delay: Duration) -> Self {
            let records = (0..count)
                .map(|i| EmulatorRecord {
                    device_id: format!("ld-{i}"),
                    ld_index: i,
                    display_name: if i == 0 {
                        "LDPlayer".to_string()
                    } else {
                        format!("LDPlayer-{i}")
                    },
                    powered_on,
                    pid: if powered_on { Some(1000 + i) } else { None },
                    top_hwnd: if powered_on { Some(2000 + i as isize) } else { None },
                    adb_serial: None,
                })
                .collect();
            Self {
                records: Mutex::new(records),
                launch_delay,
                in_flight_launches: Arc::new(AtomicUsize::new(0)),
                max_observed_concurrent_launches: Arc::new(AtomicUsize::new(0)),
                vbox_pid_override: None,
                launch_sets_powered_on: true,
            }
        }
    }

    #[async_trait]
    impl EmulatorController for MockEmulator {
        async fn list_emulators(&self) -> Result<Vec<EmulatorRecord>, String> {
            Ok(self.records.lock().await.clone())
        }

        async fn launch_emulator(&self, ld_index: u32) -> Result<String, String> {
            let cur = self.in_flight_launches.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_observed_concurrent_launches
                .fetch_max(cur, Ordering::SeqCst);

            if !self.launch_delay.is_zero() {
                tokio::time::sleep(self.launch_delay).await;
            }

            if self.launch_sets_powered_on {
                let mut guard = self.records.lock().await;
                if let Some(rec) = guard.iter_mut().find(|r| r.ld_index == ld_index) {
                    rec.powered_on = true;
                    rec.pid = Some(5000 + ld_index);
                }
            }

            self.in_flight_launches.fetch_sub(1, Ordering::SeqCst);
            Ok(format!("launched ld-{ld_index}"))
        }

        async fn arrange_windows(&self) -> Result<String, String> {
            Ok("arranged".to_string())
        }

        async fn get_vbox_pid(&self, _ld_index: u32) -> Option<i32> {
            self.vbox_pid_override
        }
    }

    struct MockAdbProbe {
        boot_delay_ms: u64,
        ready: bool,
        root_ok: bool,
        pkg_ok: bool,
    }

    impl MockAdbProbe {
        fn fast_ready() -> Self {
            Self {
                boot_delay_ms: 0,
                ready: true,
                root_ok: true,
                pkg_ok: true,
            }
        }
    }

    #[async_trait]
    impl AdbReadinessProbe for MockAdbProbe {
        async fn list_adb_devices(&self) -> Result<Vec<AdbDeviceEntry>, String> {
            Ok(Vec::new())
        }

        async fn get_state(&self, _serial: &str) -> Result<AdbTransportState, String> {
            if self.ready {
                Ok(AdbTransportState::Device)
            } else {
                Ok(AdbTransportState::Offline)
            }
        }

        async fn connect(&self, tcp_serial: &str) -> Result<String, String> {
            Ok(format!("connected to {tcp_serial}"))
        }

        async fn get_prop(&self, _serial: &str, prop: &str) -> Result<String, String> {
            if self.boot_delay_ms > 0 {
                tokio::time::sleep(Duration::from_millis(self.boot_delay_ms)).await;
            }
            if !self.ready {
                return Ok("0".to_string());
            }
            match prop {
                "sys.boot_completed" => Ok("1".to_string()),
                "init.svc.bootanim" => Ok("stopped".to_string()),
                _ => Ok(String::new()),
            }
        }

        async fn check_root_id(&self, _serial: &str) -> Result<String, String> {
            if self.root_ok {
                Ok("uid=0(root) gid=0(root)".to_string())
            } else {
                Ok("Permission denied".to_string())
            }
        }

        async fn check_package_path(
            &self,
            _serial: &str,
            package_name: &str,
        ) -> Result<String, String> {
            if self.pkg_ok {
                Ok(format!("package:/data/app/{package_name}/base.apk"))
            } else {
                Ok(String::new())
            }
        }
    }

    fn fast_config() -> ReconcilerConfig {
        ReconcilerConfig {
            max_concurrent_boots: 2,
            stagger_delay: Duration::from_millis(10),
            poll_interval: Duration::from_millis(15),
            gate1_timeout: Duration::from_secs(5),
            gate2_timeout: Duration::from_secs(5),
            gate2_connect_interval: Duration::from_millis(50),
            gate3_timeout: Duration::from_secs(5),
            gate4_timeout: Duration::from_secs(5),
            pause_ack_timeout: Duration::from_millis(500),
            vbox_hang_warn_after: Duration::from_secs(20),
            allow_device_ready_without_tasks: false,
        }
    }

    fn default_tasks() -> Vec<InstanceTaskToggle> {
        vec![
            InstanceTaskToggle {
                task_id: "nv-chinhtuyen".to_string(),
                enabled: false,
                status: "NOT_STARTED".to_string(),
            },
            InstanceTaskToggle {
                task_id: "nv-phu".to_string(),
                enabled: false,
                status: "NOT_STARTED".to_string(),
            },
        ]
    }

    /// U04: ShouldRun(D) in BOTH directions:
    /// (a) Tick device first -> WaitingForTask -> tick task -> spawns Worker -> ReadyMonitoring
    /// (b) Tick task first -> tick device -> spawns Worker immediately -> ReadyMonitoring
    #[tokio::test]
    async fn u04_should_run_both_directions() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(2, true, Duration::ZERO));
        let adb = Arc::new(MockAdbProbe::fast_ready());
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_millis(50),
        ));

        let rec = DeviceReconciler::new(fast_config(), store, log_hub, emu, adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();

        // Direction (a) on ld-0: tick device first -> WaitingForTask -> then tick task -> ReadyMonitoring
        let v0 = rec.toggle_device_enabled("kht2", "ld-0", true).await.unwrap();
        assert_eq!(v0.state, DeviceState::WaitingForTask);

        rec.toggle_instance_task("kht2", "ld-0", "nv-chinhtuyen", true)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        let v0_after = rec.get_device_view("ld-0").await.unwrap();
        assert_eq!(v0_after.state, DeviceState::ReadyMonitoring);
        assert_eq!(
            v0_after.latest_log_line.as_deref(),
            Some(READY_MONITORING_SUMMARY)
        );

        // Direction (b) on ld-1: tick task first -> then tick device -> spawns Worker immediately
        let v1_task = rec
            .toggle_instance_task("kht2", "ld-1", "nv-chinhtuyen", true)
            .await
            .unwrap();
        assert!(!v1_task.enabled);
        rec.toggle_device_enabled("kht2", "ld-1", true).await.unwrap();
        tokio::time::sleep(Duration::from_millis(120)).await;
        let v1_after = rec.get_device_view("ld-1").await.unwrap();
        assert_eq!(v1_after.state, DeviceState::ReadyMonitoring);

        // Clean up
        rec.toggle_all_devices("kht2", false).await.unwrap();
    }

    /// U05: Pause SLA <= 500ms & Clean Cancellation while sleeping in Gate 2/3 or running SessionHook
    #[tokio::test]
    async fn u05_pause_sla_and_cancellation() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(2, true, Duration::ZERO));
        // Slow/stuck ADB probe on gate 2/3 to test mid-gate cancellation!
        let slow_adb = Arc::new(MockAdbProbe {
            boot_delay_ms: 5000,
            ready: false,
            root_ok: true,
            pkg_ok: true,
        });
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_secs(10),
        ));

        let rec = DeviceReconciler::new(fast_config(), store, log_hub, emu.clone(), slow_adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();

        rec.toggle_instance_task("kht2", "ld-0", "nv-chinhtuyen", true)
            .await
            .unwrap();
        rec.toggle_device_enabled("kht2", "ld-0", true).await.unwrap();
        tokio::time::sleep(Duration::from_millis(60)).await;

        let t0 = Instant::now();
        let paused = rec.toggle_device_enabled("kht2", "ld-0", false).await.unwrap();
        let elapsed = t0.elapsed();

        assert_eq!(paused.state, DeviceState::Paused);
        assert!(
            elapsed <= Duration::from_millis(500),
            "Pause latency exceeded 500ms SLA: {:?}",
            elapsed
        );
        // Emulator must remain powered on (never closed on pause!)
        let emus = emu.list_emulators().await.unwrap();
        assert!(emus[0].powered_on);
    }

    /// U06: Rapid Toggle Race Condition (10 toggles in < 100ms) -> generation_id blocks stale events
    #[tokio::test]
    async fn u06_rapid_toggle_race_condition() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(1, true, Duration::ZERO));
        let adb = Arc::new(MockAdbProbe::fast_ready());
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_millis(30),
        ));

        let rec = DeviceReconciler::new(fast_config(), store, log_hub, emu, adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();
        rec.toggle_instance_task("kht2", "ld-0", "nv-chinhtuyen", true)
            .await
            .unwrap();

        // 10 rapid toggles ending on `false` (Paused)
        for i in 0..10 {
            let enable = i % 2 == 0;
            rec.toggle_device_enabled("kht2", "ld-0", enable)
                .await
                .unwrap();
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
        let final_off = rec.get_device_view("ld-0").await.unwrap();
        assert!(!final_off.enabled);
        assert_eq!(final_off.state, DeviceState::Paused);

        // Now 9 rapid toggles ending on `true` (ReadyMonitoring)
        for i in 0..9 {
            let enable = i % 2 == 0;
            rec.toggle_device_enabled("kht2", "ld-0", enable)
                .await
                .unwrap();
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
        let final_on = rec.get_device_view("ld-0").await.unwrap();
        assert!(final_on.enabled);
        assert_eq!(final_on.state, DeviceState::ReadyMonitoring);

        rec.toggle_device_enabled("kht2", "ld-0", false).await.unwrap();
    }

    /// U07: Staggered Boot Semaphore — 5 simultaneous offline emulators with max_concurrent_boots = 2
    #[tokio::test]
    async fn u07_staggered_boot_semaphore() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(5, false, Duration::from_millis(120)));
        let adb = Arc::new(MockAdbProbe::fast_ready());
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_millis(50),
        ));

        let mut cfg = fast_config();
        cfg.max_concurrent_boots = 2;
        cfg.stagger_delay = Duration::from_millis(40);

        let rec = DeviceReconciler::new(cfg, store, log_hub, emu.clone(), adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();

        for i in 0..5 {
            let dev_id = format!("ld-{i}");
            rec.toggle_instance_task("kht2", &dev_id, "nv-chinhtuyen", true)
                .await
                .unwrap();
        }
        rec.toggle_all_devices("kht2", true).await.unwrap();

        // Wait for all 5 emulators to reach ReadyMonitoring
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let views = rec.list_device_views().await;
            if views.iter().all(|v| v.state == DeviceState::ReadyMonitoring) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "Timed out waiting for 5 mock emulators to boot: {:?}",
                views
            );
            tokio::time::sleep(Duration::from_millis(30)).await;
        }

        let max_concurrent = emu.max_observed_concurrent_launches.load(Ordering::SeqCst);
        assert!(
            max_concurrent <= 2,
            "Max concurrent launches exceeded BootSemaphore limit (2): got {max_concurrent}"
        );
        assert!(max_concurrent >= 1);

        rec.toggle_all_devices("kht2", false).await.unwrap();
    }

    /// U09 (Fix 3): Calling `toggle_device_enabled(false)` on an `OFFLINE` device MUST keep
    /// `state == DeviceState::Offline` and produce `0` WARN log records.
    #[tokio::test]
    async fn u09_disable_offline_device_keeps_offline_and_emits_zero_warn() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(2, false, Duration::ZERO));
        let adb = Arc::new(MockAdbProbe::fast_ready());
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_millis(50),
        ));

        let rec = DeviceReconciler::new(fast_config(), store, log_hub.clone(), emu, adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();

        let before = rec.get_device_view("ld-0").await.unwrap();
        assert_eq!(before.state, DeviceState::Offline);

        let after = rec
            .toggle_device_enabled("kht2", "ld-0", false)
            .await
            .unwrap();
        assert_eq!(after.state, DeviceState::Offline);
        assert!(!after.enabled);

        let persisted = rec.get_instance_profile("kht2", "ld-0").await.unwrap();
        assert!(!persisted.enabled);

        let ld0_logs = log_hub.get_device_logs(Some("ld-0"), None);
        let warn_count = ld0_logs
            .iter()
            .filter(|e| e.level == LogLevel::Warn)
            .count();
        assert_eq!(
            warn_count, 0,
            "Disabling an OFFLINE device must produce 0 WARN logs, got: {:?}",
            ld0_logs
        );
    }

    /// U10 (Fix 4): Gate timeout error message dynamically reflects configured timeout (12s).
    #[tokio::test]
    async fn u10_dynamic_gate_timeout_message_reflects_config() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let emu = Arc::new(MockEmulator::new(1, true, Duration::ZERO));
        let stuck_adb = Arc::new(MockAdbProbe {
            boot_delay_ms: 0,
            ready: false,
            root_ok: true,
            pkg_ok: true,
        });
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_secs(5),
        ));

        let mut cfg = fast_config();
        cfg.gate2_timeout = Duration::from_secs(12);
        cfg.poll_interval = Duration::from_millis(100);
        cfg.gate2_connect_interval = Duration::from_secs(5);

        let rec = DeviceReconciler::new(cfg, store, log_hub.clone(), emu, stuck_adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();
        rec.toggle_instance_task("kht2", "ld-0", "nv-chinhtuyen", true)
            .await
            .unwrap();
        rec.toggle_device_enabled("kht2", "ld-0", true)
            .await
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(16);
        loop {
            if let Some(v) = rec.get_device_view("ld-0").await {
                if v.state == DeviceState::Error {
                    break;
                }
            }
            assert!(
                Instant::now() < deadline,
                "Timed out waiting for Gate 2 12s timeout to fire"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        let final_view = rec.get_device_view("ld-0").await.unwrap();
        assert_eq!(final_view.state, DeviceState::Error);
        let logs = log_hub.get_device_logs(Some("ld-0"), None);
        assert!(
            logs.iter()
                .any(|e| e.message.contains("12s") && e.message.contains("Không thể kết nối ADB")),
            "Expected dynamic 12s ADB timeout message, got: {:?}",
            logs
        );
        assert!(
            logs.iter().all(|e| !e.message.contains("45s")),
            "Hardcoded 45s string must not appear: {:?}",
            logs
        );
    }

    /// U11 (Fix 6): Early Ld9BoxSVC COM hang warning fires strictly ONCE when vbox_pid <= 0.
    #[tokio::test]
    async fn u11_vbox_com_hang_warning_emits_once_after_threshold() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let mut emu = MockEmulator::new(1, false, Duration::ZERO);
        emu.vbox_pid_override = Some(-1);
        emu.launch_sets_powered_on = false;
        let emu = Arc::new(emu);
        let adb = Arc::new(MockAdbProbe::fast_ready());
        let hook = Arc::new(ReadyHeartbeatSessionHook::with_interval(
            log_hub.clone(),
            Duration::from_secs(5),
        ));

        let mut cfg = fast_config();
        cfg.stagger_delay = Duration::ZERO;
        cfg.vbox_hang_warn_after = Duration::from_millis(60);
        cfg.gate1_timeout = Duration::from_millis(250);
        cfg.poll_interval = Duration::from_millis(25);

        let rec = DeviceReconciler::new(cfg, store, log_hub.clone(), emu, adb, hook);
        rec.register_app("kht2", "com.tepaylink.kiemhieptinh2mobile", default_tasks())
            .await;
        rec.scan_devices("kht2").await.unwrap();
        rec.toggle_instance_task("kht2", "ld-0", "nv-chinhtuyen", true)
            .await
            .unwrap();
        rec.toggle_device_enabled("kht2", "ld-0", true)
            .await
            .unwrap();

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(v) = rec.get_device_view("ld-0").await {
                if v.state == DeviceState::Error {
                    break;
                }
            }
            assert!(Instant::now() < deadline, "Timed out waiting for Gate 1 error");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        let logs = log_hub.get_device_logs(Some("ld-0"), None);
        let com_warns: Vec<_> = logs
            .iter()
            .filter(|e| e.level == LogLevel::Warn && e.message.contains("Ld9BoxSVC"))
            .collect();
        assert_eq!(
            com_warns.len(),
            1,
            "Ld9BoxSVC COM hang WARN must fire exactly once, got: {:?}",
            logs
        );
        assert_eq!(com_warns[0].repeat_count, 1);
    }
}
