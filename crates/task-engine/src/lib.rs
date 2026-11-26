use atfarm_contracts::{
    CharacterSnapshot, DeviceRecord, DeviceStatus, ObservationQuality, RunStatus, ServiceError,
    TaskManifest, TaskRun, TutorialTaskConfig, APPROVED_GAME_PACKAGE, APPROVED_GAME_VERSION,
    APPROVED_MVP_ENDPOINT,
};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

pub const TUTORIAL_BRANCH_PREFLIGHT: &str = "tutorial.preflight";
pub const TUTORIAL_BRANCH_OBSERVE: &str = "tutorial.observe";
pub const TUTORIAL_BRANCH_DA_TAU: &str = "tutorial.da_tau";
pub const TUTORIAL_BRANCH_VERIFY_LEVEL: &str = "tutorial.verify_level";
pub const TUTORIAL_BRANCH_FINISH: &str = "tutorial.finish";

/// Deterministic Clock trait for timeout/deadline testing without wall-clock flakiness (ATF-18-04, ATF-23-03).
pub trait MonotonicClock: Send + Sync {
    fn now_ms(&self) -> u64;
    fn now_rfc3339(&self) -> String;
}

#[derive(Clone, Default)]
pub struct SystemClock;

impl MonotonicClock for SystemClock {
    fn now_ms(&self) -> u64 {
        chrono::Utc::now().timestamp_millis().max(0) as u64
    }

    fn now_rfc3339(&self) -> String {
        chrono::Utc::now().to_rfc3339()
    }
}

#[derive(Clone)]
pub struct FakeClock {
    now_ms: Arc<Mutex<u64>>,
}

impl FakeClock {
    pub fn new(initial_ms: u64) -> Self {
        Self {
            now_ms: Arc::new(Mutex::new(initial_ms)),
        }
    }

    pub fn advance_ms(&self, delta_ms: u64) {
        let mut g = self.now_ms.lock().unwrap();
        *g += delta_ms;
    }

    pub fn set_ms(&self, val_ms: u64) {
        let mut g = self.now_ms.lock().unwrap();
        *g = val_ms;
    }
}

impl MonotonicClock for FakeClock {
    fn now_ms(&self) -> u64 {
        *self.now_ms.lock().unwrap()
    }

