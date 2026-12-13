//! ============================================================================
//! MODULE NHIỆM VỤ : auto_ai/loop_runner.rs
//! FILE            : crates/task-engine/src/auto_ai/loop_runner.rs
//! MỐC CẤP ĐỘ      : Theo catalog và cấu hình từng hồ sơ
//! MISSION IDS     : Theo dữ liệu catalog, không vá riêng một nhiệm vụ
//! RAM ANCHORS     : WorldSnapshot, KTask, typed native requests
//! ĐIỀU KIỆN VÀO   : Snapshot đúng SHA/PID/map; capability đã xác minh
//! ĐIỀU KIỆN XONG  : Hậu điều kiện RAM của primitive/goal
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-09] B8: hợp nhất vòng tick, giữ fail-closed và đường dẫn tương thích.
//!
//! ============================================================================

use crate::action_driver::DeviceActionDriver;
use crate::guards::GuardPipeline;
use crate::plugins::{MainQuestPlugin, SideQuestPlugin, StepPlan, SumonQuestPlugin};
use crate::recovery::{
    DeathDecision, DeathRecoveryFlow, NetworkDecision, NetworkRecoveryFlow, OscillationDetector,
    StuckDecision, StuckWatchdog,
};
use crate::scheduler::{PriorityScheduler, ScheduleDecision};
use async_trait::async_trait;
use atfarm_contracts::{
    GameSessionContext, GameStateProvider, GuardKind, InstanceProfile, InstanceUtilityConfig,
    LogCategory, LogLevel, MissionExitReason, MissionRunnerHook, QuestAction, ScreenState,
    TaskRuntimeStatus, TaskStatusUpdate, UnknownIncident, WorldSnapshot, PROCESS_LOST_ERR_PREFIX,
};
use atfarm_diagnostics::{
    current_epoch_ms, DeviceLogHub, ForensicActionEntry, ForensicPackWriter, ForensicRingBuffer,
    ForensicStateEntry,
};
use atfarm_store::InstanceStore;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

/// Shared live per-device task runtime status hub + broadcast channel for Tauri `task:status-updated`.
#[derive(Clone)]
pub struct TaskStatusHub {
    inner: Arc<TaskStatusHubInner>,
}

struct TaskStatusHubInner {
    statuses: Mutex<HashMap<String, HashMap<String, TaskStatusUpdate>>>,
    event_tx: broadcast::Sender<TaskStatusUpdate>,
}

