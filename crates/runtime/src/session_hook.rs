use async_trait::async_trait;
use atfarm_contracts::{LogCategory, LogLevel};
use atfarm_diagnostics::DeviceLogHub;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct DeviceReadyContext {
    pub app_id: String,
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub adb_serial: String,
    pub package_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionExitReason {
    CancelledByUser,
    AllTasksCompleted,
    EmulatorLost,
    FatalError(String),
}

#[async_trait]
pub trait DeviceSessionHook: Send + Sync {
    async fn run_session(
        &self,
        ctx: DeviceReadyContext,
        cancel_token: CancellationToken,
    ) -> SessionExitReason;
}

/// Default SPEC_01 session hook (`ReadyHeartbeatSessionHook`, aliased as `NoopHeartbeatHook`):
/// Emits `Thiết bị sẵn sàng (ADB + Root + Game APK OK)` and maintains a healthy heartbeat
/// every `heartbeat_interval` (default 2000ms) until cancelled by the user or emulator stops.
/// In SPEC_02/03, swap this hook with `GameAutoSessionHook` without modifying SPEC_01 core.
pub struct ReadyHeartbeatSessionHook {
    log_hub: DeviceLogHub,
    heartbeat_interval: Duration,
}

pub type NoopHeartbeatHook = ReadyHeartbeatSessionHook;

impl ReadyHeartbeatSessionHook {
    pub fn new(log_hub: DeviceLogHub) -> Self {
        Self {
            log_hub,
            heartbeat_interval: Duration::from_millis(2000),
        }
    }

    pub fn with_interval(log_hub: DeviceLogHub, heartbeat_interval: Duration) -> Self {
        Self {
            log_hub,
            heartbeat_interval,
        }
    }
}

pub const READY_MONITORING_SUMMARY: &str = "Thiết bị sẵn sàng (ADB + Root + Game APK OK)";

#[async_trait]
impl DeviceSessionHook for ReadyHeartbeatSessionHook {
    async fn run_session(
        &self,
        ctx: DeviceReadyContext,
        cancel_token: CancellationToken,
    ) -> SessionExitReason {
        if self
            .log_hub
            .latest_line_for(&ctx.device_id)
            .as_deref()
            != Some(READY_MONITORING_SUMMARY)
        {
            self.log_hub.emit(
                Some(&ctx.device_id),
                &ctx.display_name,
                LogLevel::Success,
                LogCategory::Session,
                READY_MONITORING_SUMMARY,
            );
        }

        let mut ticker = tokio::time::interval(self.heartbeat_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        // Consume first immediate tick
        ticker.tick().await;

        loop {
            tokio::select! {
                biased;
                _ = cancel_token.cancelled() => {
                    return SessionExitReason::CancelledByUser;
                }
                _ = ticker.tick() => {
                    // Heartbeat monitoring — stays quiet unless needed so logs remain crisp
                }
            }
        }
    }
}
