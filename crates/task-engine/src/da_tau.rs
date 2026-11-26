use atfarm_contracts::ServiceError;

/// Dã Tẩu Task specific logic & invariants (Section 08.2.1, E2E-008, E2E-009).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaTauQuestOutcome {
    pub completed: bool,
    pub quest_dialog_text: Option<String>,
    pub evidence_sha256: Option<String>,
}

impl DaTauQuestOutcome {
    pub fn verify_completion(
        &self,
        correlation_id: &str,
    ) -> Result<bool, ServiceError> {
        if !self.completed {
            return Ok(false);
        }
        if self.evidence_sha256.is_none() {
            return Err(ServiceError::new(
                "MISSING_DA_TAU_EVIDENCE",
                "Nhiệm vụ Dã Tẩu báo hoàn thành nhưng thiếu ảnh bằng chứng",
                false,
                correlation_id,
            ));
        }
        Ok(true)
    }
}