impl Default for TaskStatusHub {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskStatusHub {
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(512);
        Self {
            inner: Arc::new(TaskStatusHubInner {
                statuses: Mutex::new(HashMap::new()),
                event_tx,
            }),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TaskStatusUpdate> {
        self.inner.event_tx.subscribe()
    }

    pub fn set_status(
        &self,
        device_id: &str,
        task_id: &str,
        status: TaskRuntimeStatus,
        detail: Option<String>,
    ) {
        let update = TaskStatusUpdate {
            device_id: device_id.to_string(),
            task_id: task_id.to_string(),
            status,
            detail,
            updated_at_ms: current_epoch_ms(),
        };
        let changed = {
            let mut map = self.inner.statuses.lock().unwrap();
            let dev_map = map.entry(device_id.to_string()).or_default();
            let same = dev_map
                .get(task_id)
                .map(|prev| prev.status == update.status && prev.detail == update.detail)
                .unwrap_or(false);
            dev_map.insert(task_id.to_string(), update.clone());
            !same
        };
        if changed {
            let _ = self.inner.event_tx.send(update);
        }
    }

    pub fn get_device_statuses(&self, device_id: &str) -> Vec<TaskStatusUpdate> {
        let map = self.inner.statuses.lock().unwrap();
        let Some(dev_map) = map.get(device_id) else {
            return Vec::new();
        };
        let mut out: Vec<TaskStatusUpdate> = dev_map.values().cloned().collect();
        out.sort_by(|a, b| a.task_id.cmp(&b.task_id));
        out
    }

    pub fn mark_running_tasks_paused(&self, device_id: &str) {
        let to_pause: Vec<String> = {
            let map = self.inner.statuses.lock().unwrap();
            map.get(device_id)
                .map(|m| {
                    m.values()
                        .filter(|u| matches!(u.status, TaskRuntimeStatus::Running))
                        .map(|u| u.task_id.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        for task_id in to_pause {
            self.set_status(
                device_id,
                &task_id,
                TaskRuntimeStatus::Paused,
                Some("Người dùng tạm dừng".to_string()),
            );
        }
    }
}

pub type SnapshotObserver = Arc<dyn Fn(&str, &WorldSnapshot) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct QuestEngineConfig {
    pub tick_interval: Duration,
    pub max_ticks: Option<u64>,
    pub scale_backoff_ms_for_tests: bool,
}

impl Default for QuestEngineConfig {
    fn default() -> Self {
        Self {
            tick_interval: Duration::from_millis(500),
            max_ticks: None,
            scale_backoff_ms_for_tests: false,
        }
    }
}

#[derive(Debug, Clone)]
struct SimulatedUnknownTrigger {
    reason_code: String,
    detail: String,
}

/// SPEC_03 `QuestEngineMissionHook` implementing SPEC_02's `MissionRunnerHook`.
/// Runs the complete `Sense -> Recovery -> Guard -> Schedule -> Plan -> Act -> Verify` loop
/// with per-device config isolation, 4-level Stuck Watchdog, Oscillation Detector, and
/// 5-layer Fail-Closed Unknown State Escalation + Forensic Pack writer.
pub struct QuestEngineMissionHook {
    config: QuestEngineConfig,
    instance_store: InstanceStore,
    log_hub: DeviceLogHub,
    task_status_hub: TaskStatusHub,
    action_driver: Arc<dyn DeviceActionDriver>,
    forensic_writer: ForensicPackWriter,
    snapshot_observer: Option<SnapshotObserver>,
    simulated_unknowns: Mutex<HashMap<String, SimulatedUnknownTrigger>>,
    /// SPEC_21: Hàng đợi yêu cầu `Về bán đồ` thủ công theo từng `device_id` + epoch toàn cục `Về bán đồ (tất cả giả lập)`.
    manual_sell_requests: Mutex<HashSet<String>>,
    manual_sell_all_epoch: AtomicU64,
    active_sessions: Mutex<HashMap<String, usize>>,
    quest_store: Option<atfarm_store::SqliteStore>,
}

struct ActiveEngineSession<'a> {
    sessions: &'a Mutex<HashMap<String, usize>>,
    device_id: String,
}

impl Drop for ActiveEngineSession<'_> {
    fn drop(&mut self) {
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(count) = sessions.get_mut(&self.device_id) {
            *count -= 1;
            if *count == 0 { sessions.remove(&self.device_id); }
        }
    }
}

impl QuestEngineMissionHook {
    pub fn new(
        config: QuestEngineConfig,
        instance_store: InstanceStore,
        log_hub: DeviceLogHub,
        task_status_hub: TaskStatusHub,
        action_driver: Arc<dyn DeviceActionDriver>,
        forensic_writer: ForensicPackWriter,
        snapshot_observer: Option<SnapshotObserver>,
    ) -> Self {
        Self {
            config,
            instance_store,
            log_hub,
            task_status_hub,
            action_driver,
            forensic_writer,
            snapshot_observer,
            simulated_unknowns: Mutex::new(HashMap::new()),
            manual_sell_requests: Mutex::new(HashSet::new()),
            manual_sell_all_epoch: AtomicU64::new(0),
            active_sessions: Mutex::new(HashMap::new()),
            quest_store: None,
        }
    }

    pub fn with_quest_store(mut self, store: atfarm_store::SqliteStore) -> Self {
        self.quest_store = Some(store);
        self
    }

    /// SPEC_21: Kích hoạt `Về bán đồ` ngay lập tức cho 1 giả lập đang chạy.
    pub fn trigger_sell_bag(&self, device_id: &str) {
        self.manual_sell_requests
            .lock()
            .unwrap()
            .insert(device_id.to_string());
    }

    /// SPEC_21: Kích hoạt `Về bán đồ (tất cả giả lập)` cho mọi giả lập đang hoạt động.
    pub fn trigger_sell_bag_all(&self) -> u64 {
        self.manual_sell_all_epoch.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn take_manual_sell_request(&self, device_id: &str, seen_all_epoch: &mut u64) -> bool {
        let mut triggered = self
            .manual_sell_requests
            .lock()
            .unwrap()
            .remove(device_id);
        let cur_epoch = self.manual_sell_all_epoch.load(Ordering::SeqCst);
        if cur_epoch > *seen_all_epoch {
            *seen_all_epoch = cur_epoch;
            triggered = true;
        }
        triggered
    }

    pub fn task_status_hub(&self) -> &TaskStatusHub {
        &self.task_status_hub
    }

    pub fn forensic_writer(&self) -> &ForensicPackWriter {
        &self.forensic_writer
    }

    /// Injects a deterministic Unknown State trigger for E2E-14 verification on a live device.
    pub fn trigger_simulated_unknown(
        &self,
        device_id: &str,
        reason_code: impl Into<String>,
        detail: impl Into<String>,
    ) {
        self.simulated_unknowns.lock().unwrap().insert(
            device_id.to_string(),
            SimulatedUnknownTrigger {
                reason_code: reason_code.into(),
                detail: detail.into(),
            },
        );
    }

    fn take_simulated_unknown(&self, device_id: &str) -> Option<SimulatedUnknownTrigger> {
        self.simulated_unknowns.lock().unwrap().remove(device_id)
    }

    fn load_device_profile(&self, ctx: &GameSessionContext) -> InstanceProfile {
        self.instance_store
            .load_or_create(
                &ctx.app_id,
                &ctx.device_id,
                parse_ld_index(&ctx.device_id),
                &ctx.display_name,
                &[],
            )
            .map(|(p, _)| p)
            .unwrap_or_else(|_| InstanceProfile {
                schema_version: InstanceProfile::CURRENT_SCHEMA_VERSION,
                app_id: ctx.app_id.clone(),
                device_id: ctx.device_id.clone(),
                ld_index: parse_ld_index(&ctx.device_id),
                display_name: ctx.display_name.clone(),
                enabled: true,
                tasks: Vec::new(),
                extensions: serde_json::json!({}),
            })
    }

    fn save_checkpoint_note(&self, profile: &InstanceProfile, task_id: Option<&str>, note: &str) {
        let mut updated = profile.clone();
        if !updated.extensions.is_object() {
            updated.extensions = serde_json::json!({});
        }
        if let Some(obj) = updated.extensions.as_object_mut() {
            obj.insert(
                "last_checkpoint".to_string(),
                serde_json::json!({
                    "task_id": task_id,
                    "note": note,
                    "saved_at_ms": current_epoch_ms(),
                }),
            );
        }
        let _ = self.instance_store.save(&updated);
    }

    #[allow(clippy::too_many_arguments)]
    async fn write_forensic_incident(
        &self,
        ctx: &GameSessionContext,
        task_id: Option<&str>,
        step_label: Option<&str>,
        reason_code: &str,
        detail: &str,
        fingerprint: &str,
        snapshot: &WorldSnapshot,
        recent_actions: &VecDeque<ForensicActionEntry>,
        recent_states: &VecDeque<ForensicStateEntry>,
    ) {
        let now_ms = current_epoch_ms();
        let incident = UnknownIncident {
            incident_id: format!("unk-{}-{now_ms}", ctx.device_id),
            device_id: ctx.device_id.clone(),
            task_id: task_id.map(String::from),
            step_label: step_label.map(String::from),
            reason_code: reason_code.to_string(),
            detail: detail.to_string(),
            fingerprint: fingerprint.to_string(),
            created_at_ms: now_ms,
        };
        let ring = ForensicRingBuffer {
            recent_actions: recent_actions.iter().cloned().collect(),
            recent_states: recent_states.iter().cloned().collect(),
        };
        match self
            .forensic_writer
            .write_pack(&incident, snapshot, &ring, None)
        {
            Ok(meta) => {
                self.log_hub.emit(
                    Some(&ctx.device_id),
                    &ctx.display_name,
                    LogLevel::Error,
                    LogCategory::Session,
                    format!(
                        "[Unknown State] {reason_code}: {detail} — đã xuất Forensic Pack tại {} (0 click mù).",
                        meta.bundle_dir
                    ),
                );
            }
            Err(err) => {
                self.log_hub.emit(
                    Some(&ctx.device_id),
                    &ctx.display_name,
                    LogLevel::Error,
                    LogCategory::Session,
                    format!(
                        "[Unknown State] {reason_code}: {detail} (lỗi ghi Forensic Pack: {err})."
                    ),
                );
            }
        }
    }
}

#[async_trait]
impl MissionRunnerHook for QuestEngineMissionHook {
    fn is_running(&self, device_id: &str) -> bool {
        self.active_sessions.lock().unwrap().contains_key(device_id)
    }

    async fn run_in_game(
        &self,
        ctx: GameSessionContext,
        state_provider: Arc<dyn GameStateProvider>,
        cancel_token: CancellationToken,
    ) -> MissionExitReason {
        *self.active_sessions.lock().unwrap().entry(ctx.device_id.clone()).or_default() += 1;
        let _active_session = ActiveEngineSession { sessions: &self.active_sessions, device_id: ctx.device_id.clone() };
        let quest_session_key = uuid::Uuid::new_v4().to_string();
        let mut quest_workflows_registered = false;
        // Per-session isolated plugins & state machines (zero cross-device leakage!)
        let main_plugin = Arc::new(MainQuestPlugin::new());
        let sumon_plugin = Arc::new(SumonQuestPlugin::new());
        let side_plugin = Arc::new(SideQuestPlugin::new());
        let mut scheduler = PriorityScheduler::new();
        scheduler.register_plugin(main_plugin.clone());
        scheduler.register_plugin(sumon_plugin.clone());
        scheduler.register_plugin(side_plugin.clone());
        let catalog = match atfarm_task_registry::kht2::TaskCatalog::load_default() {
            Ok(catalog) => catalog,
            Err(error) => return MissionExitReason::NeedsAttention(format!("KB plugin không hợp lệ: {error}")),
        };
        for rule in catalog.tasks.into_iter().filter(|r| !r.native_plugin) {
            match crate::plugins::extensions::DataQuestPlugin::new(rule.id.clone(), rule) {
                Ok(plugin) => scheduler.register_plugin(Arc::new(plugin)),
                Err(error) => return MissionExitReason::NeedsAttention(error),
            }
        }
        let mut extensions = crate::plugins::extensions::ExtensionRegistry::default();
        extensions.register_utility(Arc::new(crate::plugins::extensions::FastPartyGuard));
        extensions.register_policy(Arc::new(crate::plugins::extensions::StrictCombatPolicy));

        let mut guards = GuardPipeline::new();
        let mut plugin_bootstrap =
            crate::missions::kht2::common::plugin_bootstrap::PluginBootstrapState::new();
        let mut death_flow = DeathRecoveryFlow::new();
        let mut net_flow = NetworkRecoveryFlow::new();
        let mut stuck_watchdog = StuckWatchdog::new();
        let mut osc_detector = OscillationDetector::default();
        let live_harvester =
            crate::missions::kht2::common::harvester::LiveKbHarvester::default_kht2();

        let mut recent_actions: VecDeque<ForensicActionEntry> = VecDeque::with_capacity(50);
        let mut recent_states: VecDeque<ForensicStateEntry> = VecDeque::with_capacity(20);
        let mut last_action: Option<QuestAction> = None;
        let mut active_task_id: Option<String> = None;
        let mut last_in_game_summary: Option<String> = None;
        let mut main_quest_forced_handoff = false;
        let mut main_combat_validation = crate::goals::main_quest::combat_validation::CombatValidationSession::default();
        let mut objective_tracker = crate::data_kb::objectives::ObjectiveTracker::default();
        let recovery = match &self.quest_store {
            Some(store) => match store.event_safety_checkpoint(&ctx.device_id) {
                Ok(checkpoint) => checkpoint.unwrap_or_default(),
                Err(error) => return MissionExitReason::NeedsAttention(
                    format!("EVENT_CHECKPOINT_LOAD_FAILED: {error}")),
            },
            None => Default::default(),
        };
        let mut event_safety = crate::auto_ai::event_safety::EventSafetySession::restore(recovery);
        let mut persisted_event_checkpoint = None;
        let mut last_event_checkpoint_state = None;
        let mut map_settler = crate::auto_ai::context::MapChangeSettler::default();
        let mut quest_identity: Vec<u32> = Vec::new();
        let mut ticks: u64 = 0;
        let mut prev_level: Option<u32> = None;
        let mut prev_stat_points: Option<u32> = None;
        let mut last_step_was_wait = false;
        let mut last_wait_reason: Option<String> = None;
        // SPEC_14: Khử spam log Level-Gate Handoff (chỉ ghi 1 lần duy nhất khi đổi trạng thái)
        // và theo dõi mốc sự kiện [Mục tiêu] / [Định tuyến] / [Trả NV] / [Nhận NV] + hạn mức nhặt rác tránh đói combat.
        let mut last_handoff_log: Option<(String, u32, String)> = None;
        let mut last_spotted_target_log: Option<(u32, String, u32)> = None;
        let mut last_route_milestone: Option<(u32, u32, bool)> = None;
        let mut last_active_mission_id: Option<u32> = None;
        let mut pending_loot_pickup: Option<(u32, String, i32, i32, u32)> = None;
        let mut last_levelup_sent_ms: u64 = 0;
        let mut close_dialog_attempts: u8 = 0;
        let mut last_close_dialog_id: Option<u32> = None;
        // SPEC_18 Fast Dialog Pipeline: track `(dialog_sig_hash, sent_at_ms, retries)` to avoid double-clicking
        // the same page within 1.2s while firing immediately (0 wait) on every new dialog page!
        let mut last_dialog_dispatch: Option<(u64, u64, u8)> = None;
        // SPEC_18 Post-Dialog Transition Hold: sau khi vừa chọn nút thoại (vd "Tiếp nhận nhiệm vụ sư môn mới"),
        // giữ `NativeInteractNearest` trên cùng bản đồ trong 900ms để chờ server mở trang xác nhận kế tiếp
        // (vd "Đồng ý nhận và đưa đến nơi làm nhiệm vụ") thay vì bấm tương tác đè mất trang dịch chuyển miễn phí!
        let mut last_dialog_select_at: Option<(u32, u64)> = None;
        let mut seen_manual_sell_all_epoch = self.manual_sell_all_epoch.load(Ordering::SeqCst);
        let mut last_zero_pct_warned_free: Option<u32> = None;
        crate::missions::kht2::sect_quest::sumon_daily::reset_sumon_device_state(&ctx.device_id);
        crate::plugins::side_quest::reset_side_device_state(&ctx.device_id);
        crate::missions::kht2::main_quest::reset_main_milestone_session_state(&ctx.device_id);
        let mut native_action_failures: HashMap<String, u8> = HashMap::new();
        let mut quest_monster_learner =
            crate::missions::kht2::common::quest_monster_learner::QuestMonsterLearner::default();
        let mut execution_audit = atfarm_contracts::game_state::QuestExecutionAudit::default();
        crate::missions::kht2::common::combat_and_loot::reset_combat_session(&ctx.device_id);
        crate::missions::kht2::common::world_navigator::reset_exact_npc_retry_session(&ctx.device_id);
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&ctx.device_id);
        state_provider.set_pinned_combat_target(None);

        self.log_hub.emit(
            Some(&ctx.device_id),
            &ctx.display_name,
            LogLevel::Info,
            LogCategory::Session,
            format!(
                "Động cơ nhiệm vụ SPEC_03 đã kích hoạt (PID: {} · Base: 0x{:x}).",
                ctx.pid, ctx.lib_base_va
            ),
        );

        loop {
            if cancel_token.is_cancelled() {
                let profile = self.load_device_profile(&ctx);
                self.task_status_hub
                    .mark_running_tasks_paused(&ctx.device_id);
                self.save_checkpoint_note(&profile, active_task_id.as_deref(), "paused_by_user");
                return MissionExitReason::CancelledByUser;
            }

            if let Some(limit) = self.config.max_ticks {
                if ticks >= limit {
                    return MissionExitReason::CancelledByUser;
                }
            }
            ticks += 1;

            // =================================================================
            // 1. SENSE: Read live WorldSnapshot from SPEC_02 provider
            // =================================================================
            let snap_res = tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    let profile = self.load_device_profile(&ctx);
                    self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                    self.save_checkpoint_note(&profile, active_task_id.as_deref(), "paused_by_user");
                    return MissionExitReason::CancelledByUser;
                }
                res = state_provider.read_snapshot() => res,
            };

            let mut snapshot = match snap_res {
                Ok(s) => s,
                Err(err) => {
                    if err.starts_with(PROCESS_LOST_ERR_PREFIX) || err.contains("ESRCH") {
                        return MissionExitReason::GameProcessLost;
                    }
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Warn,
                        LogCategory::Session,
                        format!("Cảnh báo đọc WorldSnapshot: {err}"),
                    );
                    if sleep_cancellable(self.config.tick_interval, &cancel_token).await {
                        self.task_status_hub
                            .mark_running_tasks_paused(&ctx.device_id);
                        return MissionExitReason::CancelledByUser;
                    }
                    continue;
                }
            };

            snapshot.device_id.clone_from(&ctx.device_id);
            if snapshot.integrity_ok && snapshot.sha256_verified && snapshot.screen == ScreenState::InGame {
                let (changed, settled) = map_settler.observe(&snapshot);
                let mut identity: Vec<_> = snapshot.active_missions.iter().map(|m| m.mission_id)
                    .chain(snapshot.pending_mission_progress.iter().copied()).collect();
                identity.sort_unstable();
                if identity != quest_identity {
                    crate::game_api::nav::reset_exact_npc_retry_session(&ctx.device_id);
                    last_dialog_dispatch = None;
                    last_dialog_select_at = None;
                    close_dialog_attempts = 0;
                    quest_identity = identity;
                }
                if changed {
                    crate::auto_ai::context::reset_world_context(&ctx.device_id);
                    state_provider.set_pinned_combat_target(None);
                    snapshot.locked_target_npc_id = None;
                    quest_monster_learner = Default::default();
                    pending_loot_pickup = None;
                    last_action = None;
                    native_action_failures.clear();
                    stuck_watchdog = StuckWatchdog::new();
                    osc_detector.clear();
                    last_spotted_target_log = None;
                    last_route_milestone = None;
                    last_dialog_dispatch = None;
                    last_dialog_select_at = None;
                    last_close_dialog_id = None;
                    close_dialog_attempts = 0;
                }
                if !snapshot.is_dead && !snapshot.is_revive_modal_open {
                    match settled {
                        crate::auto_ai::context::SettleState::Ready => {},
                        crate::auto_ai::context::SettleState::Waiting => {
                            if sleep_cancellable(Duration::from_millis(120), &cancel_token).await {
                                return MissionExitReason::CancelledByUser;
                            }
                            continue;
                        },
                        crate::auto_ai::context::SettleState::Unavailable => {
                            let detail = "MAP_CHANGE_UNSETTLED: scene/NPC pool chưa ổn định sau 3 tick";
                            self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                                "MAP_CHANGE_UNSETTLED", detail, "map-change-settler", &snapshot, &recent_actions, &recent_states).await;
                            return MissionExitReason::NeedsAttention(detail.into());
                        },
                    }
                }
            }
            snapshot.locked_target_npc_id =
                crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(&snapshot);
            if let Some(evidence) = quest_monster_learner.observe(
                &snapshot,
                matches!(last_action, Some(QuestAction::NativeAttackBurst { .. } | QuestAction::NativeBasicAttack)),
            ) {
                match crate::missions::kht2::common::quest_monster_learner::save_evidence(&evidence) {
                    Ok(()) if evidence.credited => {
                        execution_audit.verified_monster_events += 1;
                        snapshot.target_monster_name = Some(evidence.monster.name.clone());
                        let spawn_result = crate::missions::kht2::common::spawn_memory::record_kill_evidence(
                            evidence.monster.map_id, &evidence.monster.name,
                            evidence.mission_id, evidence.monster.pos_x, evidence.monster.pos_y,
                            evidence.at_ms,
                        );
                        if let Err(error) = spawn_result {
                            self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name, LogLevel::Error,
                                LogCategory::Session, format!("[Ghi chú NV] KB quái đã lưu; chưa lưu tọa độ: {error}"));
                        }
                        self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name, LogLevel::Info,
                            LogCategory::Session, format!(
                                "[Ghi chú NV] Đã xác thực #{} tại Map {} -> '{}' — đã lưu vào KB phát hành",
                                evidence.mission_id, evidence.monster.map_id, evidence.monster.name));
                    }
                    Ok(()) => {
                        self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name, LogLevel::Info,
                            LogCategory::Session, format!(
                                "[Ghi chú NV] Loại '{}' khỏi #{} sau 2 kill solo không cộng tiến độ.",
                                evidence.monster.name, evidence.mission_id));
                    }
                    Err(error) => {
                        self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name, LogLevel::Error,
                            LogCategory::Session, format!("[Ghi chú NV] Không lưu được bằng chứng: {error}"));
                    }
                }
            }
            snapshot.verified_quest_monster_count =
                crate::missions::kht2::common::quest_monster_learner::verified_count();
            snapshot.map_name = snapshot.map_id.and_then(atfarm_contracts::game_state::kht2_map_name);
            crate::missions::kht2::common::party_manager::register_atfarm_presence(
                &ctx.device_id, snapshot.role_name.as_deref(), snapshot.self_npc_id,
                snapshot.map_id, snapshot.captured_at_ms,
            );
            execution_audit.observed_ticks += 1;
            snapshot.execution_audit = Some(execution_audit.clone());
            let profile = self.load_device_profile(&ctx);
            let util = InstanceUtilityConfig::from_extensions(&profile.extensions);
            snapshot.main_quest = crate::goals::main_quest::execution::observe(&snapshot);
            if profile.tasks.iter().any(|task| task.task_id == "nv-chinhtuyen" && task.enabled) {
                main_combat_validation.observe(&mut snapshot, &profile);
            }
            objective_tracker.observe(&mut snapshot);
            event_safety.observe(&mut snapshot);
            if event_safety.checkpoint.pending {
                // Retire queued combat and its target before evaluating any other goal.
                crate::missions::kht2::common::combat_and_loot::reset_combat_session(&ctx.device_id);
                state_provider.set_pinned_combat_target(None);
                snapshot.locked_target_npc_id = None;
                pending_loot_pickup = None;
                last_action = None;
                osc_detector.clear();
            }
            if let Some(store) = self.quest_store.as_ref().filter(|_|
                persisted_event_checkpoint.as_ref() != Some(&event_safety.checkpoint)) {
                if let Err(error) = store.save_event_safety_checkpoint(
                    &ctx.device_id, snapshot.captured_at_ms, &event_safety.checkpoint)
                {
                    return MissionExitReason::NeedsAttention(format!("EVENT_CHECKPOINT_SAVE_FAILED: {error}"));
                }
                persisted_event_checkpoint = Some(event_safety.checkpoint.clone());
            }
            if profile.tasks.iter().any(|task| task.task_id == "nv-chinhtuyen" && task.enabled) {
                if let (Some(store), Some(state)) = (&self.quest_store, snapshot.main_quest.as_mut()) {
                    if !quest_workflows_registered {
                        for workflow in &crate::data_kb::main_workflows::WorkflowCatalog::global().workflows {
                            let result = serde_json::to_value(workflow).map_err(|e| e.to_string())
                                .and_then(|definition| store.register_quest_workflow(
                                    workflow.quest_id, workflow.version, &definition));
                            if let Err(error) = result {
                                return MissionExitReason::NeedsAttention(
                                    format!("QUEST_WORKFLOW_STORE_FAILED: {error}"));
                            }
                        }
                        quest_workflows_registered = true;
                    }
                    let result = store.record_quest_checkpoint(
                        &atfarm_store::quest_execution::QuestCheckpointInput {
                            device_id: &ctx.device_id, session_key: &quest_session_key,
                            character_key: None, level: snapshot.level, map_id: snapshot.map_id,
                            observation: state,
                            evidence_ref: "production_world_snapshot",
                        });
                    match result {
                        Ok(receipt) => state.checkpoint_saved_at_ms = Some(receipt.captured_at_ms),
                        Err(error) => return MissionExitReason::NeedsAttention(
                            format!("QUEST_CHECKPOINT_SAVE_FAILED: {error}")),
                    }
                }
            }
            if let Some(ref observer) = self.snapshot_observer {
                observer(&ctx.device_id, &snapshot);
            }
            live_harvester.observe_snapshot(&snapshot);

            // RAM post-verification logging for Zero-UI Level-Up & Stat Allocation
            if let (Some(old_lv), Some(new_lv)) = (prev_level, snapshot.level) {
                if new_lv > old_lv {
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Info,
                        LogCategory::Session,
                        crate::missions::kht2::common::stat_levelup::format_zero_ui_levelup_log(
                            new_lv,
                        ),
                    );
                }
            }
            if let (Some(old_sp), Some(new_sp)) = (prev_stat_points, snapshot.stat_points_free) {
                if new_sp < old_sp {
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Info,
                        LogCategory::Session,
                        format!(
                            "Đã cộng {} điểm tiềm năng tự động (Zero-UI): còn {} điểm dư",
                            old_sp - new_sp,
                            new_sp
                        ),
                    );
                }
            }
            if snapshot.level.is_some() {
                prev_level = snapshot.level;
            }
            if snapshot.stat_points_free.is_some() {
                prev_stat_points = snapshot.stat_points_free;
            }

            let now_ms = if snapshot.captured_at_ms > 0 {
                snapshot.captured_at_ms
            } else {
                current_epoch_ms()
            };
            // Track state fingerprint & check simulated Unknown trigger (E2E-14).
            // Continuous RAM actions intentionally repeat while world state converges. They have
            // dedicated movement/combat/loot watchdogs, so feeding them to the UI-loop detector
            // would turn normal portal walking, attack bursts, or pickup retries into false
            // `NEEDS_ATTENTION` incidents before their own timeout can fire.
            let skip_oscillation =
                should_skip_oscillation(&snapshot, last_action.as_ref(), last_step_was_wait);
            let (fingerprint, osc_event) = if skip_oscillation {
                osc_detector.clear();
                (
                    crate::recovery::compute_state_fingerprint(&snapshot, last_action.as_ref()),
                    None,
                )
            } else {
                osc_detector.observe(&snapshot, last_action.as_ref())
            };
            push_bounded(
                &mut recent_states,
                20,
                ForensicStateEntry {
                    timestamp_ms: now_ms,
                    fingerprint: fingerprint.clone(),
                    screen: format!("{:?}", snapshot.screen),
                    map_id: snapshot.map_id,
                    level: snapshot.level,
                    active_dialog_id: snapshot.active_dialog_id,
                },
            );

            if let Some(sim) = self.take_simulated_unknown(&ctx.device_id) {
                let target_task = active_task_id
                    .clone()
                    .or_else(|| profile.first_runnable_task_id())
                    .unwrap_or_else(|| "nv-chinhtuyen".to_string());
                self.task_status_hub.set_status(
                    &ctx.device_id,
                    &target_task,
                    TaskRuntimeStatus::NeedsAttention,
                    Some(sim.detail.clone()),
                );
                self.write_forensic_incident(
                    &ctx,
                    Some(&target_task),
                    Some("simulated_unknown_trigger"),
                    &sim.reason_code,
                    &sim.detail,
                    &fingerprint,
                    &snapshot,
                    &recent_actions,
                    &recent_states,
                )
                .await;
                return MissionExitReason::NeedsAttention(format!(
                    "Unknown State ({}): {}",
                    sim.reason_code, sim.detail
                ));
            }

            // =================================================================
            // 1b. Session health: Network modals / Mid-session kick / Unknown Screen
            // =================================================================
            if matches!(
                snapshot.screen,
                ScreenState::DisconnectedModal
                    | ScreenState::DuplicateLoginModal
                    | ScreenState::MaintenanceModal
                    | ScreenState::Login
                    | ScreenState::SelectServer
                    | ScreenState::SelectRole
            ) {
                let (net_dec, _ev) = net_flow.handle_screen(&ctx.device_id, &snapshot.screen);
                match net_dec {
                    NetworkDecision::Healthy => {}
                    NetworkDecision::StopDuplicateLogin { reason } => {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Error,
                            LogCategory::Session,
                            &reason,
                        );
                        if let Some(ref tid) = active_task_id {
                            self.task_status_hub.set_status(
                                &ctx.device_id,
                                tid,
                                TaskRuntimeStatus::NeedsAttention,
                                Some(reason.clone()),
                            );
                        }
                        return MissionExitReason::NeedsAttention(reason);
                    }
                    NetworkDecision::WaitMaintenance { wait_secs } => {
                        let wait_ms = if self.config.scale_backoff_ms_for_tests {
                            20
                        } else {
                            wait_secs * 1000
                        };
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Warn,
                            LogCategory::Session,
                            format!("Server bảo trì — tạm chờ {wait_secs}s."),
                        );
                        if sleep_cancellable(Duration::from_millis(wait_ms), &cancel_token).await {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                    NetworkDecision::RetryInGameAfterBackoff { attempt, wait_ms } => {
                        let actual_wait = if self.config.scale_backoff_ms_for_tests {
                            10
                        } else {
                            wait_ms
                        };
                        let retry_limit = util.disconnect_retry_limit.max(1);
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Warn,
                            LogCategory::Session,
                            format!(
                                "[Kết nối] Mất kết nối / đăng nhập lại thất bại lần {attempt}/{retry_limit} — đợi backoff {wait_ms}ms rồi thử kết nối lại..."
                            ),
                        );
                        if util.auto_restart_on_disconnect && attempt >= u32::from(retry_limit) {
                            return MissionExitReason::ColdRestartRequired {
                                reason: format!("Mất kết nối liên tiếp {attempt}/{retry_limit} lần"),
                                failures: attempt.min(u32::from(u8::MAX)) as u8,
                            };
                        }
                        if sleep_cancellable(Duration::from_millis(actual_wait), &cancel_token)
                            .await
                        {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        if snapshot.active_dialog_id
                            == Some(atfarm_contracts::DIALOG_ID_INFO_CONFIRM)
                        {
                            let _ = self
                                .action_driver
                                .execute_checked_action(&ctx.adb_serial, &snapshot,
                                    &QuestAction::SelectDialogOption {
                                        dialog_id: atfarm_contracts::DIALOG_ID_INFO_CONFIRM,
                                        option_index: 0,
                                    },
                                )
                                .await;
                        }
                        continue;
                    }
                    NetworkDecision::TriggerRelogin {
                        attempt,
                        wait_ms,
                        reason,
                    } => {
                        let actual_wait = if self.config.scale_backoff_ms_for_tests {
                            10
                        } else {
                            wait_ms
                        };
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Warn,
                            LogCategory::Session,
                            format!(
                                "Rớt phiên giữa chừng (lần {attempt}/2) — đợi backoff {wait_ms}ms rồi chạy lại AuthFlow khôi phục KTask..."
                            ),
                        );
                        if sleep_cancellable(Duration::from_millis(actual_wait), &cancel_token)
                            .await
                        {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        return MissionExitReason::ReloginRequired { reason };
                    }
                    NetworkDecision::TriggerProcessRestart { attempt, wait_ms } => {
                        let retry_limit = util.disconnect_retry_limit.max(1);
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Warn,
                            LogCategory::Session,
                            format!(
                                "[Kết nối] Mất kết nối / đăng nhập lại thất bại lần {attempt}/{retry_limit}"
                            ),
                        );
                        if util.auto_restart_on_disconnect && attempt >= u32::from(retry_limit) {
                            return MissionExitReason::ColdRestartRequired {
                                reason: format!("Mất kết nối liên tiếp {attempt}/{retry_limit} lần"),
                                failures: attempt.min(u32::from(u8::MAX)) as u8,
                            };
                        }
                        let actual_wait = if self.config.scale_backoff_ms_for_tests {
                            10
                        } else {
                            wait_ms
                        };
                        if sleep_cancellable(Duration::from_millis(actual_wait), &cancel_token)
                            .await
                        {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        return MissionExitReason::ReloginRequired {
                            reason: format!("Mất kết nối liên tiếp {attempt} lần"),
                        };
                    }
                    NetworkDecision::StopNeedsAttention { reason } => {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Error,
                            LogCategory::Session,
                            &reason,
                        );
                        return MissionExitReason::NeedsAttention(reason);
                    }
                }
            } else if snapshot.screen == ScreenState::InGame {
                net_flow.reset();
            } else {
                net_flow.reset_disconnects();
            }

            if let ScreenState::Unknown { ref signature } = snapshot.screen {
                let detail = format!("Màn hình lạ không có trong catalog: {signature}");
                if let Some(ref tid) = active_task_id {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        tid,
                        TaskRuntimeStatus::NeedsAttention,
                        Some(detail.clone()),
                    );
                }
                self.write_forensic_incident(
                    &ctx,
                    active_task_id.as_deref(),
                    Some("unknown_screen"),
                    "UNKNOWN_SCREEN",
                    &detail,
                    &fingerprint,
                    &snapshot,
                    &recent_actions,
                    &recent_states,
                )
                .await;
                return MissionExitReason::NeedsAttention(detail);
            }

            if let Some(ref modal_sig) = snapshot.unknown_modal_signature {
                let detail = format!("Phát hiện hộp thoại/modal lạ (Fail-Closed): {modal_sig}");
                if let Some(ref tid) = active_task_id {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        tid,
                        TaskRuntimeStatus::NeedsAttention,
                        Some(detail.clone()),
                    );
                }
                self.write_forensic_incident(
                    &ctx,
                    active_task_id.as_deref(),
                    Some("unknown_modal"),
                    "UNKNOWN_MODAL",
                    &detail,
                    &fingerprint,
                    &snapshot,
                    &recent_actions,
                    &recent_states,
                )
                .await;
                return MissionExitReason::NeedsAttention(detail);
            }

            // Live monitoring grace when game is still in Splash/Loading (real LDPlayer-1 attach)
            if snapshot.screen != ScreenState::InGame {
                // Keep UI task statuses synchronized while attached and waiting for InGame
                let mut first_set = false;
                for t in &profile.tasks {
                    if t.enabled && t.status != "DONE" && !first_set {
                        first_set = true;
                        active_task_id = Some(t.task_id.clone());
                        self.task_status_hub.set_status(
                            &ctx.device_id,
                            &t.task_id,
                            TaskRuntimeStatus::Running,
                            Some("Đang theo dõi phiên game".to_string()),
                        );
                    }
                }
                if sleep_cancellable(self.config.tick_interval, &cancel_token).await {
                    self.task_status_hub
                        .mark_running_tasks_paused(&ctx.device_id);
                    self.save_checkpoint_note(
                        &profile,
                        active_task_id.as_deref(),
                        "paused_by_user",
                    );
                    return MissionExitReason::CancelledByUser;
                }
                continue;
            }

            // Event recovery precedes quest execution and PK enforcement. Death
            // and session recovery retain priority; every action still uses the shared gate.
            if !snapshot.is_dead && !snapshot.is_revive_modal_open && snapshot.hp != Some(0) {
                if let Some(plan) = event_safety.plan(&snapshot, &util) {
                    let detail = snapshot.quest_safety.as_ref().map(|s| s.reason.clone()).unwrap_or_default();
                    for task in profile.tasks.iter().filter(|task| task.enabled && task.status != "DONE") {
                        self.task_status_hub.set_status(&ctx.device_id, &task.task_id,
                            TaskRuntimeStatus::Paused, Some(detail.clone()));
                    }
                    let state = snapshot.quest_safety.as_ref().map(|s| s.state.clone());
                    if state != last_event_checkpoint_state {
                        self.save_checkpoint_note(&profile, active_task_id.as_deref(), "event_safety_reconcile");
                        last_event_checkpoint_state = state;
                    }
                    match plan {
                        StepPlan::Execute(action) => {
                            let result = tokio::select! {
                                biased;
                                _ = cancel_token.cancelled() => return MissionExitReason::CancelledByUser,
                                result = self.action_driver.execute_checked_action(
                                    &ctx.adb_serial, &snapshot, &action) => result,
                            };
                            crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &action, result.is_ok());
                            if let Err(error) = result {
                                return MissionExitReason::NeedsAttention(format!("EVENT_RECOVERY_ACTION_FAILED: {error}"));
                            }
                            record_action(&mut recent_actions, &mut last_action,
                                now_ms, active_task_id.as_deref(), action);
                        }
                        StepPlan::EscalateUnknown { reason_code, detail } => {
                            self.write_forensic_incident(&ctx, active_task_id.as_deref(),
                                None, &reason_code, &detail, &fingerprint, &snapshot,
                                &recent_actions, &recent_states).await;
                            return MissionExitReason::NeedsAttention(format!("{reason_code}: {detail}"));
                        }
                        StepPlan::WaitObserving { .. } => {}
                        other => return MissionExitReason::NeedsAttention(
                            format!("EVENT_RECOVERY_PLAN_UNSUPPORTED: {other:?}")),
                    }
                    if sleep_cancellable(self.config.tick_interval.min(Duration::from_millis(200)),
                        &cancel_token).await { return MissionExitReason::CancelledByUser; }
                    continue;
                }
            }

            // Unknown quest prerequisites are a session safety gate, before UI preparation.
            if profile.tasks.iter().any(|task| task.task_id == "nv-chinhtuyen"
                && task.enabled && task.status != "DONE")
            {
                if profile.extensions.get("main_quest")
                    .and_then(|value| value.get("combat_validation"))
                    .is_some_and(|value| !value.is_null())
                    && snapshot.main_quest.is_none()
                {
                    let detail = "Validation task no longer active or mapped; reconcile before any further action";
                    self.write_forensic_incident(
                        &ctx, Some("nv-chinhtuyen"), Some("reconcile_validation"),
                        "QUEST_VALIDATION_RECONCILE", detail, &fingerprint, &snapshot,
                        &recent_actions, &recent_states,
                    ).await;
                    return MissionExitReason::NeedsAttention(detail.into());
                }
                if let Some(state) = &snapshot.main_quest {
                    if let Some(code) = &state.reason_code {
                        self.task_status_hub.set_status(
                            &ctx.device_id, "nv-chinhtuyen",
                            TaskRuntimeStatus::NeedsAttention, Some(state.detail.clone()),
                        );
                        self.write_forensic_incident(
                            &ctx, Some("nv-chinhtuyen"), Some("reconcile_objectives"),
                            code, &state.detail, &fingerprint, &snapshot,
                            &recent_actions, &recent_states,
                        ).await;
                        return MissionExitReason::NeedsAttention(state.detail.clone());
                    }
                }
            }

            // Emit compact InGame character summary log on change
            if let Some(summary) = snapshot.format_in_game_summary() {
                if last_in_game_summary.as_deref() != Some(summary.as_str()) {
                    last_in_game_summary = Some(summary.clone());
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Info,
                        LogCategory::Session,
                        summary,
                    );
                }
            }

            // Check State Oscillation before issuing new actions
            if let Some(osc_ev) = osc_event {
                let detail = format!("Phát hiện lặp trạng thái vô hạn ({osc_ev:?})");
                if let Some(ref tid) = active_task_id {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        tid,
                        TaskRuntimeStatus::NeedsAttention,
                        Some(detail.clone()),
                    );
                }
                self.write_forensic_incident(
                    &ctx,
                    active_task_id.as_deref(),
                    Some("state_oscillation"),
                    "STATE_OSCILLATION",
                    &detail,
                    &fingerprint,
                    &snapshot,
                    &recent_actions,
                    &recent_states,
                )
                .await;
                return MissionExitReason::NeedsAttention(detail);
            }

            // =================================================================
            // 2. SYNC ACTIVE TASK STATUS + GUARD PIPELINE (G0..G10) + DeathRecoveryFlow
            // =================================================================
            {
                let preview = scheduler.schedule(&snapshot, &profile);
                if let ScheduleDecision::RunTask { ref task_id, .. } = preview.decision {
                    active_task_id = Some(task_id.clone());
                }
                for t in &profile.tasks {
                    if !t.enabled {
                        let prev_running = self
                            .task_status_hub
                            .get_device_statuses(&ctx.device_id)
                            .into_iter()
                            .any(|u| {
                                u.task_id == t.task_id
                                    && matches!(u.status, TaskRuntimeStatus::Running)
                            });
                        if prev_running {
                            self.task_status_hub.set_status(
                                &ctx.device_id,
                                &t.task_id,
                                TaskRuntimeStatus::NotStarted,
                                None,
                            );
                        }
                    }
                }
                for st in &preview.probed_statuses {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        &st.task_id,
                        st.status.clone(),
                        st.detail.clone(),
                    );
                }
            }

            if !snapshot.is_dead && !snapshot.is_revive_modal_open && snapshot.hp != Some(0) {
                death_flow.on_alive();
                crate::missions::kht2::sect_quest::sumon_daily::on_sumon_alive(&ctx.device_id);
                crate::plugins::side_quest::on_side_alive(&ctx.device_id);
            }

            if self.take_manual_sell_request(&ctx.device_id, &mut seen_manual_sell_all_epoch) {
                guards.request_manual_sell();
                self.log_hub.emit(
                    Some(&ctx.device_id),
                    &ctx.display_name,
                    LogLevel::Info,
                    LogCategory::Session,
                    "[Bán đồ] Đã nhận lệnh Về bán đồ thủ công — ưu tiên về tiệm bán đồ & tự sắp xếp hành trang."
                        .to_string(),
                );
            }

            let guard_trigger = guards.evaluate(&snapshot, &util, active_task_id.as_deref(), now_ms);
            if guard_trigger.as_ref().is_some_and(|trigger| trigger.kind == GuardKind::G0OverlayDismissal) {
                crate::missions::kht2::common::combat_and_loot::pause_combat_watchdog_for_guard(&snapshot, 350);
            }
            if let Some((code, detail)) = guards.take_pending_incident() {
                self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                    &code, &detail, &fingerprint, &snapshot, &recent_actions, &recent_states).await;
                return MissionExitReason::NeedsAttention(detail);
            }
            if let Some(trigger) = guard_trigger {
                if trigger.kind == GuardKind::G0Death {
                    let cur_task = active_task_id.as_deref().unwrap_or("nv-chinhtuyen");
                    // SPEC_13: Sư Môn death limit policy (`death_limit_enabled`, `death_limit_count`, `cancel_quest` / `stop_task`)
                    if cur_task == "nv-sumon" {
                        let sumon_cfg =
                            atfarm_contracts::SumonQuestConfig::from_extensions(&profile.extensions);
                        let active_sumon_mid = snapshot
                            .active_missions
                            .iter()
                            .find(|m| {
                                crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(
                                    m.mission_id,
                                )
                            })
                            .map(|m| m.mission_id);
                        let outcome =
                            crate::missions::kht2::sect_quest::sumon_daily::record_sumon_death(
                                &ctx.device_id,
                                active_sumon_mid,
                                &sumon_cfg,
                            );
                        match outcome {
                            crate::missions::kht2::sect_quest::sumon_daily::SumonDeathOutcome::TriggerCancelAndReaccept {
                                deaths,
                                limit,
                            } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "Sư Môn chết đủ {deaths}/{limit} lần — hồi sinh về thành và tự động về Sư phụ hủy nhiệm vụ, nhận nhiệm vụ mới."
                                    ),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-sumon"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                            crate::missions::kht2::sect_quest::sumon_daily::SumonDeathOutcome::StopSumonTask {
                                deaths,
                                limit,
                            } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "Sư Môn chết đủ {deaths}/{limit} lần — hồi sinh về thành và dừng chức năng [NV] Sư Môn theo cài đặt."
                                    ),
                                );
                                self.task_status_hub.set_status(
                                    &ctx.device_id,
                                    "nv-sumon",
                                    TaskRuntimeStatus::Stopped,
                                    Some(format!(
                                        "Dừng chức năng Sư Môn sau {deaths}/{limit} lần chết (0 hủy NV)"
                                    )),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-sumon"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                            crate::missions::kht2::sect_quest::sumon_daily::SumonDeathOutcome::ContinueRespawn {
                                deaths,
                                limit,
                            } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "Sư Môn bị hạ (lần {deaths}/{limit}) — hồi sinh về thành."
                                    ),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-sumon"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                        }
                    }
                    // SPEC_21: `[NV] Nhiệm vụ phụ` Stop-First Policy (`death_limit_action = "stop_task"` mặc định)
                    if cur_task == "nv-phu" {
                        let side_cfg =
                            atfarm_contracts::SideQuestConfig::from_extensions(&profile.extensions);
                        let active_side_mid = snapshot
                            .active_missions
                            .iter()
                            .find(|m| crate::plugins::SideQuestPlugin::is_side_mission_id(m.mission_id))
                            .map(|m| m.mission_id);
                        match crate::plugins::side_quest::record_side_death(
                            &ctx.device_id,
                            active_side_mid,
                            &side_cfg,
                        ) {
                            crate::plugins::side_quest::SideDeathOutcome::StopSideTask {
                                deaths,
                                limit,
                            } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "NV Phụ chết đủ {deaths}/{limit} lần — hồi sinh về thành và Dừng chức năng [NV] Nhiệm vụ phụ (ưu tiên dừng, không tự hủy)."
                                    ),
                                );
                                self.task_status_hub.set_status(
                                    &ctx.device_id,
                                    "nv-phu",
                                    TaskRuntimeStatus::Stopped,
                                    Some(format!(
                                        "Dừng chức năng NV Phụ sau {deaths}/{limit} lần chết"
                                    )),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-phu"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                            crate::plugins::side_quest::SideDeathOutcome::SkipSideQuestTooHard {
                                mission_id,
                                deaths,
                                limit,
                            } => {
                                side_plugin.mark_mission_skipped(mission_id);
                                self.task_status_hub.set_status(
                                    &ctx.device_id,
                                    "nv-phu",
                                    TaskRuntimeStatus::SkippedTooHard,
                                    Some(format!(
                                        "Bỏ qua NV phụ #{mission_id} sau {deaths}/{limit} lần chết"
                                    )),
                                );
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "NV Phụ #{mission_id} chết đủ {deaths}/{limit} lần — bỏ qua chuyển sang NV phụ kế tiếp theo cài đặt."
                                    ),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-phu"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                            crate::plugins::side_quest::SideDeathOutcome::ContinueRespawn {
                                deaths,
                                limit,
                            } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Warn,
                                    LogCategory::Session,
                                    format!(
                                        "NV Phụ bị hạ (lần {deaths}/{limit}) — hồi sinh về thành."
                                    ),
                                );
                                death_flow.on_alive();
                                let act = QuestAction::RespawnInTown;
                                let _ = self
                                    .action_driver
                                    .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                    .await;
                                record_action(
                                    &mut recent_actions,
                                    &mut last_action,
                                    now_ms,
                                    Some("nv-phu"),
                                    act,
                                );
                                if sleep_cancellable(self.config.tick_interval, &cancel_token).await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                        }
                    }
                    let has_safe_exp = profile
                        .tasks
                        .iter()
                        .any(|t| t.enabled && t.status != "DONE" && t.task_id == "nv-phu");
                    let (death_dec, _) =
                        death_flow.handle_death(&snapshot, cur_task, has_safe_exp, &util, now_ms);
                    match death_dec {
                        DeathDecision::WaitReviveInPlace { wait_ms } => {
                            let actual = if self.config.scale_backoff_ms_for_tests {
                                10
                            } else {
                                wait_ms
                            };
                            if sleep_cancellable(Duration::from_millis(actual), &cancel_token).await
                            {
                                self.task_status_hub
                                    .mark_running_tasks_paused(&ctx.device_id);
                                return MissionExitReason::CancelledByUser;
                            }
                            continue;
                        }
                        DeathDecision::RespawnInTown { death_count_10m } => {
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                format!(
                                    "Nhân vật chết (lần {death_count_10m}/3 trong 10 phút) — hồi sinh về thành."
                                ),
                            );
                            let act = QuestAction::RespawnInTown;
                            let _ = self
                                .action_driver
                                .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                .await;
                            record_action(
                                &mut recent_actions,
                                &mut last_action,
                                now_ms,
                                active_task_id.as_deref(),
                                act,
                            );
                            if sleep_cancellable(self.config.tick_interval, &cancel_token).await {
                                self.task_status_hub
                                    .mark_running_tasks_paused(&ctx.device_id);
                                return MissionExitReason::CancelledByUser;
                            }
                            continue;
                        }
                        DeathDecision::SkipSideQuestTooHard {
                            mission_id,
                            death_count_10m,
                        } => {
                            side_plugin.mark_mission_skipped(mission_id);
                            self.task_status_hub.set_status(
                                &ctx.device_id,
                                "nv-phu",
                                TaskRuntimeStatus::SkippedTooHard,
                                Some(format!(
                                    "Bỏ qua NV phụ #{mission_id} do chết {death_count_10m} lần"
                                )),
                            );
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                format!(
                                    "Anti-Death-Loop: bỏ qua NV phụ #{mission_id} (chết {death_count_10m} lần/10p) và chuyển sang NV phụ kế tiếp."
                                ),
                            );
                            let act = QuestAction::RespawnInTown;
                            let _ = self
                                .action_driver
                                .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                .await;
                            record_action(
                                &mut recent_actions,
                                &mut last_action,
                                now_ms,
                                Some("nv-phu"),
                                act,
                            );
                            continue;
                        }
                        DeathDecision::HandoffMainQuestToExpProvider { death_count_10m } => {
                            main_quest_forced_handoff = true;
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                format!(
                                    "Anti-Death-Loop: Chính tuyến chết {death_count_10m} lần/10p — tạm nhường sang nhiệm vụ cày cấp an toàn."
                                ),
                            );
                            let act = QuestAction::RespawnInTown;
                            let _ = self
                                .action_driver
                                .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                                .await;
                            record_action(
                                &mut recent_actions,
                                &mut last_action,
                                now_ms,
                                Some("nv-chinhtuyen"),
                                act,
                            );
                            continue;
                        }
                        DeathDecision::StopNeedsAttention {
                            reason,
                            death_count_10m,
                        } => {
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Error,
                                LogCategory::Session,
                                format!("{reason} ({death_count_10m} lần/10 phút) — dừng an toàn."),
                            );
                            if let Some(ref tid) = active_task_id {
                                self.task_status_hub.set_status(
                                    &ctx.device_id,
                                    tid,
                                    TaskRuntimeStatus::NeedsAttention,
                                    Some(reason.clone()),
                                );
                            }
                            return MissionExitReason::NeedsAttention(reason);
                        }
                    }
                } else if let Some(guard_act) = trigger.action {
                    let level = if trigger.kind == GuardKind::G3AutoBuyPotions
                        && (trigger.reason.contains("Không đủ tiền")
                            || trigger.reason.contains("Watchdog")
                            || trigger.reason.contains("không thay đổi"))
                    {
                        LogLevel::Warn
                    } else {
                        LogLevel::Info
                    };
                    if !trigger.reason.is_empty() { self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        level,
                        LogCategory::Session,
                        trigger.reason,
                    ); }
                    let result = self
                        .action_driver
                        .execute_checked_action(&ctx.adb_serial, &snapshot, &guard_act)
                        .await;
                    crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &guard_act, result.is_ok());
                    if let Err(error) = result {
                        if is_unknown_dialog_rejection(&error) {
                            self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                                "DIALOG_NOT_WHITELISTED", &error, &fingerprint, &snapshot,
                                &recent_actions, &recent_states).await;
                            return MissionExitReason::NeedsAttention(error);
                        }
                        let attempts = native_action_failures.entry(format!("{guard_act:?}"))
                            .and_modify(|count| *count = count.saturating_add(1)).or_insert(1);
                        let detail = format!("Guard {:?} thất bại (lần {attempts}/3): {error}", trigger.kind);
                        self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                            LogLevel::Warn, LogCategory::Session, detail.clone());
                        if *attempts >= 3 {
                            if trigger.kind == GuardKind::G3AutoBuyPotions {
                                guards.block_potion_supply(&snapshot,now_ms);
                                self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                                    LogLevel::Warn, LogCategory::Session,
                                    "G7PotionSupply: 3 lỗi dispatch liên tiếp; cooldown 180s, trả quyền cho nhiệm vụ.");
                                native_action_failures.remove(&format!("{guard_act:?}"));
                                continue;
                            }
                            self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                                "GUARD_DISPATCH_FAILED", &detail, &fingerprint, &snapshot,
                                &recent_actions, &recent_states).await;
                            return MissionExitReason::NeedsAttention(detail);
                        }
                    } else {
                        native_action_failures.remove(&format!("{guard_act:?}"));
                        last_wait_reason = None;
                    }
                    let guard_sleep =
                        action_pacing_duration(&guard_act, self.config.tick_interval);
                    if matches!(
                        trigger.kind,
                        GuardKind::G1EmergencyPotion
                            | GuardKind::G2Meditate
                            | GuardKind::G0OverlayDismissal
                    ) {
                        crate::missions::kht2::common::combat_and_loot::pause_combat_watchdog_for_guard(
                            &snapshot,
                            guard_sleep.as_millis() as u64 + 350,
                        );
                    }
                    record_action(
                        &mut recent_actions,
                        &mut last_action,
                        now_ms,
                        active_task_id.as_deref(),
                        guard_act,
                    );
                    if sleep_cancellable(guard_sleep, &cancel_token).await {
                        self.task_status_hub
                            .mark_running_tasks_paused(&ctx.device_id);
                        return MissionExitReason::CancelledByUser;
                    }
                    continue;
                } else {
                    if !trigger.reason.is_empty()
                        && last_wait_reason.as_deref() != Some(trigger.reason.as_str())
                    {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            if trigger.reason.contains("Không đủ tiền") { LogLevel::Warn } else { LogLevel::Info },
                            LogCategory::Session,
                            trigger.reason.clone(),
                        );
                        last_wait_reason = Some(trigger.reason);
                    }
                    last_step_was_wait = true;
                    if sleep_cancellable(
                        Duration::from_millis(200).min(self.config.tick_interval),
                        &cancel_token,
                    )
                    .await
                    {
                        self.task_status_hub
                            .mark_running_tasks_paused(&ctx.device_id);
                        return MissionExitReason::CancelledByUser;
                    }
                    continue;
                }
            }

            // =================================================================
            // Tier 3/4: finish the session's locked target and post-kill window before maintenance/party.
            // =================================================================
            if let Some(plan) = crate::missions::kht2::common::combat_and_loot::plan_owned_combat_tick(&snapshot, &util) {
                state_provider.set_pinned_combat_target(
                    crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(&snapshot));
                let delay = match plan {
                    StepPlan::Execute(mut action) => {
                        action = prepare_planned_action(&snapshot, action);
                        if let QuestAction::NativePickupObj { obj_id, .. } | QuestAction::NativePickupBurst { obj_id, .. } = action {
                            if let Some(item) = snapshot.ground_items.iter().find(|item| item.obj_id == obj_id) {
                                let before = snapshot.bag_items.iter().filter(|item| item.place == 2).map(|item| item.count.max(1)).sum();
                                pending_loot_pickup = Some((item.obj_id, item.name.clone(), item.pos_x, item.pos_y, before));
                            }
                        }
                        let result = tokio::select! {
                            biased;
                            _ = cancel_token.cancelled() => {
                                self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                                return MissionExitReason::CancelledByUser;
                            }
                            result = self.action_driver.execute_checked_action(&ctx.adb_serial, &snapshot, &action) => result,
                        };
                        crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &action, result.is_ok());
                        if let Err(error) = result {
                            if is_combat_identity_rejection(&error) {
                                let rejected = crate::missions::kht2::common::combat_and_loot::invalidate_rejected_target(&snapshot);
                                state_provider.set_pinned_combat_target(None);
                                if rejected >= 3 {
                                    let detail = format!("Cùng danh tính mục tiêu bị native từ chối 3 lần trong 10s: {error}");
                                    self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                                        "COMBAT_IDENTITY_UNSTABLE", &detail, &fingerprint, &snapshot,
                                        &recent_actions, &recent_states).await;
                                    return MissionExitReason::NeedsAttention(detail);
                                }
                                native_action_failures.remove(&format!("{action:?}"));
                                self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                                    LogLevel::Info, LogCategory::Session,
                                    "Mục tiêu đã đổi trong lúc gửi lệnh; giải khóa và quét lại RAM.");
                            } else {
                            let attempts = native_action_failures.entry(format!("{action:?}"))
                                .and_modify(|count| *count = count.saturating_add(1)).or_insert(1);
                            let detail = format!("Combat dispatch thất bại (lần {attempts}/3): {error}");
                            self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                                LogLevel::Warn, LogCategory::Session, detail.clone());
                            if *attempts >= 3 {
                                if let Some(task_id) = active_task_id.as_deref() {
                                    self.task_status_hub.set_status(&ctx.device_id, task_id,
                                        TaskRuntimeStatus::NeedsAttention, Some(detail.clone()));
                                }
                                self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                                    "COMBAT_DISPATCH_FAILED", &detail, &fingerprint, &snapshot,
                                    &recent_actions, &recent_states).await;
                                return MissionExitReason::NeedsAttention(detail);
                            }
                            }
                        } else {
                            native_action_failures.remove(&format!("{action:?}"));
                        }
                        let delay = action_pacing_duration(&action, self.config.tick_interval);
                        record_action(&mut recent_actions, &mut last_action, now_ms, active_task_id.as_deref(), action);
                        delay
                    }
                    StepPlan::WaitObserving { wait_ms, .. } => Duration::from_millis(wait_ms.min(150)),
                    StepPlan::EscalateUnknown { reason_code, detail } => {
                        if let Some(task_id) = active_task_id.as_deref() {
                            self.task_status_hub.set_status(&ctx.device_id, task_id,
                                TaskRuntimeStatus::NeedsAttention, Some(detail.clone()));
                        }
                        self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                            &reason_code, &detail, &fingerprint, &snapshot, &recent_actions, &recent_states).await;
                        return MissionExitReason::NeedsAttention(detail);
                    }
                    StepPlan::CloseDialog { .. } | StepPlan::Completed | StepPlan::YieldToHigherPriority =>
                        Duration::from_millis(120),
                };
                if sleep_cancellable(delay, &cancel_token).await {
                    self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                    return MissionExitReason::CancelledByUser;
                }
                continue;
            }

            // Tier 5: global silent level-up/stat allocation/bootstrap.
            if !crate::auto_ai::arbitrator::combat_owns_tick(&snapshot)
                && snapshot.active_dialog_id.is_none()
                && !snapshot.is_dead
                && !snapshot.is_revive_modal_open
                && !snapshot.is_meditating
            {
                let levelup_ready =
                    crate::missions::kht2::common::stat_levelup::can_trigger_silent_levelup(
                        &snapshot, &profile,
                    );
                if levelup_ready && now_ms.saturating_sub(last_levelup_sent_ms) >= 2_000 {
                    last_levelup_sent_ms = now_ms;
                    let exp = snapshot.exp.unwrap_or(0);
                    let exp_next = snapshot.exp_next_level.unwrap_or(0);
                    let cur_lv = snapshot.level.unwrap_or(0);
                    let act = QuestAction::NativeLevelUp;
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Info,
                        LogCategory::Session,
                        format!(
                            "Đủ EXP ({exp}/{exp_next}) — tự động tăng cấp ẩn Lv.{cur_lv} -> Lv.{} (Zero-UI).",
                            cur_lv + 1
                        ),
                    );
                    let _ = self
                        .action_driver
                        .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                        .await;
                    record_action(
                        &mut recent_actions,
                        &mut last_action,
                        now_ms,
                        active_task_id.as_deref(),
                        act,
                    );
                    if sleep_cancellable(Duration::from_millis(160), &cancel_token).await {
                        self.task_status_hub
                            .mark_running_tasks_paused(&ctx.device_id);
                        return MissionExitReason::CancelledByUser;
                    }
                    continue;
                }
                if snapshot.map_id.is_some() && snapshot.exp.is_some() {
                    if let Some(StepPlan::Execute(stat_act)) =
                        crate::missions::kht2::common::stat_levelup::plan_stat_allocation_if_needed(
                            &snapshot, &profile,
                        )
                    {
                        last_zero_pct_warned_free = None;
                        let free = snapshot.stat_points_free.unwrap_or(0);
                        let detail_msg = match stat_act {
                            QuestAction::NativeAllocateStat {
                                strength,
                                agility,
                                energy,
                                vitality,
                                dexterity,
                            } => format!(
                                "Tự động cộng {free} điểm tiềm năng Zero-UI (SM+{strength}, TP+{agility}, NL+{energy}, GC+{vitality}, LH+{dexterity})."
                            ),
                            _ => format!(
                                "Tự động cộng {free} điểm tiềm năng Zero-UI (OperationRequest 0x11)."
                            ),
                        };
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            detail_msg,
                        );
                        let _ = self
                            .action_driver
                            .execute_checked_action(&ctx.adb_serial, &snapshot, &stat_act)
                            .await;
                        record_action(
                            &mut recent_actions,
                            &mut last_action,
                            now_ms,
                            active_task_id.as_deref(),
                            stat_act,
                        );
                        if sleep_cancellable(Duration::from_millis(150), &cancel_token).await {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    } else if let Some(warn_msg) =
                        crate::missions::kht2::common::stat_levelup::zero_pct_stat_warning(
                            &snapshot, &profile,
                        )
                    {
                        let free = snapshot.stat_points_free.unwrap_or(0);
                        if last_zero_pct_warned_free != Some(free) {
                            last_zero_pct_warned_free = Some(free);
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                warn_msg,
                            );
                        }
                    }
                }
                let allow_plugin_bootstrap = !snapshot.active_missions.is_empty()
                    || !crate::missions::kht2::common::universal_quest_resolver::is_capital_city_safe_map(
                        snapshot.map_id.unwrap_or(0),
                    );
                if allow_plugin_bootstrap {
                    let bootstrap_plan = plugin_bootstrap.plan_bootstrap(&snapshot, &util);
                    if let Some(StepPlan::WaitObserving { wait_ms, .. }) = &bootstrap_plan {
                        if sleep_cancellable(Duration::from_millis((*wait_ms).min(150)), &cancel_token).await {
                            self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                    if let Some(StepPlan::EscalateUnknown { reason_code, detail }) = &bootstrap_plan {
                        if let Some(task_id) = active_task_id.as_deref() {
                            self.task_status_hub.set_status(&ctx.device_id, task_id,
                                TaskRuntimeStatus::NeedsAttention, Some(detail.clone()));
                        }
                        self.write_forensic_incident(&ctx, active_task_id.as_deref(), None,
                            reason_code, detail, &fingerprint, &snapshot,
                            &recent_actions, &recent_states).await;
                        return MissionExitReason::NeedsAttention(detail.clone());
                    }
                    if let Some(StepPlan::Execute(boot_act)) = bootstrap_plan {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            "Gán kỹ năng cơ bản bằng native; chờ RAM xác nhận."
                                .to_string(),
                        );
                        let result = self
                            .action_driver
                            .execute_checked_action(&ctx.adb_serial, &snapshot, &boot_act)
                            .await;
                        crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &boot_act, result.is_ok());
                        if let Err(error) = result {
                            self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                                LogLevel::Warn, LogCategory::Session,
                                format!("Chưa gán được kỹ năng cơ bản: {error}"));
                        }
                        record_action(
                            &mut recent_actions,
                            &mut last_action,
                            now_ms,
                            active_task_id.as_deref(),
                            boot_act,
                        );
                        if sleep_cancellable(Duration::from_millis(150), &cancel_token).await {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                }
            }

            // =================================================================
            // 2b. Spatial Stuck Watchdog (4 Levels)
            // =================================================================
            // Không kích hoạt Spatial Stuck khi nhân vật đang đứng giao tranh tung chiêu đánh quái
            // (trong JX2 cờ `is_moving` có thể bật/tắt khi xoay người đánh cận chiến tại chỗ).
            let recently_attacking = crate::auto_ai::arbitrator::combat_owns_tick(&snapshot) || matches!(
                last_action,
                Some(
                    QuestAction::NativeSelectNpc { .. }
                        | QuestAction::NativeBasicAttack
                        | QuestAction::NativeAttackBurst { .. }
                        | QuestAction::TapCombatTarget { .. }
                        | QuestAction::ToggleSkillWheel
                )
            );
            let (stuck_dec, _) = if recently_attacking {
                stuck_watchdog.reset();
                (StuckDecision::NotStuck, None)
            } else {
                stuck_watchdog.observe(&snapshot, now_ms)
            };
            match stuck_dec {
                StuckDecision::NotStuck => {}
                StuckDecision::Level1ReTriggerHyperlink {
                    mission_id,
                    payload,
                } => {
                    let act = QuestAction::TriggerQuestHyperlink {
                        mission_id,
                        payload,
                    };
                    let _ = self
                        .action_driver
                        .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                        .await;
                    record_action(
                        &mut recent_actions,
                        &mut last_action,
                        now_ms,
                        active_task_id.as_deref(),
                        act,
                    );
                    continue;
                }
                StuckDecision::Level2NudgeMove {
                    angle_deg,
                    duration_ms,
                } => {
                    let act = QuestAction::NudgeMove {
                        angle_deg,
                        duration_ms,
                    };
                    let _ = self
                        .action_driver
                        .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                        .await;
                    record_action(
                        &mut recent_actions,
                        &mut last_action,
                        now_ms,
                        active_task_id.as_deref(),
                        act,
                    );
                    continue;
                }
                StuckDecision::Level3ReturnToTown => {
                    let act = QuestAction::ReturnToTown;
                    let _ = self
                        .action_driver
                        .execute_checked_action(&ctx.adb_serial, &snapshot, &act)
                        .await;
                    record_action(
                        &mut recent_actions,
                        &mut last_action,
                        now_ms,
                        active_task_id.as_deref(),
                        act,
                    );
                    continue;
                }
                StuckDecision::Level4EscalateUnknown { detail } => {
                    // SPEC_16 Return-Route Auto-Fallback: nếu đang kẹt địa hình trên bản đồ săn quái/môn phái
                    // khi về thành/môn phái và vẫn còn lối thoát dự phòng -> chuyển cạnh thoát, KHÔNG dừng NEEDS_ATTENTION!
                    let fallback_target_map = snapshot
                        .sect_id
                        .and_then(crate::missions::kht2::common::world_navigator::sect_id_to_map_id)
                        .unwrap_or(300);
                    if crate::missions::kht2::common::world_navigator::trigger_edge_fallback_on_stuck(
                        &snapshot,
                        fallback_target_map,
                    ) {
                        stuck_watchdog = StuckWatchdog::new();
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            format!(
                                "[Định tuyến] Kẹt địa hình trên Map {} — tự động chuyển sang lối thoát dự phòng (0 dừng NEEDS_ATTENTION).",
                                snapshot.map_id.unwrap_or(0)
                            ),
                        );
                        continue;
                    }
                    if let Some(ref tid) = active_task_id {
                        self.task_status_hub.set_status(
                            &ctx.device_id,
                            tid,
                            TaskRuntimeStatus::NeedsAttention,
                            Some(detail.clone()),
                        );
                    }
                    self.write_forensic_incident(
                        &ctx,
                        active_task_id.as_deref(),
                        Some("spatial_stuck_l4"),
                        "SPATIAL_STUCK_L4",
                        &detail,
                        &fingerprint,
                        &snapshot,
                        &recent_actions,
                        &recent_states,
                    )
                    .await;
                    return MissionExitReason::NeedsAttention(detail);
                }
            }

            // =================================================================
            // 3. PRIORITY SCHEDULER + PROGRESS PROBE + LEVEL-GATE HANDOFF
            // =================================================================
            if snapshot.ui_storebox_open || snapshot.ui_shop_open {
                let payload = if snapshot.ui_shop_open {
                    "close_shop"
                } else {
                    "close_storebox"
                };
                let close_act = QuestAction::TriggerQuestHyperlink {
                    mission_id: 0,
                    payload: payload.to_string(),
                };
                let _ = self
                    .action_driver
                    .execute_checked_action(&ctx.adb_serial, &snapshot, &close_act)
                    .await;
                record_action(
                    &mut recent_actions,
                    &mut last_action,
                    now_ms,
                    active_task_id.as_deref(),
                    close_act,
                );
                if sleep_cancellable(
                    Duration::from_millis(250).min(self.config.tick_interval),
                    &cancel_token,
                )
                .await
                {
                    self.task_status_hub
                        .mark_running_tasks_paused(&ctx.device_id);
                    return MissionExitReason::CancelledByUser;
                }
                continue;
            }
            let sched = scheduler.schedule(&snapshot, &profile);
            for t in &profile.tasks {
                if !t.enabled {
                    let prev_running = self
                        .task_status_hub
                        .get_device_statuses(&ctx.device_id)
                        .into_iter()
                        .any(|u| {
                            u.task_id == t.task_id
                                && matches!(u.status, TaskRuntimeStatus::Running)
                        });
                    if prev_running {
                        self.task_status_hub.set_status(
                            &ctx.device_id,
                            &t.task_id,
                            TaskRuntimeStatus::NotStarted,
                            None,
                        );
                    }
                }
            }
            for st in &sched.probed_statuses {
                self.task_status_hub.set_status(
                    &ctx.device_id,
                    &st.task_id,
                    st.status.clone(),
                    st.detail.clone(),
                );
            }

            if snapshot.active_dialog_id != last_close_dialog_id {
                close_dialog_attempts = 0;
                last_close_dialog_id = snapshot.active_dialog_id;
            }
            if snapshot.active_dialog_id.is_none() {
                last_dialog_dispatch = None;
            }

            let chosen_task_id = match sched.decision {
                ScheduleDecision::AllTasksCompleted => {
                    // SPEC_17: Nếu còn hộp thoại mở khi toàn bộ nhiệm vụ vừa chạm điều kiện DONE -> đóng sạch trước khi kết thúc!
                    if let Some(dialog_id) = snapshot.active_dialog_id {
                        if close_dialog_attempts < 3 {
                            let close_act = if close_dialog_attempts == 0 {
                                crate::missions::kht2::common::world_navigator::find_safe_dismiss_option(&snapshot)
                                    .map(|option_index| QuestAction::SelectDialogOption {
                                        dialog_id,
                                        option_index,
                                    })
                                    .unwrap_or(QuestAction::CloseDialog {
                                        dialog_id,
                                        attempt: close_dialog_attempts,
                                    })
                            } else {
                                QuestAction::CloseDialog {
                                    dialog_id,
                                    attempt: close_dialog_attempts,
                                }
                            };
                            close_dialog_attempts = close_dialog_attempts.saturating_add(1);
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Info,
                                LogCategory::Session,
                                format!(
                                    "[Đóng thoại] Đóng hộp thoại còn mở trước khi hoàn tất toàn bộ nhiệm vụ (dialog_id={dialog_id}, attempt={}).",
                                    close_dialog_attempts - 1
                                ),
                            );
                            let _ = self
                                .action_driver
                                .execute_checked_action(&ctx.adb_serial, &snapshot, &close_act)
                                .await;
                            record_action(
                                &mut recent_actions,
                                &mut last_action,
                                now_ms,
                                active_task_id.as_deref(),
                                close_act,
                            );
                            if sleep_cancellable(
                                Duration::from_millis(160).min(self.config.tick_interval),
                                &cancel_token,
                            )
                            .await
                            {
                                self.task_status_hub
                                    .mark_running_tasks_paused(&ctx.device_id);
                                return MissionExitReason::CancelledByUser;
                            }
                            continue;
                        }
                    }
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Success,
                        LogCategory::Session,
                        "Toàn bộ nhiệm vụ đã tích đều đã hoàn tất (Verified từ RAM).",
                    );
                    return MissionExitReason::AllTasksCompleted;
                }
                ScheduleDecision::BlockedNeedsAttention { task_id, reason } => {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        &task_id,
                        TaskRuntimeStatus::NeedsAttention,
                        Some(reason.clone()),
                    );
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Warn,
                        LogCategory::Session,
                        &reason,
                    );
                    return MissionExitReason::NeedsAttention(reason);
                }
                ScheduleDecision::IdleNoRunnableTask => {
                    if sleep_cancellable(self.config.tick_interval, &cancel_token).await {
                        self.task_status_hub
                            .mark_running_tasks_paused(&ctx.device_id);
                        return MissionExitReason::CancelledByUser;
                    }
                    continue;
                }
                ScheduleDecision::RunTask { task_id, handoff } => {
                    if main_quest_forced_handoff && task_id == "nv-chinhtuyen" {
                        // Prefer side quest if forced handoff active after main quest death loop
                        if profile
                            .tasks
                            .iter()
                            .any(|t| t.enabled && t.status != "DONE" && t.task_id == "nv-phu")
                        {
                            "nv-phu".to_string()
                        } else {
                            task_id
                        }
                    } else {
                        if let Some(h) = handoff {
                            let next_key = (
                                h.waiting_task_id.clone(),
                                h.required_level,
                                h.handoff_exp_task_id.clone(),
                            );
                            if last_handoff_log.as_ref() != Some(&next_key) {
                                last_handoff_log = Some(next_key);
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    format!(
                                        "Level-Gate Handoff: {} cần Lv.{} — tạm chuyển sang {}.",
                                        h.waiting_task_id, h.required_level, h.handoff_exp_task_id
                                    ),
                                );
                            }
                        } else {
                            last_handoff_log = None;
                        }
                        task_id
                    }
                }
            };

            // SPEC_14: Nhật ký mốc sự kiện gọn gàng ([Nhận NV] / [Trả NV] / [Mục tiêu] / [Định tuyến])
            {
                // SPEC_24: Xác nhận nhặt đồ thành công khi `obj_id` vừa gọi `NativePickupBurst`/`NativePickupObj`
                // đã biến mất khỏi `KObjSet` và đối chiếu số lượng vật phẩm trong `Hành Trang` (`place == 2`).
                if let Some((picked_id, picked_name, picked_x, picked_y, bag_total_before)) =
                    pending_loot_pickup.take()
                {
                    let still_on_ground = snapshot
                        .ground_items
                        .iter()
                        .any(|it| it.obj_id == picked_id);
                    if !still_on_ground {
                        let bag_total_after: u32 = snapshot
                            .bag_items
                            .iter()
                            .filter(|b| b.place == 2)
                            .map(|b| b.count.max(1))
                            .sum();
                        let bag_delta = bag_total_after.saturating_sub(bag_total_before);
                        let msg = if bag_delta > 0 {
                            format!(
                                "[Nhặt đồ] Đã nhặt '{picked_name}' vào hành trang (+{bag_delta}) tại ({picked_x}, {picked_y})."
                            )
                        } else {
                            format!(
                                "[Nhặt đồ] Đã nhặt '{picked_name}' tại ({picked_x}, {picked_y})."
                            )
                        };
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            msg,
                        );
                    }
                }
                let primary_active_mission = if chosen_task_id == "nv-sumon" {
                    // SPEC_24: Khi đang chạy nv-sumon, tuyệt đối không rơi sang NV kỹ năng sống (#756 Lý Phong Thu)
                    // ở tick chuyển giao giữa lúc trả NV cũ và nhận NV Sư Môn mới!
                    snapshot.active_missions.iter().find(|m| {
                        crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(
                            m.mission_id,
                        )
                    })
                } else {
                    snapshot
                        .active_missions
                        .iter()
                        .find(|m| m.progress_target > 1 && m.progress_current < m.progress_target)
                        .or_else(|| snapshot.active_missions.first())
                };
                let cur_mid = primary_active_mission.map(|m| m.mission_id);
                if cur_mid != last_active_mission_id {
                    // SPEC_24: Mỗi lần chuyển pha nhiệm vụ (Trả xong -> Nhận mới) reset ngay bộ đếm oscillation!
                    osc_detector.clear();
                    if let (Some(prev_m), None) = (last_active_mission_id, cur_mid) {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            format!("[Trả NV] Hoàn tất nhiệm vụ #{prev_m} — chuẩn bị nhận vòng kế tiếp."),
                        );
                    } else if let Some(new_m) = cur_mid {
                        let resolved_sumon_name = primary_active_mission
                            .filter(|m| {
                                crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(
                                    m.mission_id,
                                )
                            })
                            .and_then(|m| {
                                crate::missions::kht2::sect_quest::sumon_daily::resolve_active_sumon_monster_name(
                                    &snapshot, m,
                                )
                            });
                        let mob_hint = resolved_sumon_name
                            .as_deref()
                            .or(snapshot.target_monster_name.as_deref())
                            .unwrap_or("mục tiêu");
                        let prog = primary_active_mission
                            .map(|m| format!("{}/{}", m.progress_current, m.progress_target))
                            .unwrap_or_else(|| "0/1".to_string());
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            format!(
                                "[Nhận NV] Kích hoạt nhiệm vụ #{new_m} ({mob_hint} {prog}) tại Map {}.",
                                snapshot.map_id.unwrap_or(0)
                            ),
                        );
                    }
                    last_active_mission_id = cur_mid;
                }

                if let (Some(cur_map), Some(first_m)) = (snapshot.map_id, primary_active_mission) {
                    if first_m.progress_target > 1
                        && first_m.progress_current < first_m.progress_target
                    {
                        if let Some(ref target_name) = snapshot.target_monster_name {
                            if let Some(mob) = snapshot.nearby_monsters.iter().find(|m| {
                                m.hp > 0
                                    && m.map_id == cur_map
                                    && crate::missions::kht2::common::universal_quest_resolver::match_target_monster_name(
                                        &m.name,
                                        target_name,
                                    )
                            }) {
                                let milestone_bucket = first_m.progress_current / 5;
                                let key = (cur_map, target_name.clone(), milestone_bucket);
                                if last_spotted_target_log.as_ref() != Some(&key) {
                                    last_spotted_target_log = Some(key);
                                    self.log_hub.emit(
                                        Some(&ctx.device_id),
                                        &ctx.display_name,
                                        LogLevel::Info,
                                        LogCategory::Session,
                                        format!(
                                            "[Mục tiêu] Phát hiện '{}' tại Map {} ({}/{}) — tiến độ {}/{}.",
                                            mob.name,
                                            cur_map,
                                            mob.pos_x,
                                            mob.pos_y,
                                            first_m.progress_current,
                                            first_m.progress_target
                                        ),
                                    );
                                }
                            }
                        }
                    } else if first_m.progress_target > 0
                        && first_m.progress_current >= first_m.progress_target
                    {
                        if let Some(sect_map) = snapshot
                            .sect_id
                            .and_then(crate::missions::kht2::common::world_navigator::sect_id_to_map_id)
                        {
                            if cur_map != sect_map && chosen_task_id == "nv-sumon" {
                                let allow_paid =
                                    crate::missions::kht2::common::world_navigator::can_afford_xaphu(
                                        snapshot.level,
                                        snapshot.gold,
                                    ) && !crate::missions::kht2::common::world_navigator::is_paid_xaphu_locked(
                                        snapshot.pid,
                                        snapshot.gold,
                                    );
                                let route_key = (cur_map, sect_map, allow_paid);
                                if last_route_milestone != Some(route_key) {
                                    last_route_milestone = Some(route_key);
                                    let hops = crate::missions::kht2::common::world_navigator::WorldCatalogs::global()
                                        .describe_shortest_route(
                                            cur_map,
                                            sect_map,
                                            snapshot.level,
                                            snapshot.sect_id,
                                            allow_paid,
                                        );
                                    let route_str = format_route_hops_str(cur_map, sect_map, &hops);
                                    let msg = if !allow_paid {
                                        format!(
                                            "[Định tuyến] Lv.{} không đủ 3 bạc đi Xa phu (hiện có {} đồng) — chuyển sang dịch chuyển thủ công: {route_str}",
                                            snapshot.level.unwrap_or(15),
                                            snapshot.gold.unwrap_or(0)
                                        )
                                    } else {
                                        format!(
                                            "[Định tuyến] Đủ tiến độ {}/{} — về Sư Môn theo đường ngắn nhất: {route_str}",
                                            first_m.progress_current, first_m.progress_target
                                        )
                                    };
                                    self.log_hub.emit(
                                        Some(&ctx.device_id),
                                        &ctx.display_name,
                                        LogLevel::Info,
                                        LogCategory::Session,
                                        msg,
                                    );
                                }
                            }
                        }
                    }
                } else if let Some(cur_map) = snapshot.map_id {
                    // SPEC_18: Log rõ ràng lộ trình dịch chuyển thủ công khi không đủ 3 bạc đi Xa phu
                    // cho cả Chính tuyến Lv 15+ (vd 350 -> 200) và Sư Môn nhận vòng mới (vd 350 -> 312).
                    let allow_paid =
                        crate::missions::kht2::common::world_navigator::can_afford_xaphu(
                            snapshot.level,
                            snapshot.gold,
                        ) && !crate::missions::kht2::common::world_navigator::is_paid_xaphu_locked(
                            snapshot.pid,
                            snapshot.gold,
                        );
                    if !allow_paid {
                        let planned_dest = if chosen_task_id == "nv-sumon" {
                            snapshot.sect_id.and_then(
                                crate::missions::kht2::common::world_navigator::sect_id_to_map_id,
                            )
                        } else if chosen_task_id == "nv-chinhtuyen" {
                            crate::missions::kht2::main_quest::next_post_lv10_target_map(
                                &snapshot,
                                &ctx.device_id,
                            )
                        } else {
                            None
                        };
                        if let Some(dest_map) = planned_dest.filter(|&d| d != cur_map) {
                            let route_key = (cur_map, dest_map, false);
                            if last_route_milestone != Some(route_key) {
                                last_route_milestone = Some(route_key);
                                let hops = crate::missions::kht2::common::world_navigator::WorldCatalogs::global()
                                    .describe_shortest_route(
                                        cur_map,
                                        dest_map,
                                        snapshot.level,
                                        snapshot.sect_id,
                                        false,
                                    );
                                let route_str = format_route_hops_str(cur_map, dest_map, &hops);
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    format!(
                                        "[Định tuyến] Lv.{} không đủ 3 bạc đi Xa phu (hiện có {} đồng) — chuyển sang dịch chuyển thủ công: {route_str}",
                                        snapshot.level.unwrap_or(15),
                                        snapshot.gold.unwrap_or(0)
                                    ),
                                );
                            }
                        }
                    }
                }
            }

            if active_task_id.as_deref() != Some(chosen_task_id.as_str()) {
                stuck_watchdog.reset();
            }
            active_task_id = Some(chosen_task_id.clone());
            let Some(plugin) = scheduler.get_plugin(&chosen_task_id) else {
                continue;
            };

            if util.auto_loot_enabled
                && !snapshot.is_dead
                && !snapshot.is_revive_modal_open
                && !snapshot.is_meditating
                && snapshot.active_dialog_id.is_none()
                && !snapshot.ui_shop_open
                && !snapshot.ui_storebox_open
            {
                let active_combat_mission = snapshot.active_missions.iter().find(|m| {
                    m.progress_target > 1 && m.progress_current < m.progress_target
                });
                let is_active_collect = active_combat_mission
                    .map(crate::missions::kht2::common::combat_and_loot::is_collect_item_mission)
                    .unwrap_or(false);

                // Drain eligible ground objects before acquiring another target,
                // including boss/player drops unrelated to the current mission.
                // A live/unconfirmed combat lock still owns the tick.
                if !crate::missions::kht2::common::combat_and_loot::pid_has_unfinished_combat(
                        &snapshot,
                    )
                {
                    let loot_radius = if is_active_collect {
                        15
                    } else {
                        8
                    };
                    if let Some((loot_act, loot_reason)) =
                        crate::missions::kht2::common::loot_collector::select_next_loot_action_filtered(
                            &snapshot,
                            &util,
                            loot_radius,
                            false,
                        )
                    {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            loot_reason,
                        );
                        let result = self
                            .action_driver
                            .execute_checked_action(&ctx.adb_serial, &snapshot, &loot_act)
                            .await;
                        crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &loot_act, result.is_ok());
                        let loot_sleep =
                            action_pacing_duration(&loot_act, self.config.tick_interval);
                        record_action(
                            &mut recent_actions,
                            &mut last_action,
                            now_ms,
                            Some(&chosen_task_id),
                            loot_act,
                        );
                        if sleep_cancellable(loot_sleep, &cancel_token).await {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                }
            }

            // =================================================================
            // 4. PLAN & 5. ACT
            // =================================================================
            let capability_registry = crate::core::capabilities::CapabilityRegistry::for_verified_session(
                &ctx.lib_sha256,snapshot.sha256_verified && snapshot.integrity_ok);
            let mut step_plan = if capability_registry.plugin_allowed(plugin.task_id()) {
                plugin.plan_next_step(&snapshot, &profile)
            } else {
                StepPlan::EscalateUnknown { reason_code: "CAPABILITY_LOCKED_MISSING_EVIDENCE".into(),
                    detail: format!("Plugin {} chưa được xác minh cho binary này", plugin.task_id()) }
            };
            if matches!(step_plan, StepPlan::WaitObserving { .. }
                | StepPlan::Execute(QuestAction::ObserveOnly { .. } | QuestAction::NativeWalkTo { .. }
                    | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }
                    | QuestAction::NudgeMove { .. })) {
                if let Some(detail) = crate::missions::kht2::common::world_navigator::navigation_stall_reason(&snapshot) {
                    step_plan = StepPlan::EscalateUnknown { reason_code:"NAV_TERRAIN_NO_PROGRESS".into(),detail };
                }
            }
            state_provider.set_pinned_combat_target(
                crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(&snapshot),
            );
            let party_opportunity = crate::plugins::extensions::party_opportunity(&snapshot, &step_plan);
            let mut observed_wait_ms = None;
            let mut primary_succeeded = true;
            match step_plan {
                StepPlan::Execute(mut action) => {
                    action = prepare_planned_action(&snapshot, action);
                    if !extensions.allows(&snapshot, &profile, &action) {
                        if sleep_cancellable(Duration::from_millis(120), &cancel_token).await {
                            self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                    // SPEC_18 Post-Dialog Transition Hold: tránh gửi `NativeInteractNearest` hoặc `NativeWalkTo`
                    // quá sớm trong 850ms sau khi vừa chọn nút trên thoại Sư phụ (vd "Tiếp nhận nhiệm vụ sư môn mới")
                    // khi server đang mở trang xác nhận dịch chuyển miễn phí ("Đồng ý nhận và đưa đến nơi làm nhiệm vụ").
                    if matches!(
                        action,
                        QuestAction::NativeInteractNearest | QuestAction::NativeWalkTo { .. }
                            | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }
                    ) && snapshot.active_dialog_id.is_none()
                        && !self.config.scale_backoff_ms_for_tests
                    {
                        if let Some((prev_map, sent_ms)) = last_dialog_select_at {
                            if snapshot.map_id == Some(prev_map)
                                && now_ms.saturating_sub(sent_ms) < 850
                            {
                                last_step_was_wait = true;
                                if sleep_cancellable(
                                    Duration::from_millis(120).min(self.config.tick_interval),
                                    &cancel_token,
                                )
                                .await
                                {
                                    self.task_status_hub
                                        .mark_running_tasks_paused(&ctx.device_id);
                                    return MissionExitReason::CancelledByUser;
                                }
                                continue;
                            }
                        }
                    }
                    // SPEC_18 Fast Dialog Pipeline:
                    // - Trang thoại mới -> phát SelectDialogOption ngay tick 1 (0 chờ thừa!).
                    // - Nếu trang thoại giống hệt vừa bấm < 1.2s -> chờ ngắn 120ms đọc lại RAM tươi tránh bấm đúp trang sau.
                    // - Nếu sau >= 1.2s hộp thoại vẫn không đổi -> phát lại ngay; quá 2 lần retry -> đóng an toàn!
                    if let QuestAction::SelectDialogOption {
                        dialog_id,
                        option_index,
                    } = action
                    {
                        let retry_window_ms = if self.config.scale_backoff_ms_for_tests {
                            0
                        } else if is_quest_accept_dialog_option(&snapshot, option_index) {
                            // SPEC_19: Chống bấm đúp trên trang thoại nhận nhiệm vụ — chờ `dialog_signature` đổi hẳn
                            1_500
                        } else if crate::missions::kht2::common::world_navigator::is_xaphu_dialog(&snapshot)
                            || crate::missions::kht2::common::world_navigator::is_faction_envoy_dialog(&snapshot)
                            || crate::missions::kht2::common::world_navigator::is_sect_exit_dialog(&snapshot)
                        {
                            1_200
                        } else {
                            // SPEC_18 Fast Dialog Pipeline: hộp thoại nhiệm vụ NPC (Tử Hạc chân nhân...)
                            // retry nhanh 550ms nếu cú chạm đầu trùng animation mở bảng để giữ trung bình <= 1.0s/bước.
                            550
                        };
                        let sig = dialog_dispatch_signature(&snapshot, dialog_id, option_index);
                        if retry_window_ms > 0 {
                            if let Some((prev_sig, sent_ms, retries)) = last_dialog_dispatch {
                                if prev_sig == sig {
                                    let elapsed_ms = now_ms.saturating_sub(sent_ms);
                                    if elapsed_ms < retry_window_ms {
                                        last_step_was_wait = true;
                                        if sleep_cancellable(
                                            Duration::from_millis(80).min(self.config.tick_interval),
                                            &cancel_token,
                                        )
                                        .await
                                        {
                                            self.task_status_hub
                                                .mark_running_tasks_paused(&ctx.device_id);
                                            return MissionExitReason::CancelledByUser;
                                        }
                                        continue;
                                    }
                                    if retries >= 2 {
                                        if crate::missions::kht2::common::world_navigator::is_xaphu_dialog(&snapshot) {
                                            crate::missions::kht2::common::world_navigator::lock_paid_xaphu_until_affordable(snapshot.pid);
                                        }
                                        action = QuestAction::CloseDialog {
                                            dialog_id,
                                            attempt: retries.saturating_sub(2),
                                        };
                                        last_dialog_dispatch = None;
                                    } else {
                                        last_dialog_dispatch =
                                            Some((sig, now_ms, retries.saturating_add(1)));
                                    }
                                } else {
                                    // SPEC_24: Đã chuyển sang trang thoại con mới (dialog_signature thay đổi)
                                    // -> reset ngay oscillation detector để chuỗi thoại nhiều trang Trả -> Nhận không bao giờ báo giả!
                                    osc_detector.clear();
                                    last_dialog_dispatch = Some((sig, now_ms, 1));
                                }
                            } else {
                                last_dialog_dispatch = Some((sig, now_ms, 1));
                            }
                        }
                    }
                    // SPEC_20: Ghim `locked_target_npc_id` vào `GameStateProvider` và ghi log nếu có sự kiện nhả khóa bất thường.
                    state_provider.set_pinned_combat_target(
                        crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(
                            &snapshot,
                        ),
                    );
                    if let Some(nav_diag) =
                        crate::missions::kht2::common::world_navigator::take_nav_diagnostic_event(
                            snapshot.pid,
                        )
                    {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            nav_diag,
                        );
                    }
                    if let Some(rel) =
                        crate::missions::kht2::common::combat_and_loot::take_combat_release_event(
                            &snapshot,
                        )
                    {
                        if rel.reason != "dead" {
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Info,
                                LogCategory::Session,
                                format!(
                                    "[Mục tiêu] Nhả khóa NPC #{} (reason={}, hp_last={}, dist={}).",
                                    rel.npc_id, rel.reason, rel.hp_last, rel.dist
                                ),
                            );
                        }
                    }
                    // SPEC_19/SPEC_20 Zero-Blind-Tap & Vendor/Player-Stall Hard Guard
                    if let Some(block_reason) = guard_zero_blind_tap(&snapshot, &action) {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            format!("[Zero-Blind-Tap] Chặn lệnh chạm thừa: {block_reason}."),
                        );
                        last_step_was_wait = true;
                        if sleep_cancellable(
                            Duration::from_millis(80).min(self.config.tick_interval),
                            &cancel_token,
                        )
                        .await
                        {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                    // HUD restoration is owned by Tier 1 for every combat path.
                    // B3: NativeSelectNpc carries the exact live id/index binding;
                    // no projected screen tap is needed before the native dispatch.
                    if let QuestAction::NativePickupBurst { obj_id, .. }
                    | QuestAction::NativePickupObj { obj_id, .. } = &action
                    {
                        if let Some(it) = snapshot
                            .ground_items
                            .iter()
                            .find(|g| g.obj_id == *obj_id)
                        {
                            let bag_total_before: u32 = snapshot
                                .bag_items
                                .iter()
                                .filter(|b| b.place == 2)
                                .map(|b| b.count.max(1))
                                .sum();
                            pending_loot_pickup = Some((
                                it.obj_id,
                                it.name.clone(),
                                it.pos_x,
                                it.pos_y,
                                bag_total_before,
                            ));
                        }
                    }
                    let exec_res = tokio::select! {
                        biased;
                        _ = cancel_token.cancelled() => {
                            self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                            self.save_checkpoint_note(&profile, Some(&chosen_task_id), "paused_during_action");
                            return MissionExitReason::CancelledByUser;
                        }
                        r = self.action_driver.execute_checked_action(&ctx.adb_serial, &snapshot, &action) => r,
                    };
                    crate::execution_audit::observe_dispatch(&mut execution_audit, &snapshot, &action, exec_res.is_ok());
                    if let Err(err) = exec_res {
                        primary_succeeded = false;
                        if is_unknown_dialog_rejection(&err) {
                            self.task_status_hub.set_status(&ctx.device_id, &chosen_task_id,
                                TaskRuntimeStatus::NeedsAttention, Some(err.clone()));
                            self.write_forensic_incident(&ctx, Some(&chosen_task_id), None,
                                "DIALOG_NOT_WHITELISTED", &err, &fingerprint, &snapshot,
                                &recent_actions, &recent_states).await;
                            return MissionExitReason::NeedsAttention(err);
                        } else if is_combat_identity_rejection(&err) {
                            let rejected = crate::missions::kht2::common::combat_and_loot::invalidate_rejected_target(&snapshot);
                            state_provider.set_pinned_combat_target(None);
                            if rejected >= 3 {
                                let detail = format!("Cùng danh tính mục tiêu bị native từ chối 3 lần trong 10s: {err}");
                                self.write_forensic_incident(&ctx, Some(&chosen_task_id), None,
                                    "COMBAT_IDENTITY_UNSTABLE", &detail, &fingerprint, &snapshot,
                                    &recent_actions, &recent_states).await;
                                return MissionExitReason::NeedsAttention(detail);
                            }
                            native_action_failures.remove(&format!("{action:?}"));
                            self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                                LogLevel::Info, LogCategory::Session,
                                "Mục tiêu đã đổi trong lúc gửi lệnh; giải khóa và quét lại RAM.");
                        } else if is_native_bridge_failure(&err) {
                            let action_key = format!("{action:?}");
                            let failures = native_action_failures
                                .entry(action_key)
                                .and_modify(|count| *count = count.saturating_add(1))
                                .or_insert(1);
                            let attempt = *failures;
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                if attempt >= 3 {
                                    LogLevel::Error
                                } else {
                                    LogLevel::Warn
                                },
                                LogCategory::Session,
                                format!("Native bridge không sẵn sàng (lần {attempt}/3): {err}"),
                            );
                            if attempt >= 3 {
                                let detail = format!(
                                    "Native bridge thất bại 3 lần liên tiếp; dừng fail-closed để tránh retry vô hạn: {err}"
                                );
                                self.task_status_hub.set_status(
                                    &ctx.device_id,
                                    &chosen_task_id,
                                    TaskRuntimeStatus::NeedsAttention,
                                    Some(detail.clone()),
                                );
                                return MissionExitReason::NeedsAttention(detail);
                            }
                        } else {
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                format!("Lỗi thực thi hành động ({chosen_task_id}): {err}"),
                            );
                        }
                    } else {
                        native_action_failures.remove(&format!("{action:?}"));
                        last_step_was_wait = false;
                        last_wait_reason = None;
                        if matches!(action, QuestAction::SelectDialogOption { .. })
                            && crate::missions::kht2::common::world_navigator::is_sumon_master_dialog(
                                &snapshot,
                            )
                        {
                            last_dialog_select_at = Some((snapshot.map_id.unwrap_or(0), now_ms));
                        } else if matches!(
                            action,
                            QuestAction::CloseDialog { .. }
                                | QuestAction::NativeWalkTo { .. }
                                | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }
                                | QuestAction::NudgeMove { .. }
                        ) {
                            last_dialog_select_at = None;
                        }
                        match &action {
                            QuestAction::NativeLevelUp => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    "Gọi NativeLevelUp (OperationRequest 0x10, Zero-UI — 0 mở tab Nhân vật)",
                                );
                            }
                            QuestAction::NativeCreateTeam => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    "Gọi NativeCreateTeam (TeamOperation 0x05, Zero-UI)",
                                );
                            }
                            QuestAction::NativeAddFriend { npc_id, name, .. } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    format!(
                                        "Gửi kết bạn hảo hữu qua RAM tới {name} (dwNpcID=0x{npc_id:08x}, 0 click đối phương)"
                                    ),
                                );
                            }
                            QuestAction::NativeInviteTeam { npc_id, name, .. } => {
                                self.log_hub.emit(
                                    Some(&ctx.device_id),
                                    &ctx.display_name,
                                    LogLevel::Info,
                                    LogCategory::Session,
                                    format!(
                                        "Mời tổ đội qua RAM tới {name} (dwNpcID=0x{npc_id:08x}, 0 click đối phương)"
                                    ),
                                );
                            }
                            _ => {}
                        }
                        record_action(
                            &mut recent_actions,
                            &mut last_action,
                            now_ms,
                            Some(&chosen_task_id),
                            action,
                        );
                    }
                }
                StepPlan::CloseDialog { dialog_id, reason } => {
                    if close_dialog_attempts >= 5 {
                        let detail = format!(
                            "Không thể đóng hộp thoại dialog_id={dialog_id} sau 5 nhịp liên tiếp ({reason})"
                        );
                        self.task_status_hub.set_status(
                            &ctx.device_id,
                            &chosen_task_id,
                            TaskRuntimeStatus::NeedsAttention,
                            Some(detail.clone()),
                        );
                        self.write_forensic_incident(
                            &ctx,
                            Some(&chosen_task_id),
                            Some("close_dialog_failed"),
                            "CLOSE_DIALOG_STUCK",
                            &detail,
                            &fingerprint,
                            &snapshot,
                            &recent_actions,
                            &recent_states,
                        )
                        .await;
                        return MissionExitReason::NeedsAttention(detail);
                    }
                    let attempt = close_dialog_attempts;
                    let dismiss_opt = if attempt == 0 {
                        crate::missions::kht2::common::world_navigator::find_safe_dismiss_option(
                            &snapshot,
                        )
                    } else {
                        None
                    };
                    let opens_info_page = dismiss_opt.is_some_and(|idx| {
                        crate::missions::kht2::common::world_navigator::dismiss_option_opens_info_page(
                            &snapshot, idx,
                        )
                    });
                    let close_act = dismiss_opt
                        .map(|option_index| QuestAction::SelectDialogOption {
                            dialog_id,
                            option_index,
                        })
                        .unwrap_or(QuestAction::CloseDialog { dialog_id, attempt });
                    close_dialog_attempts = close_dialog_attempts.saturating_add(1);
                    self.log_hub.emit(
                        Some(&ctx.device_id),
                        &ctx.display_name,
                        LogLevel::Info,
                        LogCategory::Session,
                        format!(
                            "[Đóng thoại] {reason} (dialog_id={dialog_id}, attempt={attempt})."
                        ),
                    );
                    // SPEC_19 Zero-Blind-Tap Guard: tuyệt đối cấm phát lệnh chạm màn hình cho
                    // `SelectDialogOption` / `CloseDialog` khi `active_dialog_id == None`, hoặc đóng lớp phủ khi đã đóng.
                    if let Some(block_reason) = guard_zero_blind_tap(&snapshot, &close_act) {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            format!("[Zero-Blind-Tap] Chặn lệnh chạm thừa: {block_reason}."),
                        );
                        last_step_was_wait = true;
                        if sleep_cancellable(
                            Duration::from_millis(80).min(self.config.tick_interval),
                            &cancel_token,
                        )
                        .await
                        {
                            self.task_status_hub
                                .mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        continue;
                    }
                    let exec_res = tokio::select! {
                        biased;
                        _ = cancel_token.cancelled() => {
                            self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                            self.save_checkpoint_note(&profile, Some(&chosen_task_id), "paused_during_action");
                            return MissionExitReason::CancelledByUser;
                        }
                        r = self.action_driver.execute_checked_action(&ctx.adb_serial, &snapshot, &close_act) => r,
                    };
                    if exec_res.is_ok()
                        && opens_info_page
                        && !sleep_cancellable(
                            Duration::from_millis(180).min(self.config.tick_interval),
                            &cancel_token,
                        )
                        .await
                    {
                        let _ = self
                            .action_driver
                            .execute_checked_action(&ctx.adb_serial, &snapshot,
                                &QuestAction::SelectDialogOption {
                                    dialog_id: atfarm_contracts::DIALOG_ID_TALK_ADVANCE,
                                    option_index: 0,
                                },
                            )
                            .await;
                    }
                    if let Err(err) = exec_res {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Warn,
                            LogCategory::Session,
                            format!("Lỗi đóng hộp thoại ({chosen_task_id}): {err}"),
                        );
                    } else {
                        last_step_was_wait = false;
                        last_wait_reason = None;
                        record_action(
                            &mut recent_actions,
                            &mut last_action,
                            now_ms,
                            Some(&chosen_task_id),
                            close_act,
                        );
                    }
                }
                StepPlan::WaitObserving { reason, wait_ms } => {
                    last_step_was_wait = true;
                    if last_wait_reason.as_deref() != Some(reason.as_str())
                        && (reason.contains("tổ đội") || reason.contains("WAIT_OBSERVING"))
                    {
                        self.log_hub.emit(
                            Some(&ctx.device_id),
                            &ctx.display_name,
                            LogLevel::Info,
                            LogCategory::Session,
                            &reason,
                        );
                        last_wait_reason = Some(reason);
                    }
                    let actual = if self.config.scale_backoff_ms_for_tests {
                        5
                    } else {
                        wait_ms
                    };
                    observed_wait_ms = Some(actual);
                }
                StepPlan::Completed => {
                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        &chosen_task_id,
                        TaskRuntimeStatus::Done,
                        Some("Hoàn tất".to_string()),
                    );
                }
                StepPlan::YieldToHigherPriority => {}
                StepPlan::EscalateUnknown {
                    reason_code,
                    detail,
                } => {
                    // Graceful Isolation (Section 3.3 & 5.4):
                    // If a single side quest Q_i hits unknown step, skip ONLY Q_i, write forensic pack, and continue!
                    if chosen_task_id == "nv-phu" {
                        if let Some(side_m) = snapshot
                            .active_missions
                            .iter()
                            .find(|m| SideQuestPlugin::is_side_mission_id(m.mission_id))
                        {
                            side_plugin.mark_mission_skipped(side_m.mission_id);
                            self.task_status_hub.set_status(
                                &ctx.device_id,
                                "nv-phu",
                                TaskRuntimeStatus::SkippedUnknown,
                                Some(format!("Bỏ qua NV phụ #{}: {detail}", side_m.mission_id)),
                            );
                            self.write_forensic_incident(
                                &ctx,
                                Some("nv-phu"),
                                Some(&format!("side_mission_{}", side_m.mission_id)),
                                &reason_code,
                                &detail,
                                &fingerprint,
                                &snapshot,
                                &recent_actions,
                                &recent_states,
                            )
                            .await;
                            continue;
                        }
                    }

                    self.task_status_hub.set_status(
                        &ctx.device_id,
                        &chosen_task_id,
                        TaskRuntimeStatus::NeedsAttention,
                        Some(detail.clone()),
                    );
                    self.write_forensic_incident(
                        &ctx,
                        Some(&chosen_task_id),
                        None,
                        &reason_code,
                        &detail,
                        &fingerprint,
                        &snapshot,
                        &recent_actions,
                        &recent_states,
                    )
                    .await;
                    return MissionExitReason::NeedsAttention(detail);
                }
            }

            // Optional social work follows successful task planning/execution.
            // Its receipt cannot replace the last world action or reset A* state.
            if party_opportunity && primary_succeeded {
                if let Some(plan) = extensions.plan(&ctx.device_id, &snapshot, &profile) {
                    let result = tokio::select! {
                        biased;
                        _ = cancel_token.cancelled() => {
                            self.task_status_hub.mark_running_tasks_paused(&ctx.device_id);
                            return MissionExitReason::CancelledByUser;
                        }
                        result = self.action_driver.execute_checked_action(
                            &ctx.adb_serial, &snapshot, &plan.action) => result,
                    };
                    crate::execution_audit::observe_dispatch(
                        &mut execution_audit, &snapshot, &plan.action, result.is_ok());
                    match result {
                        Ok(()) => self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                            LogLevel::Info, LogCategory::Session, plan.reason),
                        Err(error) => self.log_hub.emit(Some(&ctx.device_id), &ctx.display_name,
                            LogLevel::Warn, LogCategory::Session,
                            format!("[Tổ đội] Lệnh chưa thành công: {error}")),
                    };
                    let mut optional_action = None;
                    record_action(&mut recent_actions, &mut optional_action, now_ms,
                        active_task_id.as_deref(), plan.action);
                }
            }

            // =================================================================
            // 6. VERIFY / Tick Pacing (strictly cancellable <= 500ms, fast combat/loot)
            // =================================================================
            let tick_sleep = observed_wait_ms.map(Duration::from_millis).unwrap_or_else(|| last_action
                .as_ref()
                .map(|act| action_pacing_duration(act, self.config.tick_interval))
                .unwrap_or(self.config.tick_interval));
            if sleep_cancellable(tick_sleep, &cancel_token).await {
                self.task_status_hub
                    .mark_running_tasks_paused(&ctx.device_id);
                self.save_checkpoint_note(&profile, active_task_id.as_deref(), "paused_by_user");
                return MissionExitReason::CancelledByUser;
            }
        }
    }
}

