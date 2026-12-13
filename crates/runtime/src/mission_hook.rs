use async_trait::async_trait;
use atfarm_contracts::game_state::{
    GameRuntimeTelemetry, GameSnapshotUpdatedEvent, ScreenState, WorldSnapshot,
};
use atfarm_contracts::{LogCategory, LogLevel};
use atfarm_diagnostics::{current_epoch_ms, DeviceLogHub};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

pub use atfarm_contracts::quest::{
    GameSessionContext, GameStateProvider, MissionExitReason, MissionRunnerHook,
    PROCESS_LOST_ERR_PREFIX,
};

/// Shared live telemetry store & throttled event broadcaster (`game:snapshot-updated` every >= 1000ms).
#[derive(Clone)]
pub struct GameTelemetryHub {
    inner: Arc<GameTelemetryHubInner>,
    progress_store: Option<atfarm_store::SqliteStore>,
}

struct GameTelemetryHubInner {
    runtimes: Mutex<HashMap<String, GameRuntimeTelemetry>>,
    snapshots: Mutex<HashMap<String, WorldSnapshot>>,
    last_emit: Mutex<HashMap<String, Instant>>,
    emit_throttle: Duration,
    event_tx: broadcast::Sender<GameSnapshotUpdatedEvent>,
}

impl Default for GameTelemetryHub {
    fn default() -> Self {
        Self::new(Duration::from_millis(1000))
    }
}

