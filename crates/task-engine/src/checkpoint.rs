use atfarm_contracts::ServiceError;

/// Sequential Checkpoint recording and validation during task execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointManager {
    pub last_sequence: u64,
    pub last_branch_id: String,
    pub last_evidence_sha256: Option<String>,
}

impl Default for CheckpointManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CheckpointManager {
    pub fn new() -> Self {
        Self {
            last_sequence: 0,
            last_branch_id: String::new(),
            last_evidence_sha256: None,
        }
    }

    pub fn record_checkpoint(
        &mut self,
        branch_id: &str,
        evidence_sha256: Option<String>,
        correlation_id: &str,
    ) -> Result<u64, ServiceError> {
        if let Some(ref hash) = evidence_sha256 {
            if hash.len() != 64 {
                return Err(ServiceError::new(
                    "INVALID_EVIDENCE_SHA256",
                    "Mã SHA-256 bằng chứng checkpoint không hợp lệ",
                    false,
                    correlation_id,
                ));
            }
        }
        self.last_sequence += 1;
        self.last_branch_id = branch_id.to_string();
        self.last_evidence_sha256 = evidence_sha256;
        Ok(self.last_sequence)
    }
}