/// Nhịp chờ sau mỗi hành động (`SPEC_18 Fast Dialog Pipeline`):
/// - `SelectDialogOption` / `CloseDialog`: tách riêng xuống `180 ms` (nằm gọn trong `180–250 ms`),
///   không dùng chung nhịp dài hơn của bước tương tác NPC hay di chuyển.
///
/// SPEC_19 Zero-Blind-Tap Guard: chặn tuyệt đối mọi lệnh chạm hộp thoại (`SelectDialogOption` / `CloseDialog`)
/// khi `WorldSnapshot.active_dialog_id == None` (đang ở màn hình `InGame` thường) hoặc đóng lớp phủ đã khép.
pub(crate) fn prepare_planned_action(snapshot: &WorldSnapshot, action: QuestAction) -> QuestAction {
    crate::missions::kht2::common::world_navigator::prepare_terrain_walk(snapshot,action)
}

pub fn guard_zero_blind_tap(snapshot: &WorldSnapshot, action: &QuestAction) -> Option<&'static str> {
    match action {
        QuestAction::SelectDialogOption { .. } if snapshot.active_dialog_id.is_none() => {
            Some("chặn SelectDialogOption khi active_dialog_id == None")
        }
        QuestAction::CloseDialog { .. } if snapshot.active_dialog_id.is_none() => {
            Some("chặn CloseDialog khi active_dialog_id == None")
        }
        QuestAction::CloseMapOverlay if !snapshot.is_map_overlay_open => {
            Some("chặn CloseMapOverlay khi is_map_overlay_open == false")
        }
        QuestAction::CloseBagOverlay if !snapshot.is_bag_open => {
            Some("chặn CloseBagOverlay khi is_bag_open == false")
        }
        QuestAction::TriggerQuestHyperlink { payload, .. }
            if payload == "close_shop" && !snapshot.ui_shop_open =>
        {
            Some("chặn close_shop khi ui_shop_open == false")
        }
        QuestAction::TriggerQuestHyperlink { payload, .. }
            if payload == "close_storebox" && !snapshot.ui_storebox_open =>
        {
            Some("chặn close_storebox khi ui_storebox_open == false")
        }
        QuestAction::NativeSelectNpc { npc_id, .. }
            if *npc_id > 0
                && snapshot
                    .nearby_players
                    .iter()
                    .any(|p| p.npc_id == *npc_id) =>
        {
            Some("chặn tương tác vào thực thể người chơi / sạp bày bán (m_Kind == Player)")
        }
        QuestAction::TapCombatTarget { norm_x, norm_y }
            if !crate::action_driver::is_safe_non_hud_tap_point(*norm_x, *norm_y) =>
        {
            Some("chặn TapCombatTarget rơi vào vùng nút HUD cố định")
        }
        _ => None,
    }
}