    fn now_rfc3339(&self) -> String {
        let ms = self.now_ms();
        let secs = (ms / 1000) as i64;
        chrono::DateTime::from_timestamp(secs, 0)
            .unwrap_or_else(chrono::Utc::now)
            .to_rfc3339()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TutorialGoalProofInput {
    pub observed_level: Option<u32>,
    pub level_quality: ObservationQuality,
    pub da_tau_completed_verified: bool,
    pub started_at_goal_level_without_quest_proof: bool,
    pub evidence_integrity_verified: bool,
    pub goal_level: u32,
}

/// Evaluates the dual completion predicate for Tân thủ / Dã Tẩu (Section 08, ATF-17-05, E2E-008, E2E-009, E2E-025).
/// Requires BOTH verified `level >= goal_level (10)` AND verified Dã Tẩu completion AND valid evidence digest.
pub fn evaluate_tutorial_goal_predicate(
    input: &TutorialGoalProofInput,
    correlation_id: &str,
) -> Result<bool, ServiceError> {
    if !input.evidence_integrity_verified {
        return Err(ServiceError::new(
            "EVIDENCE_INTEGRITY_INVALID",
            "Bằng chứng ảnh chụp bị thiếu hoặc sai mã băm SHA-256, chặn hoàn tất nhiệm vụ",
            false,
            correlation_id,
        ));
    }

    if input.started_at_goal_level_without_quest_proof && !input.da_tau_completed_verified {
        return Err(ServiceError::new(
            "QUEST_STATE_UNVERIFIED_AT_GOAL_LEVEL",
            "Nhân vật đã ở cấp 10 nhưng chưa xác minh được trạng thái hoàn thành Dã Tẩu",
            false,
            correlation_id,
        ));
    }

    if input.level_quality != ObservationQuality::Verified {
        return Ok(false);
    }

    let Some(lv) = input.observed_level else {
        return Ok(false);
    };

    if lv >= input.goal_level && !input.da_tau_completed_verified {
        return Err(ServiceError::new(
            "DA_TAU_INCOMPLETE_AT_GOAL_LEVEL",
            format!("Đã đạt cấp {lv} nhưng nhiệm vụ Dã Tẩu chưa hoàn thành hoặc chưa có bằng chứng"),
            false,
            correlation_id,
        ));
    }

    if input.da_tau_completed_verified && lv < input.goal_level {
        // E2E-009: Dã Tẩu complete below Lv10 -> not yet complete, no false success claim
        return Ok(false);
    }

    Ok(lv >= input.goal_level && input.da_tau_completed_verified)
}

/// Validates all preflight gates before transitioning a run from `Preflight` to `Running`
/// (Section 08.2.1, ATF-05-01, ATF-18-01, E2E-002, E2E-004, E2E-005).
pub fn evaluate_preflight_eligibility(
    device: &DeviceRecord,
    task: &TaskManifest,
    _config: &TutorialTaskConfig,
    correlation_id: &str,
) -> Result<(), ServiceError> {
    if !device.armed {
        return Err(ServiceError::new(
            "DEVICE_NOT_ARMED",
            "Thiết bị chưa được tích chọn (unarmed)",
            false,
            correlation_id,
        ));
    }
    if !device.approved || device.endpoint != APPROVED_MVP_ENDPOINT {
        return Err(ServiceError::new(
            "DEVICE_NOT_APPROVED",
            format!("Thiết bị '{}' không nằm trong allowlist MVP", device.endpoint),
            false,
            correlation_id,
        ));
    }
    match device.status {
        DeviceStatus::Online => {}
        DeviceStatus::Unauthorized => {
            return Err(ServiceError::new(
                "DEVICE_UNAUTHORIZED",
                "Thiết bị chưa chấp nhận ủy quyền RSA ADB trên màn hình điện thoại",
                true,
                correlation_id,
            ));
        }
        other => {
            return Err(ServiceError::new(
                "DEVICE_NOT_ONLINE",
                format!("Thiết bị đang ở trạng thái '{}', không thể chạy", other.label_vi()),
                true,
                correlation_id,
            ));
        }
    }
    if device.generation == 0 {
        return Err(ServiceError::new(
            "DEVICE_GENERATION_UNVERIFIED",
            "Chưa xác minh phiên kết nối (generation = 0)",
            true,
            correlation_id,
        ));
    }

    let Some(ref caps) = device.capabilities else {
        return Err(ServiceError::new(
            "DEVICE_CAPABILITIES_MISSING",
            "Chưa khảo sát thông số thiết bị và foreground app",
            true,
            correlation_id,
        ));
    };

    if caps.foreground_package.as_deref() != Some(APPROVED_GAME_PACKAGE) {
        return Err(ServiceError::new(
            "WRONG_FOREGROUND_APP",
            format!(
                "Game Võ Hiệp Truyền Kỳ II ({APPROVED_GAME_PACKAGE}) không ở foreground (hiện tại: {:?})",
                caps.foreground_package
            ),
            true,
            correlation_id,
        ));
    }

    if caps.game_version.as_deref() != Some(APPROVED_GAME_VERSION) {
        return Err(ServiceError::new(
            "GAME_VERSION_MISMATCH",
            format!(
                "Phiên bản game ({:?}) không khớp bản đã review ({APPROVED_GAME_VERSION})",
                caps.game_version
            ),
            false,
            correlation_id,
        ));
    }

    if task.availability != atfarm_contracts::TaskAvailability::Released {
        return Err(ServiceError::new(
            "TASK_NOT_RELEASED",
            format!("Nhiệm vụ '{}' chưa được phát hành", task.title),
            false,
            correlation_id,
        ));
    }

    Ok(())
}

/// Manages a single TaskRun's state machine transitions, bounded retries, and branch deadlines (ATF-18-01..18-05, ATF-19-01..19-05).
#[derive(Debug, Clone)]
pub struct TaskEngineRunner {
    pub run: TaskRun,
    pub max_retries: u32,
    pub retry_count: u32,
    pub branch_deadline_ms: u64,
    pub branch_started_ms: u64,
    pub last_progress_ms: u64,
    pub pending_action_uncertain: bool,
}

impl TaskEngineRunner {
    pub fn new_preflight(
        run_id: impl Into<String>,
        device_id: impl Into<String>,
        generation: u64,
        task_id: impl Into<String>,
        task_revision: impl Into<String>,
        config_revision: u64,
        now_ms: u64,
        now_rfc3339: impl Into<String>,
    ) -> Self {
        Self {
            run: TaskRun {
                id: run_id.into(),
                device_id: device_id.into(),
                generation,
                task_id: task_id.into(),
                revision: task_revision.into(),
                config_revision,
                status: RunStatus::Preflight,
                branch_id: Some(TUTORIAL_BRANCH_PREFLIGHT.to_string()),
                checkpoint_id: None,
                error_code: None,
                started_at: now_rfc3339.into(),
                ended_at: None,
            },
            max_retries: 3,
            retry_count: 0,
            branch_deadline_ms: 60_000,
            branch_started_ms: now_ms,
            last_progress_ms: now_ms,
            pending_action_uncertain: false,
        }
    }

    fn ensure_not_terminal(&self, correlation_id: &str) -> Result<(), ServiceError> {
        if self.run.status.is_terminal() {
            return Err(ServiceError::new(
                "RUN_ALREADY_TERMINAL",
                format!(
                    "Phiên chạy {} đã kết thúc ở trạng thái {:?}, không thể thay đổi",
                    self.run.id, self.run.status
                ),
                false,
                correlation_id,
            ));
        }
        Ok(())
    }

    pub fn transition_to_running(
        &mut self,
        device: &DeviceRecord,
        task: &TaskManifest,
        config: &TutorialTaskConfig,
        now_ms: u64,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if let Err(err) = evaluate_preflight_eligibility(device, task, config, correlation_id) {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some(err.code.clone());
            return Err(err);
        }
        self.run.status = RunStatus::Running;
        self.run.branch_id = Some(TUTORIAL_BRANCH_OBSERVE.to_string());
        self.run.error_code = None;
        self.branch_started_ms = now_ms;
        self.last_progress_ms = now_ms;
        Ok(())
    }

    /// Advances to the next reviewed branch when current branch outcome is verified (ATF-18-02).
    pub fn advance_branch(
        &mut self,
        next_branch_id: &str,
        checkpoint_id: Option<String>,
        outcome_verified: bool,
        now_ms: u64,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if !outcome_verified {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some("BRANCH_OUTCOME_UNVERIFIED".to_string());
            return Err(ServiceError::new(
                "BRANCH_OUTCOME_UNVERIFIED",
                "Kết quả bước hiện tại chưa rõ ràng, tạm chặn để tránh thao tác mù",
                false,
                correlation_id,
            ));
        }
        self.run.status = RunStatus::Running;
        self.run.branch_id = Some(next_branch_id.to_string());
        if checkpoint_id.is_some() {
            self.run.checkpoint_id = checkpoint_id;
        }
        self.run.error_code = None;
        self.retry_count = 0;
        self.pending_action_uncertain = false;
        self.branch_started_ms = now_ms;
        self.last_progress_ms = now_ms;
        Ok(())
    }

    /// Records a transient read failure and enforces bounded retry budget (ATF-18-03).
    pub fn record_transient_failure(
        &mut self,
        error_code: &str,
        correlation_id: &str,
    ) -> Result<u32, ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if self.pending_action_uncertain {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some("UNCERTAIN_SIDE_EFFECT_NO_RETRY".to_string());
            return Err(ServiceError::new(
                "UNCERTAIN_SIDE_EFFECT_NO_RETRY",
                "Thao tác trước chưa rõ kết quả, không tự động retry",
                false,
                correlation_id,
            ));
        }
        self.retry_count += 1;
        if self.retry_count > self.max_retries {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some("RETRY_BUDGET_EXHAUSTED".to_string());
            return Err(ServiceError::new(
                "RETRY_BUDGET_EXHAUSTED",
                format!("Đã hết ngân sách thử lại ({}) cho lỗi {error_code}", self.max_retries),
                false,
                correlation_id,
            ));
        }
        self.run.error_code = Some(error_code.to_string());
        Ok(self.retry_count)
    }

    /// Checks whether the current branch has exceeded its deadline without progress (ATF-18-04).
    pub fn check_deadline(
        &mut self,
        now_ms: u64,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if now_ms.saturating_sub(self.last_progress_ms) > self.branch_deadline_ms {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some("BRANCH_DEADLINE_EXCEEDED".to_string());
            return Err(ServiceError::new(
                "BRANCH_DEADLINE_EXCEEDED",
                "Nhánh nhiệm vụ quá thời hạn mà không có tiến triển mới",
                false,
                correlation_id,
            ));
        }
        Ok(())
    }

    /// Requests internal pause at safe boundary (ATF-19-01).
    pub fn request_pause(&mut self, correlation_id: &str) -> Result<RunStatus, ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if self.pending_action_uncertain {
            self.run.status = RunStatus::Pausing;
        } else {
            self.run.status = RunStatus::Paused;
        }
        Ok(self.run.status)
    }

