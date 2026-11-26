use atfarm_contracts::{ObservationQuality, ServiceError};
use serde::{Deserialize, Serialize};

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