/// SPEC_20: Chiếu tọa độ bản đồ `(mob.pos_x - cur_x, mob.pos_y - cur_y)` sang điểm chạm an toàn
/// trong vùng sân chơi trung tâm (`960x540`, ngoài mọi nút HUD cố định).
/// Tuyệt đối không chạm sân chơi khi có bất kỳ người chơi / sạp bày bán (`nearby_players`)
/// trong bán kính `<= 8` ô quanh nhân vật hoặc quanh quái mục tiêu để tránh mở nhầm `Cửa hiệu`.
pub fn project_combat_target_point(snapshot: &WorldSnapshot, npc_id: u32) -> Option<(u32, u32)> {
    let (cur_x, cur_y) = (snapshot.pos_x?, snapshot.pos_y?);
    let mob = snapshot
        .nearby_monsters
        .iter()
        .find(|m| m.npc_id == npc_id && m.kind == 0 && m.hp > 0)?;
    let player_or_stall_nearby = snapshot.nearby_players.iter().any(|p| {
        let d_self = (p.pos_x - cur_x).abs().max((p.pos_y - cur_y).abs());
        let d_mob = (p.pos_x - mob.pos_x).abs().max((p.pos_y - mob.pos_y).abs());
        d_self <= 8 || d_mob <= 8
    });
    if player_or_stall_nearby {
        return None;
    }
    let dx = mob.pos_x - cur_x;
    let dy = mob.pos_y - cur_y;
    if dx.abs() + dy.abs() > 6 {
        return None;
    }
    // SPEC_24: Phép chiếu đẳng cự 1:1 của JX2 trên khung 960x540
    // (1 x_map = 256 mps_x, 1 y_map = 512 mps_y / 2 = 256 => ~38px/ô cả hai trục; tâm thân tại 480, 250).
    let sx = 480 + dx * 38;
    let sy = 250 + dy * 38;
    if !(180..=780).contains(&sx) || !(120..=365).contains(&sy) {
        return None;
    }
    let (ux, uy) = (sx as u32, sy as u32);
    crate::action_driver::is_safe_non_hud_tap_point(ux, uy).then_some((ux, uy))
}