    /// Resumes from Paused/Blocked after revalidating device generation and foreground state (ATF-19-03).
    pub fn revalidate_and_resume(
        &mut self,
        device: &DeviceRecord,
        task: &TaskManifest,
        config: &TutorialTaskConfig,
        now_ms: u64,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        self.ensure_not_terminal(correlation_id)?;
        if device.generation != self.run.generation {
            self.run.status = RunStatus::Blocked;
            self.run.error_code = Some("SESSION_GENERATION_CHANGED".to_string());
            return Err(ServiceError::new(
                "SESSION_GENERATION_CHANGED",
                "Phiên kết nối thiết bị đã thay đổi, cần xác nhận lại checkpoint trên generation mới",
                false,
                correlation_id,
            ));
        }
        evaluate_preflight_eligibility(device, task, config, correlation_id)?;
        self.pending_action_uncertain = false;
        self.retry_count = 0;
        self.run.status = RunStatus::Running;
        self.run.error_code = None;
        self.last_progress_ms = now_ms;
        Ok(())
    }

    /// Cancels run when device or task checkbox is unchecked (ATF-05-02, ATF-05-03, ATF-19-02).
    pub fn cancel_by_checkbox_uncheck(
        &mut self,
        now_rfc3339: &str,
    ) -> RunStatus {
        if self.run.status.is_terminal() {
            return self.run.status;
        }
        if self.pending_action_uncertain {
            self.run.status = RunStatus::Stopping;
            self.run.error_code = Some("PENDING_OUTCOME_UNKNOWN".to_string());
            self.run.status
        } else {
            self.run.status = RunStatus::Cancelled;
            self.run.ended_at = Some(now_rfc3339.to_string());
            self.run.status
        }
    }