impl GameTelemetryHub {
    pub fn new(emit_throttle: Duration) -> Self {
        let (event_tx, _) = broadcast::channel(256);
        Self {
            progress_store: None,
            inner: Arc::new(GameTelemetryHubInner {
                runtimes: Mutex::new(HashMap::new()),
                snapshots: Mutex::new(HashMap::new()),
                last_emit: Mutex::new(HashMap::new()),
                emit_throttle,
                event_tx,
            }),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<GameSnapshotUpdatedEvent> {
        self.inner.event_tx.subscribe()
    }

    pub fn with_progress_store(mut self, store: atfarm_store::SqliteStore) -> Self {
        self.progress_store = Some(store);
        self
    }

    pub fn update_runtime(&self, telemetry: GameRuntimeTelemetry) {
        let device_id = telemetry.device_id.clone();
        {
            let mut map = self.inner.runtimes.lock().unwrap();
            map.insert(device_id.clone(), telemetry.clone());
        }
        // Broadcast immediately so InfoTab reflects attach / SHA-256 mismatch / detach live
        let snap = {
            let mut snaps = self.inner.snapshots.lock().unwrap();
            if !telemetry.attached {
                let empty = WorldSnapshot::empty(
                    telemetry.pid.unwrap_or(0),
                    telemetry.lib_base_va.unwrap_or(0),
                    telemetry.sha256_verified,
                    telemetry.updated_at_ms,
                );
                snaps.insert(device_id.clone(), empty.clone());
                empty
            } else {
                snaps.get(&device_id).cloned().unwrap_or_else(|| {
                    WorldSnapshot::empty(
                        telemetry.pid.unwrap_or(0),
                        telemetry.lib_base_va.unwrap_or(0),
                        telemetry.sha256_verified,
                        telemetry.updated_at_ms,
                    )
                })
            }
        };
        let _ = self.inner.event_tx.send(GameSnapshotUpdatedEvent {
            device_id,
            snapshot: snap,
            runtime_telemetry: telemetry,
        });
    }

    pub fn get_runtime(&self, device_id: &str) -> Option<GameRuntimeTelemetry> {
        self.inner.runtimes.lock().unwrap().get(device_id).cloned()
    }

    pub fn get_latest_snapshot(&self, device_id: &str) -> Option<WorldSnapshot> {
        self.inner.snapshots.lock().unwrap().get(device_id).cloned()
    }

    pub fn mark_detached(&self, device_id: &str, lib_name: &str) {
        let mut map = self.inner.runtimes.lock().unwrap();
        if let Some(existing) = map.get_mut(device_id) {
            existing.attached = false;
            existing.updated_at_ms = current_epoch_ms();
        } else {
            map.insert(
                device_id.to_string(),
                GameRuntimeTelemetry::unattached(device_id, lib_name, current_epoch_ms()),
            );
        }
    }

    /// Updates latest snapshot and emits `game:snapshot-updated` (throttled per device).
    /// Set `force_emit = true` on initial attach or major state transitions.
    pub fn publish_snapshot(
        &self,
        device_id: &str,
        mut snapshot: WorldSnapshot,
        runtime_override: Option<GameRuntimeTelemetry>,
        force_emit: bool,
    ) {
        if let Some(store) = &self.progress_store {
            if let Err(error) = store.record_quest_progress_evidence(&snapshot) {
                snapshot.quest_history_read_error = Some(format!("EVIDENCE_STORE_FAILED: {error}"));
            }
        }
        snapshot.live_task_summary = atfarm_task_engine::data_kb::objectives::live_task_summary(&snapshot);
        {
            let mut snaps = self.inner.snapshots.lock().unwrap();
            snaps.insert(device_id.to_string(), snapshot.clone());
        }

        let runtime = {
            let mut runtimes = self.inner.runtimes.lock().unwrap();
            if let Some(rt) = runtime_override {
                runtimes.insert(device_id.to_string(), rt.clone());
                rt
            } else if let Some(existing) = runtimes.get(device_id) {
                existing.clone()
            } else {
                let fallback = GameRuntimeTelemetry {
                    device_id: device_id.to_string(),
                    attached: true,
                    pid: Some(snapshot.pid),
                    lib_name: "libMyGame.so".to_string(),
                    lib_path: None,
                    lib_base_va: Some(snapshot.lib_base_va),
                    lib_base_va_hex: Some(format!("0x{:x}", snapshot.lib_base_va)),
                    sha256_actual: None,
                    sha256_verified: snapshot.sha256_verified,
                    sha256_status: if snapshot.sha256_verified {
                        "verified".to_string()
                    } else {
                        "unattached".to_string()
                    },
                    sanity_probe_ok: snapshot.integrity_ok,
                    crash_count_in_60m: 0,
                    updated_at_ms: snapshot.captured_at_ms,
                };
                runtimes.insert(device_id.to_string(), fallback.clone());
                fallback
            }
        };

        let should_emit = {
            let mut last = self.inner.last_emit.lock().unwrap();
            let now = Instant::now();
            match last.get(device_id) {
                Some(prev)
                    if !force_emit && now.duration_since(*prev) < self.inner.emit_throttle =>
                {
                    false
                }
                _ => {
                    last.insert(device_id.to_string(), now);
                    true
                }
            }
        };

        if should_emit {
            let _ = self.inner.event_tx.send(GameSnapshotUpdatedEvent {
                device_id: device_id.to_string(),
                snapshot,
                runtime_telemetry: runtime,
            });
        }
    }
}

/// Default SPEC_02 `MissionRunnerHook` (`InGameTelemetryMonitorHook`, aliased as `NoopInGameMonitorHook`):
/// Keeps the attached game session alive, polls `WorldSnapshot` every 500ms, publishes throttled
/// snapshots to `GameTelemetryHub`, and exits immediately on `cancel_token` or `GameProcessLost`.
/// In SPEC_03, swap this hook with `QuestEngineHook` without touching SPEC_02 game attach or memory code.
pub struct InGameTelemetryMonitorHook {
    log_hub: DeviceLogHub,
    telemetry_hub: GameTelemetryHub,
    poll_interval: Duration,
}

pub type NoopInGameMonitorHook = InGameTelemetryMonitorHook;

impl InGameTelemetryMonitorHook {
    pub fn new(log_hub: DeviceLogHub, telemetry_hub: GameTelemetryHub) -> Self {
        Self {
            log_hub,
            telemetry_hub,
            poll_interval: Duration::from_millis(500),
        }
    }

    pub fn with_interval(
        log_hub: DeviceLogHub,
        telemetry_hub: GameTelemetryHub,
        poll_interval: Duration,
    ) -> Self {
        Self {
            log_hub,
            telemetry_hub,
            poll_interval,
        }
    }
}

#[async_trait]
impl MissionRunnerHook for InGameTelemetryMonitorHook {
    async fn run_in_game(
        &self,
        ctx: GameSessionContext,
        state_provider: Arc<dyn GameStateProvider>,
        cancel_token: CancellationToken,
    ) -> MissionExitReason {
        let mut ticker = tokio::time::interval(self.poll_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut last_summary: Option<String> = None;

        loop {
            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    return MissionExitReason::CancelledByUser;
                }
                _ = ticker.tick() => {
                    let read_res = tokio::select! {
                        biased;
                        _ = cancel_token.cancelled() => {
                            return MissionExitReason::CancelledByUser;
                        }
                        res = state_provider.read_snapshot() => res,
                    };

                    match read_res {
                        Ok(snapshot) => {
                            if snapshot.screen == ScreenState::InGame {
                                if let Some(summary) = snapshot.format_in_game_summary() {
                                    if last_summary.as_deref() != Some(summary.as_str()) {
                                        last_summary = Some(summary.clone());
                                        self.log_hub.emit(
                                            Some(&ctx.device_id),
                                            &ctx.display_name,
                                            LogLevel::Info,
                                            LogCategory::Session,
                                            summary,
                                        );
                                    }
                                }
                            }
                            self.telemetry_hub
                                .publish_snapshot(&ctx.device_id, snapshot, None, false);
                        }
                        Err(err) => {
                            if err.starts_with(PROCESS_LOST_ERR_PREFIX) || err.contains("ESRCH") {
                                return MissionExitReason::GameProcessLost;
                            }
                            self.log_hub.emit(
                                Some(&ctx.device_id),
                                &ctx.display_name,
                                LogLevel::Warn,
                                LogCategory::Session,
                                format!("Cảnh báo đọc WorldSnapshot tạm thời: {err}"),
                            );
                        }
                    }
                }
            }
        }
    }
}