pub fn action_pacing_duration(action: &QuestAction, default_tick: Duration) -> Duration {
    let target_ms = match action {
        QuestAction::NativePickupBurst { .. } | QuestAction::NativePickupObj { .. } => 100,
        QuestAction::NativeSelectNpc { .. }
        | QuestAction::NativeBasicAttack
        | QuestAction::NativeAttackBurst { .. }
        | QuestAction::TapCombatTarget { .. }
        | QuestAction::NativeSetShortcutSkill { .. } => 140,
        QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. }
        | QuestAction::NativeNavigateToMps { .. } | QuestAction::NudgeMove { .. } => 120,
        QuestAction::SelectDialogOption { .. }
        | QuestAction::CloseDialog { .. }
        | QuestAction::CloseMapOverlay
        | QuestAction::CloseBagOverlay
        | QuestAction::ToggleSkillWheel => 180,
        QuestAction::NativeUseItem { .. }
        | QuestAction::NativeBuyItem { .. }
        | QuestAction::NativeSellItem { .. }
        | QuestAction::NativeSellItemStack { .. }
        | QuestAction::NativeMeditate => 200,
        QuestAction::RespawnInTown
        | QuestAction::NativeInteractNearest
        | QuestAction::ToggleHorse
        | QuestAction::SetPkMode { .. } => 260,
        _ => return default_tick,
    };
    default_tick.min(Duration::from_millis(target_ms))
}

