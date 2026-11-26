use atfarm_contracts::{
    DeviceRecord, DeviceStatus, ServiceError, TaskManifest, TutorialTaskConfig,
    APPROVED_GAME_PACKAGE, APPROVED_GAME_VERSION, APPROVED_MVP_ENDPOINT,
};

pub const TUTORIAL_BRANCH_PREFLIGHT: &str = "tutorial.preflight";
pub const TUTORIAL_BRANCH_OBSERVE: &str = "tutorial.observe";
pub const TUTORIAL_BRANCH_DA_TAU: &str = "tutorial.da_tau";
pub const TUTORIAL_BRANCH_VERIFY_LEVEL: &str = "tutorial.verify_level";
pub const TUTORIAL_BRANCH_FINISH: &str = "tutorial.finish";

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