    pub fn reconcile_stopping_to_cancelled(&mut self, now_rfc3339: &str) {
        if self.run.status == RunStatus::Stopping || self.run.status == RunStatus::Pausing {
            self.pending_action_uncertain = false;
            self.run.status = RunStatus::Cancelled;
            self.run.ended_at = Some(now_rfc3339.to_string());
        }
    }

    /// Completes the run only if the dual completion predicate passes; idempotent on duplicate calls (ATF-18-05).
    pub fn try_complete_tutorial(
        &mut self,
        proof: &TutorialGoalProofInput,
        now_rfc3339: &str,
        correlation_id: &str,
    ) -> Result<bool, ServiceError> {
        if self.run.status == RunStatus::Completed {
            return Ok(false); // Idempotent: no double completion (ATF-18-05-T02)
        }
        self.ensure_not_terminal(correlation_id)?;

        match evaluate_tutorial_goal_predicate(proof, correlation_id) {
            Ok(true) => {
                self.run.status = RunStatus::Completed;
                self.run.branch_id = Some(TUTORIAL_BRANCH_FINISH.to_string());
                self.run.ended_at = Some(now_rfc3339.to_string());
                self.run.error_code = None;
                Ok(true)
            }
            Ok(false) => Ok(false),
            Err(err) => {
                self.run.status = RunStatus::Blocked;
                self.run.error_code = Some(err.code.clone());
                Err(err)
            }
        }
    }

    pub fn observe_character_for_gate(&self, snap: &CharacterSnapshot) -> Option<u32> {
        if snap.session_generation == self.run.generation
            && snap.level.quality == ObservationQuality::Verified
        {
            snap.level.value
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_contracts::DeviceCapabilities;
    use atfarm_task_registry::TaskRegistry;

    fn sample_online_s7() -> DeviceRecord {
        DeviceRecord {
            enabled_preference: true,
            armed: true,
            intent_revision: 1,
            id: "dev-s7".to_string(),
            endpoint: APPROVED_MVP_ENDPOINT.to_string(),
            label: "Galaxy S7".to_string(),
            status: DeviceStatus::Online,
            generation: 1,
            first_seen_at: "2026-11-26T08:00:00Z".to_string(),
            last_seen_at: Some("2026-11-26T08:00:00Z".to_string()),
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
                foreground_package: Some(APPROVED_GAME_PACKAGE.to_string()),
                game_version: Some(APPROVED_GAME_VERSION.to_string()),
            }),
        }
    }