/// SPEC_19: Bộ khóa chống bấm đúp theo `dialog_signature` cho các trang thoại nhận nhiệm vụ.
/// Sau khi phát `SelectDialogOption` trên nút nhận nhiệm vụ, bắt buộc chờ `dialog_signature` thay đổi hoàn toàn
/// (hoặc hộp thoại đóng) mới cho phép phát nhịp chọn kế tiếp.
#[derive(Debug, Default)]
pub struct DialogSignatureGuard {
    locked_accept_sig: Option<u64>,
}

impl DialogSignatureGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn should_allow_select(&mut self, snapshot: &WorldSnapshot, option_index: u8) -> bool {
        if snapshot.active_dialog_id.is_none() {
            self.locked_accept_sig = None;
            return false;
        }
        let sig = compute_dialog_signature(snapshot);
        if self.locked_accept_sig == Some(sig) {
            return false;
        }
        if is_quest_accept_dialog_option(snapshot, option_index) {
            self.locked_accept_sig = Some(sig);
        } else {
            self.locked_accept_sig = None;
        }
        true
    }

    pub fn observe_snapshot(&mut self, snapshot: &WorldSnapshot) {
        if snapshot.active_dialog_id.is_none() {
            self.locked_accept_sig = None;
        } else if let Some(prev) = self.locked_accept_sig {
            if compute_dialog_signature(snapshot) != prev {
                self.locked_accept_sig = None;
            }
        }
    }
}

/// SPEC_19: Chữ ký bất biến của trang thoại hiện tại (`hash(active_dialog_id, dialog_text, dialog_options)`)
/// dùng để chống bấm đúp cùng một trang thoại nhận nhiệm vụ (chờ `dialog_signature` đổi hẳn mới phát nhịp kế).
pub fn compute_dialog_signature(snapshot: &WorldSnapshot) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    if let Some(did) = snapshot.active_dialog_id {
        for b in did.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
    }
    if let Some(ref txt) = snapshot.dialog_text {
        for b in txt.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
    }
    for opt in &snapshot.dialog_options {
        h ^= 0xff;
        h = h.wrapping_mul(0x1000_0000_01b3);
        for b in opt.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
    }
    h
}

/// Trả về `true` nếu lựa chọn tại `option_index` là nút nhận nhiệm vụ cần khóa chống bấm đúp theo `dialog_signature`.
pub fn is_quest_accept_dialog_option(snapshot: &WorldSnapshot, option_index: u8) -> bool {
    snapshot
        .dialog_options
        .get(usize::from(option_index))
        .map(|o| {
            let n = crate::missions::kht2::common::npc_quiz_solver::normalize_quiz_text(o);
            n.contains("đồng ý nhận và đưa đến nơi làm nhiệm vụ")
                || n.contains("đưa ta đến nơi làm nhiệm vụ")
                || n.contains("đồng ý nhận nhiệm vụ")
                || n.contains("tiếp nhận nhiệm vụ sư môn mới")
        })
        .unwrap_or(false)
}

fn dialog_dispatch_signature(
    snapshot: &WorldSnapshot,
    dialog_id: u32,
    option_index: u8,
) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in dialog_id.to_le_bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h ^= u64::from(option_index);
    h = h.wrapping_mul(0x1000_0000_01b3);
    if let Some(ref txt) = snapshot.dialog_text {
        for b in txt.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
    }
    for opt in &snapshot.dialog_options {
        h ^= 0xff;
        h = h.wrapping_mul(0x1000_0000_01b3);
        for b in opt.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x1000_0000_01b3);
        }
    }
    h
}

fn format_route_hops_str(cur_map: u32, dest_map: u32, hops: &[(u32, String, String)]) -> String {
    if hops.is_empty() {
        return format!("Map {cur_map} -> Map {dest_map}");
    }
    let mut parts = vec![format!("Map {cur_map}")];
    for (mid, mname, rtype) in hops {
        parts.push(format!("{mname} ({mid}, {rtype})"));
    }
    parts.join(" -> ")
}

fn push_bounded<T>(q: &mut VecDeque<T>, max_len: usize, item: T) {
    if q.len() >= max_len {
        q.pop_front();
    }
    q.push_back(item);
}

fn is_unknown_dialog_rejection(error: &str) -> bool {
    error.contains("MSGSEL_LABEL_NOT_WHITELISTED")
}

fn is_combat_identity_rejection(error: &str) -> bool {
    error.contains("COMBAT_TARGET_REJECTED:")
        && (error.contains("map/subworld changed") || error.contains("dwID/kind/template changed"))
}

fn is_native_bridge_failure(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("no module named 'frida'")
        || lower.contains("native bridge")
        || lower.contains("kht2_native_bridge.py")
        || lower.contains("game process ")
}

fn should_skip_oscillation(
    snapshot: &WorldSnapshot,
    last_action: Option<&QuestAction>,
    last_step_was_wait: bool,
) -> bool {
    snapshot.is_moving
        || snapshot.is_meditating
        || last_step_was_wait
        || matches!(
            last_action,
            Some(
                QuestAction::NativeWalkTo { .. }
                    | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }
                    | QuestAction::NudgeMove { .. }
                    | QuestAction::NativeSelectNpc { .. }
                    | QuestAction::NativeBasicAttack
                    | QuestAction::NativeAttackBurst { .. }
                    | QuestAction::NativePickupObj { .. }
                    | QuestAction::NativePickupBurst { .. }
                    | QuestAction::ObserveOnly { .. }
                    | QuestAction::NativeUseItem { .. }
                    | QuestAction::NativeMeditate
                    | QuestAction::CloseDialog { attempt: 0..=2, .. }
            )
        )
}

fn record_action(
    recent_actions: &mut VecDeque<ForensicActionEntry>,
    last_action: &mut Option<QuestAction>,
    timestamp_ms: u64,
    task_id: Option<&str>,
    action: QuestAction,
) {
    *last_action = Some(action.clone());
    push_bounded(
        recent_actions,
        50,
        ForensicActionEntry {
            timestamp_ms,
            task_id: task_id.map(String::from),
            action,
        },
    );
}

fn parse_ld_index(device_id: &str) -> u32 {
    device_id
        .strip_prefix("ld-")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
}