    #[test]
    fn test_preflight_and_dual_goal_and_deadline_atf_17_05_atf_18_01_to_18_05() {
        let clock = FakeClock::new(1_000);
        let reg = TaskRegistry::with_default_vhtk2_catalog();
        let tutorial = reg.get_task("tutorial").unwrap();
        let cfg = TutorialTaskConfig::default();
        let mut dev = sample_online_s7();

        let mut runner = TaskEngineRunner::new_preflight(
            "run-1",
            &dev.id,
            dev.generation,
            &tutorial.id,
            &tutorial.revision_hash,
            1,
            clock.now_ms(),
            clock.now_rfc3339(),
        );

        // Wrong foreground blocks preflight (ATF-18-01-T02, E2E-004)
        dev.capabilities.as_mut().unwrap().foreground_package =
            Some("com.sec.android.app.launcher".to_string());
        assert_eq!(
            runner
                .transition_to_running(&dev, tutorial, &cfg, clock.now_ms(), "c1")
                .unwrap_err()
                .code,
            "WRONG_FOREGROUND_APP"
        );
        assert_eq!(runner.run.status, RunStatus::Blocked);

        // Restore game foreground -> transitions to Running (ATF-18-01-T03)
        dev.capabilities.as_mut().unwrap().foreground_package =
            Some(APPROVED_GAME_PACKAGE.to_string());
        runner
            .transition_to_running(&dev, tutorial, &cfg, clock.now_ms(), "c2")
            .unwrap();
        assert_eq!(runner.run.status, RunStatus::Running);

        // Bounded retry exhaustion (ATF-18-03)
        assert_eq!(runner.record_transient_failure("OCR_READ_TIMEOUT", "c3").unwrap(), 1);
        assert_eq!(runner.record_transient_failure("OCR_READ_TIMEOUT", "c3").unwrap(), 2);
        assert_eq!(runner.record_transient_failure("OCR_READ_TIMEOUT", "c3").unwrap(), 3);
        assert_eq!(
            runner
                .record_transient_failure("OCR_READ_TIMEOUT", "c3")
                .unwrap_err()
                .code,
            "RETRY_BUDGET_EXHAUSTED"
        );
        assert_eq!(runner.run.status, RunStatus::Blocked);

        // Resume and advance branch (ATF-18-02, ATF-19-03)
        runner
            .revalidate_and_resume(&dev, tutorial, &cfg, clock.now_ms(), "c4")
            .unwrap();
        runner
            .advance_branch(
                TUTORIAL_BRANCH_DA_TAU,
                Some("cp-1".to_string()),
                true,
                clock.now_ms(),
                "c5",
            )
            .unwrap();

        // Advance fake clock past 60s deadline (ATF-18-04, ATF-23-03)
        clock.advance_ms(65_000);
        assert_eq!(
            runner.check_deadline(clock.now_ms(), "c6").unwrap_err().code,
            "BRANCH_DEADLINE_EXCEEDED"
        );
        runner
            .revalidate_and_resume(&dev, tutorial, &cfg, clock.now_ms(), "c7")
            .unwrap();

        // E2E-008: Level 10 with incomplete Dã Tẩu blocks completion
        let incomplete_quest = TutorialGoalProofInput {
            observed_level: Some(10),
            level_quality: ObservationQuality::Verified,
            da_tau_completed_verified: false,
            started_at_goal_level_without_quest_proof: false,
            evidence_integrity_verified: true,
            goal_level: 10,
        };
        assert_eq!(
            runner
                .try_complete_tutorial(&incomplete_quest, &clock.now_rfc3339(), "c8")
                .unwrap_err()
                .code,
            "DA_TAU_INCOMPLETE_AT_GOAL_LEVEL"
        );

        // E2E-009: Dã Tẩu complete below Lv10 returns Ok(false)
        runner
            .revalidate_and_resume(&dev, tutorial, &cfg, clock.now_ms(), "c9")
            .unwrap();
        let below_lv10 = TutorialGoalProofInput {
            observed_level: Some(8),
            level_quality: ObservationQuality::Verified,
            da_tau_completed_verified: true,
            started_at_goal_level_without_quest_proof: false,
            evidence_integrity_verified: true,
            goal_level: 10,
        };
        assert!(!runner
            .try_complete_tutorial(&below_lv10, &clock.now_rfc3339(), "c10")
            .unwrap());

        // Dual goal verified -> Completed once, duplicate request returns Ok(false) (ATF-18-05)
        let dual_verified = TutorialGoalProofInput {
            observed_level: Some(10),
            level_quality: ObservationQuality::Verified,
            da_tau_completed_verified: true,
            started_at_goal_level_without_quest_proof: false,
            evidence_integrity_verified: true,
            goal_level: 10,
        };
        assert!(runner
            .try_complete_tutorial(&dual_verified, &clock.now_rfc3339(), "c11")
            .unwrap());
        assert_eq!(runner.run.status, RunStatus::Completed);
        assert!(!runner
            .try_complete_tutorial(&dual_verified, &clock.now_rfc3339(), "c12")
            .unwrap());
    }
}