async fn sleep_cancellable(dur: Duration, cancel_token: &CancellationToken) -> bool {
    if dur.is_zero() {
        return cancel_token.is_cancelled();
    }
    tokio::select! {
        biased;
        _ = cancel_token.cancelled() => true,
        _ = tokio::time::sleep(dur) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_driver::MockActionDriver;
    use atfarm_contracts::{ActiveMission, InstanceTaskToggle, PkMode};
    use atfarm_diagnostics::DeviceLogHubConfig;
    use std::collections::HashSet;
    use std::time::Instant;
    use tempfile::TempDir;

    #[tokio::test]
    async fn u204_unknown_dialog_dispatch_stops_on_first_rejection() {
        struct RejectDialog(std::sync::atomic::AtomicUsize);
        #[async_trait::async_trait]
        impl DeviceActionDriver for RejectDialog {
            async fn execute_action(&self, _: &str, _: &QuestAction) -> Result<(), String> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Err("MSGSEL_LABEL_NOT_WHITELISTED".into())
            }
        }
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(RejectDialog(std::sync::atomic::AtomicUsize::new(0)));
        let (engine, store, _, _) = make_engine(&tmp, driver.clone(), Some(10), 10);
        save_profile(&store, "ld-1", &["nv-phu"], serde_json::json!({}));
        let provider = Arc::new(ReplayProvider::new(vec![base_in_game_snap(10, 10_000)]));
        let result = engine.run_in_game(make_ctx("ld-1", "emu-1"), provider,
            CancellationToken::new()).await;
        assert!(matches!(result, MissionExitReason::NeedsAttention(ref reason)
            if reason == "MSGSEL_LABEL_NOT_WHITELISTED"), "{result:?}");
        assert_eq!(driver.0.load(std::sync::atomic::Ordering::SeqCst), 1);
        let packs = engine.forensic_writer.list_pack_dirs();
        assert_eq!(packs.len(), 1);
    }

    struct ReplayProvider {
        steps: Mutex<VecDeque<WorldSnapshot>>,
        last: Mutex<Option<WorldSnapshot>>,
        delay: Duration,
    }

    impl ReplayProvider {
        fn new(steps: Vec<WorldSnapshot>) -> Self {
            Self {
                steps: Mutex::new(steps.into()),
                last: Mutex::new(None),
                delay: Duration::ZERO,
            }
        }

        fn with_delay(mut self, delay: Duration) -> Self {
            self.delay = delay;
            self
        }
    }

    #[async_trait]
    impl GameStateProvider for ReplayProvider {
        async fn read_snapshot(&self) -> Result<WorldSnapshot, String> {
            if !self.delay.is_zero() {
                tokio::time::sleep(self.delay).await;
            }
            let next = self.steps.lock().unwrap().pop_front();
            if let Some(s) = next {
                *self.last.lock().unwrap() = Some(s.clone());
                Ok(s)
            } else {
                self.last
                    .lock()
                    .unwrap()
                    .clone()
                    .ok_or_else(|| "Empty replay".to_string())
            }
        }
    }

    fn base_in_game_snap(level: u32, ts_ms: u64) -> WorldSnapshot {
        let mut s = WorldSnapshot::empty(2500, 0xcb19_d000, true, ts_ms);
        s.integrity_ok = true;
        s.screen = ScreenState::InGame;
        s.role_name = Some("VoDang01".to_string());
        s.level = Some(level);
        s.hp = Some(500);
        s.hp_max = Some(500);
        s.mp = Some(300);
        s.mp_max = Some(300);
        s.map_id = Some(101);
        s.pos_x = Some(100);
        s.pos_y = Some(100);
        s.pk_mode = Some(PkMode::LuyenCong);
        s.durability_min_pct = Some(95);
        s.has_free_buff = Some(true);
        s
    }

    fn save_profile(
        store: &InstanceStore,
        device_id: &str,
        enabled_tasks: &[&str],
        extensions: serde_json::Value,
    ) {
        let ld_index = parse_ld_index(device_id);
        let profile = InstanceProfile {
            schema_version: 1,
            app_id: "kht2".to_string(),
            device_id: device_id.to_string(),
            ld_index,
            display_name: format!("LDPlayer-{ld_index}"),
            enabled: true,
            tasks: enabled_tasks
                .iter()
                .map(|id| InstanceTaskToggle {
                    task_id: (*id).to_string(),
                    enabled: true,
                    status: "NOT_STARTED".to_string(),
                })
                .collect(),
            extensions,
        };
        store.save(&profile).unwrap();
    }

    fn make_ctx(device_id: &str, serial: &str) -> GameSessionContext {
        GameSessionContext {
            app_id: "kht2".to_string(),
            device_id: device_id.to_string(),
            display_name: device_id.to_string(),
            adb_serial: serial.to_string(),
            pid: 2500,
            lib_base_va: 0xcb19_d000,
            lib_sha256: "5707deb382eb6979af03504d5238dc7deb866385b4ae38d7637bf1cc6b219b5c"
                .to_string(),
        }
    }

    fn make_engine(
        tmp: &TempDir,
        driver: Arc<dyn DeviceActionDriver>,
        max_ticks: Option<u64>,
        max_forensics: usize,
    ) -> (
        QuestEngineMissionHook,
        InstanceStore,
        TaskStatusHub,
        DeviceLogHub,
    ) {
        let store = InstanceStore::new(tmp.path().join("profiles"));
        let log_hub = DeviceLogHub::new(DeviceLogHubConfig {
            logs_dir: tmp.path().join("logs"),
            ..Default::default()
        });
        let status_hub = TaskStatusHub::new();
        let forensic = ForensicPackWriter::with_limits(
            tmp.path().join("diagnostics").join("unknown"),
            max_forensics,
            500 * 1024 * 1024,
        );
        let engine = QuestEngineMissionHook::new(
            QuestEngineConfig {
                tick_interval: Duration::from_millis(2),
                max_ticks,
                scale_backoff_ms_for_tests: true,
            },
            store.clone(),
            log_hub.clone(),
            status_hub.clone(),
            driver,
            forensic,
            None,
        );
        (engine, store, status_hub, log_hub)
    }

    #[tokio::test]
    async fn u19_progress_probe_already_done_marks_done_zero_actions_and_advances() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, status_hub, _) = make_engine(&tmp, driver.clone(), Some(1), 10);

        save_profile(
            &store,
            "ld-1",
            &["nv-chinhtuyen", "nv-phu"],
            serde_json::json!({ "main_quest": { "stop_at_level": 10 } }),
        );

        // Character already Lv.10 -> nv-chinhtuyen AlreadyDone (0 actions for main), advances to nv-phu!
        let snap = base_in_game_snap(10, 10_000);
        let provider = Arc::new(ReplayProvider::new(vec![snap]));
        let _ = engine
            .run_in_game(
                make_ctx("ld-1", "emu-1"),
                provider,
                CancellationToken::new(),
            )
            .await;

        let statuses = status_hub.get_device_statuses("ld-1");
        let main_st = statuses
            .iter()
            .find(|s| s.task_id == "nv-chinhtuyen")
            .unwrap();
        assert_eq!(main_st.status, TaskRuntimeStatus::Done);

        let acts = driver.recorded_for_serial("emu-1");
        assert_eq!(acts.len(), 1);
        match &acts[0] {
            QuestAction::TriggerQuestHyperlink { mission_id, .. } => {
                assert!(SideQuestPlugin::is_side_mission_id(*mission_id));
            }
            other => panic!("Expected side quest hyperlink, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn u20_level_gate_handoff_between_main_and_side_quest() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, status_hub, _) = make_engine(&tmp, driver.clone(), Some(2), 10);

        save_profile(
            &store,
            "ld-1",
            &["nv-chinhtuyen", "nv-phu"],
            serde_json::json!({}),
        );

        // Tick 1: Completed main 1001, next is 1002 (requires Lv.5), character is Lv.4 -> handoff to nv-phu!
        let mut s1 = base_in_game_snap(4, 10_000);
        s1.completed_mission_ids.insert(1001);

        // Tick 2: Character leveled up to Lv.5 -> nv-chinhtuyen immediately reclaims priority!
        let mut s2 = base_in_game_snap(5, 11_000);
        s2.completed_mission_ids.insert(1001);

        let provider = Arc::new(ReplayProvider::new(vec![s1, s2]));
        let _ = engine
            .run_in_game(
                make_ctx("ld-1", "emu-1"),
                provider,
                CancellationToken::new(),
            )
            .await;

        let acts = driver.recorded_for_serial("emu-1");
        assert_eq!(acts.len(), 2);
        match (&acts[0], &acts[1]) {
            (
                QuestAction::TriggerQuestHyperlink { mission_id: m1, .. },
                QuestAction::TriggerQuestHyperlink { mission_id: m2, .. },
            ) => {
                assert!(
                    SideQuestPlugin::is_side_mission_id(*m1),
                    "Tick 1 must run side quest"
                );
                assert_eq!(
                    *m2, 1002,
                    "Tick 2 must return immediately to main quest 1002"
                );
            }
            other => panic!("Unexpected actions: {other:?}"),
        }
        let main_st = status_hub
            .get_device_statuses("ld-1")
            .into_iter()
            .find(|s| s.task_id == "nv-chinhtuyen")
            .unwrap();
        assert_eq!(main_st.status, TaskRuntimeStatus::Running);
    }

    #[tokio::test]
    async fn u21_per_account_config_isolation_in_parallel_workers() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, _, _) = make_engine(&tmp, driver.clone(), Some(1), 10);
        let engine = Arc::new(engine);

        // ld-0: auto_allocate_stats = true (STR=5), force_peace_pk = false
        save_profile(
            &store,
            "ld-0",
            &["nv-chinhtuyen"],
            serde_json::json!({
                "utilities": {
                    "force_peace_pk": false,
                    "auto_allocate_stats": true,
                    "stat_str": 5
                }
            }),
        );
        // ld-1: force_peace_pk = true, auto_allocate_stats = false
        save_profile(
            &store,
            "ld-1",
            &["nv-chinhtuyen"],
            serde_json::json!({
                "utilities": {
                    "force_peace_pk": true,
                    "auto_allocate_stats": false
                }
            }),
        );

        let mut snap0 = base_in_game_snap(5, 10_000);
        snap0.pk_mode = Some(PkMode::Fight);
        snap0.stat_points_free = Some(5);

        let mut snap1 = base_in_game_snap(5, 10_000);
        snap1.pk_mode = Some(PkMode::Fight);
        snap1.stat_points_free = Some(5);

        let e0 = engine.clone();
        let e1 = engine.clone();
        let h0 = tokio::spawn(async move {
            e0.run_in_game(
                make_ctx("ld-0", "emu-0"),
                Arc::new(ReplayProvider::new(vec![snap0])),
                CancellationToken::new(),
            )
            .await
        });
        let h1 = tokio::spawn(async move {
            e1.run_in_game(
                make_ctx("ld-1", "emu-1"),
                Arc::new(ReplayProvider::new(vec![snap1])),
                CancellationToken::new(),
            )
            .await
        });
        let _ = tokio::join!(h0, h1);

        let acts0 = driver.recorded_for_serial("emu-0");
        let acts1 = driver.recorded_for_serial("emu-1");
        assert_eq!(
            acts0,
            vec![QuestAction::AllocateStats {
                str_pts: 5,
                int_pts: 0,
                vit_pts: 0,
                agi_pts: 0,
                dex_pts: 0,
            }]
        );
        assert_eq!(
            acts1,
            vec![QuestAction::SetPkMode {
                mode: PkMode::LuyenCong
            }]
        );
    }

    #[tokio::test]
    async fn u22_interrupt_guards_g1_g3_g4_push_pop_context() {
        let mut guards = GuardPipeline::new();
        let util = InstanceUtilityConfig {
            auto_repair: true,
            repair_durability_pct: 10,
            force_peace_pk: true,
            emergency_potion_enabled: true,
            hp_potion_threshold_pct: 50,
            ..Default::default()
        };

        // G1: HP 30% in combat -> emergency HP potion
        let mut s_hp = base_in_game_snap(10, 1000);
        s_hp.in_combat = true;
        s_hp.hp = Some(150);
        s_hp.hp_max = Some(500);
        s_hp.bag_items.push(atfarm_contracts::BagItemSnapshot {
            n_idx: 11, place: 2, count: 3, name: "Kim Sáng Tán".into(),
            ..Default::default()
        });
        let t1 = guards
            .evaluate(&s_hp, &util, Some("nv-chinhtuyen"), 1000)
            .unwrap();
        assert_eq!(t1.kind, GuardKind::G1EmergencyPotion);
        assert_eq!(t1.action, Some(QuestAction::NativeUseItem { n_idx: 11 }));
        s_hp.bag_items.clear();
        assert!(guards.evaluate(&s_hp, &util, Some("nv-chinhtuyen"), 2300).is_none());

        // G3: PK != LuyenCong -> SetPkMode(LuyenCong) (SPEC_10 default)
        let mut s_pk = base_in_game_snap(10, 2500);
        s_pk.pk_mode = Some(PkMode::Slaughter);
        let t3 = guards
            .evaluate(&s_pk, &util, Some("nv-chinhtuyen"), 2500)
            .unwrap();
        assert_eq!(t3.kind, GuardKind::G3PkPeace);
        assert_eq!(
            t3.action,
            Some(QuestAction::SetPkMode {
                mode: PkMode::LuyenCong
            })
        );

        // G4: Durability 5% < 10% -> Push context -> ReturnToTown -> RepairEquipment -> Pop on restore
        let mut s_dur = base_in_game_snap(10, 4000);
        s_dur.durability_min_pct = Some(5);
        s_dur.gold = Some(1_000);
        s_dur.cash = Some(1_000);
        s_dur.bag_items.push(atfarm_contracts::BagItemSnapshot { place: 1,
            repair: Some(atfarm_contracts::RepairItemFacts { max_dur:100, cur_dur:5,
                base_price:100, factor:0, genre:0, detail:1, children_absent_verified:true }),
            ..Default::default() });
        s_dur.active_missions.push(ActiveMission {
            mission_id: 1002,
            step_id: Some(3),
            progress_current: 1,
            progress_target: 5,
            hyperlink_payload: Some("quest:main:1002".to_string()),
        });
        let t4a = guards
            .evaluate(&s_dur, &util, Some("nv-chinhtuyen"), 4000)
            .unwrap();
        assert_eq!(t4a.kind, GuardKind::G4DurabilitySupply);
        assert_eq!(t4a.action, Some(QuestAction::ReturnToTown));
        assert_eq!(guards.paused_context_depth(), 1);
        assert_eq!(
            guards.current_paused_context().unwrap().mission_id,
            Some(1002)
        );

        let t4b = guards
            .evaluate(&s_dur, &util, Some("nv-chinhtuyen"), 5000)
            .unwrap();
        assert!(matches!(t4b.action, Some(QuestAction::NativeRepairItem { maximum_quote: 95, .. })));

        // Durability restored to 100% -> context popped cleanly, returns None so quest resumes!
        let mut s_ok = s_dur.clone();
        s_ok.durability_min_pct = Some(100);
        assert!(guards
            .evaluate(&s_ok, &util, Some("nv-chinhtuyen"), 6000)
            .is_none());
        assert_eq!(guards.paused_context_depth(), 0);
    }

    #[tokio::test]
    async fn u23_death_recovery_and_anti_death_loop() {
        let mut death_flow = DeathRecoveryFlow::new();
        let util = InstanceUtilityConfig::default();

        let mut dead_snap = base_in_game_snap(12, 10_000);
        dead_snap.is_dead = true;
        dead_snap.hp = Some(0);
        dead_snap.active_missions.push(ActiveMission {
            mission_id: 2005,
            step_id: Some(2),
            progress_current: 0,
            progress_target: 1,
            hyperlink_payload: None,
        });

        // Death 1 -> RespawnInTown
        let (d1, _) = death_flow.handle_death(&dead_snap, "nv-phu", true, &util, 10_000);
        assert_eq!(d1, DeathDecision::RespawnInTown { death_count_10m: 1 });
        death_flow.on_alive();

        // Death 2 -> RespawnInTown
        let (d2, _) = death_flow.handle_death(&dead_snap, "nv-phu", true, &util, 30_000);
        assert_eq!(d2, DeathDecision::RespawnInTown { death_count_10m: 2 });
        death_flow.on_alive();

        // Death 3 within 10 minutes on same step -> Anti-Death-Loop skips side quest 2005
        let (d3, ev3) = death_flow.handle_death(&dead_snap, "nv-phu", true, &util, 60_000);
        assert_eq!(
            d3,
            DeathDecision::SkipSideQuestTooHard {
                mission_id: 2005,
                death_count_10m: 3
            }
        );
        assert!(ev3.is_some());

        // Main quest without safe exp provider on 3rd death -> NeedsAttention
        let mut main_flow = DeathRecoveryFlow::new();
        for t in [10_000u64, 20_000, 30_000] {
            let (dec, _) = main_flow.handle_death(&dead_snap, "nv-chinhtuyen", false, &util, t);
            if t == 30_000 {
                assert!(matches!(dec, DeathDecision::StopNeedsAttention { .. }));
            }
            main_flow.on_alive();
        }
    }

    #[tokio::test]
    async fn u24_network_recovery_backoff_jitter_and_duplicate_login_guard() {
        let mut net = NetworkRecoveryFlow::new();

        // Backoff + jitter strictly within [3s..7s], [6s..10s], [12s..16s], ..., capped at [60s..64s]
        let b1 = NetworkRecoveryFlow::compute_backoff_ms("ld-1", 1);
        let b2 = NetworkRecoveryFlow::compute_backoff_ms("ld-1", 2);
        let b5 = NetworkRecoveryFlow::compute_backoff_ms("ld-1", 5);
        assert!((3_000..7_000).contains(&b1));
        assert!((6_000..10_000).contains(&b2));
        assert!((48_000..52_000).contains(&b5));
        assert_ne!(
            NetworkRecoveryFlow::compute_backoff_ms("ld-0", 1),
            NetworkRecoveryFlow::compute_backoff_ms("ld-1", 1)
        );

        // Disconnected sequence: 1..=2 retry in-game, 3..=5 restart process, 6 -> NeedsAttention
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::DisconnectedModal).0,
            NetworkDecision::RetryInGameAfterBackoff { attempt: 1, .. }
        ));
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::DisconnectedModal).0,
            NetworkDecision::RetryInGameAfterBackoff { attempt: 2, .. }
        ));
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::DisconnectedModal).0,
            NetworkDecision::TriggerProcessRestart { attempt: 3, .. }
        ));
        let _ = net.handle_screen("ld-1", &ScreenState::DisconnectedModal);
        let _ = net.handle_screen("ld-1", &ScreenState::DisconnectedModal);
        assert!(matches!(
            net.handle_screen("ld-1", &ScreenState::DisconnectedModal).0,
            NetworkDecision::StopNeedsAttention { .. }
        ));

        // DuplicateLoginModal inside engine -> immediate NeedsAttention, 0 actions sent
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, _, _) = make_engine(&tmp, driver.clone(), Some(5), 10);
        save_profile(&store, "ld-1", &["nv-chinhtuyen"], serde_json::json!({}));

        let mut dup = base_in_game_snap(10, 10_000);
        dup.screen = ScreenState::DuplicateLoginModal;
        let exit = engine
            .run_in_game(
                make_ctx("ld-1", "emu-1"),
                Arc::new(ReplayProvider::new(vec![dup])),
                CancellationToken::new(),
            )
            .await;
        assert!(matches!(exit, MissionExitReason::NeedsAttention(_)));
        assert_eq!(driver.recorded_actions().len(), 0);
    }

    #[tokio::test]
    async fn u25_spatial_stuck_4_levels_and_state_oscillation_detection() {
        let mut watchdog = StuckWatchdog::new();
        let mut s = base_in_game_snap(10, 0);
        s.is_moving = true;
        s.pos_x = Some(150);
        s.pos_y = Some(200);
        s.active_missions.push(ActiveMission {
            mission_id: 1002,
            step_id: Some(1),
            progress_current: 0,
            progress_target: 1,
            hyperlink_payload: Some("quest:main:1002".to_string()),
        });

        assert_eq!(watchdog.observe(&s, 0).0, StuckDecision::NotStuck);
        assert_eq!(watchdog.observe(&s, 5_000).0, StuckDecision::NotStuck);
        // Level 1 at 8s
        assert!(matches!(
            watchdog.observe(&s, 8_000).0,
            StuckDecision::Level1ReTriggerHyperlink {
                mission_id: 1002,
                ..
            }
        ));
        // Level 2a (90 deg) at 16s
        assert_eq!(
            watchdog.observe(&s, 16_000).0,
            StuckDecision::Level2NudgeMove {
                angle_deg: 90,
                duration_ms: 1500
            }
        );
        // Level 2b (180 deg) at 24s
        assert_eq!(
            watchdog.observe(&s, 24_000).0,
            StuckDecision::Level2NudgeMove {
                angle_deg: 180,
                duration_ms: 1500
            }
        );
        // Level 3 (ReturnToTown) at 32s
        assert_eq!(
            watchdog.observe(&s, 32_000).0,
            StuckDecision::Level3ReturnToTown
        );
        // Level 4 (EscalateUnknown) at 40s
        assert!(matches!(
            watchdog.observe(&s, 40_000).0,
            StuckDecision::Level4EscalateUnknown { .. }
        ));

        // A stale movement bit during the revive sheet must never enter the
        // spatial escalation ladder.
        let mut revive = s.clone();
        revive.is_dead = true;
        revive.is_revive_modal_open = true;
        assert_eq!(watchdog.observe(&revive, 48_000).0, StuckDecision::NotStuck);
        assert_eq!(watchdog.observe(&revive, 56_000).0, StuckDecision::NotStuck);

        // Oscillation detector: period-2 cycle repeating 5 times without progress change
        let mut osc = OscillationDetector::default();
        let a1 = QuestAction::TriggerQuestHyperlink {
            mission_id: 1002,
            payload: "p1".to_string(),
        };
        let a2 = QuestAction::SelectDialogOption {
            dialog_id: 5002,
            option_index: 0,
        };
        let mut detected = None;
        for i in 0..10 {
            let act = if i % 2 == 0 { &a1 } else { &a2 };
            let (_, ev) = osc.observe(&s, Some(act));
            if ev.is_some() {
                detected = ev;
                break;
            }
        }
        assert!(
            detected.is_some(),
            "OscillationDetector must detect 5x period-2 loop"
        );
    }

    #[test]
    fn spec09_repeated_portal_combat_and_loot_actions_do_not_trip_ui_oscillation() {
        let mut snapshot = base_in_game_snap(10, 1_000);
        snapshot.map_id = Some(205);
        snapshot.pos_x = Some(195);
        snapshot.pos_y = Some(184);
        snapshot.is_moving = false;
        snapshot.active_missions.push(ActiveMission {
            mission_id: 1827,
            step_id: Some(1),
            progress_current: 9,
            progress_target: 10,
            hyperlink_payload: Some("quest:side:1827:mo_ruong_chua_do".to_string()),
        });

        let streaming_actions = [
            QuestAction::NativeWalkTo {
                x_map: 195,
                y_map: 178,
            },
            QuestAction::NativeSelectNpc {
                npc_id: 0x1234,
                npc_index: 7,
            },
            QuestAction::NativeAttackBurst {
                repeats: 4,
                interval_ms: 200,
            },
            QuestAction::NativePickupBurst {
                obj_id: 0x5678,
                obj_index: 3,
                repeats: 3,
                interval_ms: 120,
            },
            QuestAction::ObserveOnly { wait_ms: 120 },
        ];

        let mut detector = OscillationDetector::default();
        for action in &streaming_actions {
            for tick in 0..10 {
                snapshot.captured_at_ms = 1_000 + tick * 200;
                let event = if should_skip_oscillation(&snapshot, Some(action), false) {
                    detector.clear();
                    None
                } else {
                    detector.observe(&snapshot, Some(action)).1
                };
                assert!(
                    event.is_none(),
                    "Hành động dòng liên tục {action:?} không được tạo false oscillation"
                );
            }
        }

        let hyperlink = QuestAction::TriggerQuestHyperlink {
            mission_id: 1827,
            payload: "quest:side:1827:mo_ruong_chua_do".to_string(),
        };
        assert!(
            !should_skip_oscillation(&snapshot, Some(&hyperlink), false),
            "Chu kỳ UI/hyperlink thật vẫn phải đi qua OscillationDetector"
        );
    }

    #[tokio::test]
    async fn u26_unknown_state_5_layers_zero_blind_clicks_and_forensic_rotation() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, _, _) = make_engine(&tmp, driver.clone(), Some(5), 2);
        save_profile(&store, "ld-1", &["nv-chinhtuyen"], serde_json::json!({}));

        // Run 3 distinct unknown dialog incidents -> verify 0 blind clicks & rotation keeps max 2 packs
        for i in 1..=3u32 {
            let mut s = base_in_game_snap(10, 10_000 + u64::from(i) * 1000);
            s.active_dialog_id = Some(99_000 + i);
            let exit = engine
                .run_in_game(
                    make_ctx("ld-1", "emu-1"),
                    Arc::new(ReplayProvider::new(vec![s])),
                    CancellationToken::new(),
                )
                .await;
            assert!(matches!(exit, MissionExitReason::NeedsAttention(_)));
        }

        // Strict Fail-Closed Containment: ZERO blind clicks ever executed
        assert_eq!(driver.recorded_actions().len(), 0);

        let packs = engine.forensic_writer().list_pack_dirs();
        assert_eq!(
            packs.len(),
            2,
            "Forensic rotation must keep at most 2 packs"
        );
        for dir in packs {
            assert!(dir.join("incident.json").exists());
            assert!(dir.join("world_snapshot.json").exists());
            assert!(dir.join("ring_buffer.json").exists());
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3,
                "Text-only forensic pack contains exactly the three JSON records");
        }
    }

    #[tokio::test]
    async fn main_objectives_checkpoint_precedes_unknown_exit_without_game_actions() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, _, _) = make_engine(&tmp, driver.clone(), Some(3), 2);
        save_profile(&store, "ld-1", &["nv-chinhtuyen"], serde_json::json!({}));
        let sqlite = atfarm_store::SqliteStore::open_in_memory(tmp.path()).unwrap();
        let engine = engine.with_quest_store(sqlite);
        let mut snapshot = base_in_game_snap(19, 10_000);
        snapshot.map_id = Some(350);
        snapshot.pending_mission_progress = vec![741];
        snapshot.inventory_observed_at_ms = Some(10_000);
        snapshot.exp = Some(1446);
        snapshot.exp_next_level = Some(15000);
        snapshot.stat_points_free = Some(0);
        snapshot.skill_wheel_open = Some(false);
        let exit = engine.run_in_game(make_ctx("ld-1", "emu-1"),
            Arc::new(ReplayProvider::new(vec![snapshot])), CancellationToken::new()).await;
        assert!(matches!(exit, MissionExitReason::NeedsAttention(ref reason)
            if reason.contains("Task 741")), "{exit:?}");
        assert!(driver.recorded_actions().is_empty(), "{:?}", driver.recorded_actions());
        let packs = engine.forensic_writer().list_pack_dirs();
        assert_eq!(packs.len(), 1);
        let snapshot: WorldSnapshot = serde_json::from_str(
            &std::fs::read_to_string(packs[0].join("world_snapshot.json")).unwrap()).unwrap();
        let state = snapshot.main_quest.unwrap();
        assert_eq!(state.objectives[0].current, None);
        assert_eq!(state.checkpoint_saved_at_ms, Some(10_000));
    }

    #[tokio::test]
    async fn u27_pause_sla_under_500ms_during_quest_engine_loop() {
        let tmp = TempDir::new().unwrap();
        let driver = Arc::new(MockActionDriver::new());
        let (engine, store, status_hub, _) = make_engine(&tmp, driver, None, 10);
        let engine = Arc::new(engine);
        save_profile(&store, "ld-1", &["nv-chinhtuyen"], serde_json::json!({}));

        let slow_provider = Arc::new(
            ReplayProvider::new(vec![base_in_game_snap(5, 10_000)])
                .with_delay(Duration::from_secs(10)),
        );
        let cancel = CancellationToken::new();
        let cancel_clone = cancel.clone();
        let eng_clone = engine.clone();
        let handle = tokio::spawn(async move {
            eng_clone
                .run_in_game(make_ctx("ld-1", "emu-1"), slow_provider, cancel_clone)
                .await
        });

        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(engine.is_running("ld-1"));
        let t0 = Instant::now();
        cancel.cancel();
        let res = handle.await.unwrap();
        let elapsed = t0.elapsed();

        assert_eq!(res, MissionExitReason::CancelledByUser);
        assert!(!engine.is_running("ld-1"));
        assert!(
            elapsed <= Duration::from_millis(500),
            "QuestEngine pause took {:?} > 500ms",
            elapsed
        );
        // Checkpoint persisted cleanly on pause
        let (prof, _) = store
            .load_or_create("kht2", "ld-1", 1, "LDPlayer-1", &[])
            .unwrap();
        assert!(prof.extensions.get("last_checkpoint").is_some());
        let _ = status_hub.get_device_statuses("ld-1");
    }

    #[test]
    fn u28_spec01_spec02_contract_compatibility_sanity() {
        // Verify WorldSnapshot backwards compatibility with SPEC_02 JSON (without SPEC_03 fields)
        let spec02_json = serde_json::json!({
            "captured_at_ms": 1700000000000u64,
            "pid": 2396,
            "lib_base_va": 3407466496u64,
            "sha256_verified": true,
            "read_latency_ms": 24,
            "integrity_ok": true,
            "screen": { "kind": "IN_GAME" },
            "role_name": "VoDang01",
            "level": 12,
            "hp": 450,
            "hp_max": 500,
            "mp": 220,
            "mp_max": 300,
            "is_dead": false,
            "map_id": 101,
            "pos_x": 180,
            "pos_y": 195,
            "is_moving": false,
            "stat_points_free": 0,
            "faction_side": null,
            "sect_id": null,
            "branch_id": null,
            "active_missions": [],
            "completed_mission_ids": HashSet::<u32>::new(),
            "active_dialog_id": null,
            "is_revive_modal_open": false,
            "unknown_modal_signature": null
        });
        let parsed: WorldSnapshot = serde_json::from_value(spec02_json).unwrap();
        assert_eq!(parsed.pid, 2396);
        assert!(!parsed.in_combat);
        assert_eq!(parsed.pk_mode, None);
    }
}
