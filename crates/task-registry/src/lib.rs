use atfarm_contracts::{
    ServiceError, TaskAvailability, TaskManifest, TutorialTaskConfig,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub const SUPPORTED_CONFIG_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectCatalogEntry {
    pub sect_id: String,
    pub display_name: String,
    pub paths: Vec<String>,
    pub verified: bool,
}

#[derive(Debug, Clone)]
pub struct TaskRegistry {
    tasks: Vec<TaskManifest>,
    sect_catalog: Vec<SectCatalogEntry>,
    verified_optional_flags: HashSet<String>,
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::with_default_vhtk2_catalog()
    }
}

impl TaskRegistry {
    /// Loads the default VHTK2 task catalog defined in Section 03.6 of the Master Blueprint.
    pub fn with_default_vhtk2_catalog() -> Self {
        let tasks = vec![
            TaskManifest {
                id: "tutorial".to_string(),
                version: "0.1.0".to_string(),
                title: "[NV] Tân Thủ".to_string(),
                enabled: true,
                availability: TaskAvailability::Released,
                dependencies: vec![],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("tutorial", "0.1.0", 1),
                one_shot: true,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "gift_code".to_string(),
                version: "0.1.0".to_string(),
                title: "[NV] Gift Code".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec![],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("gift_code", "0.1.0", 1),
                one_shot: true,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "sect".to_string(),
                version: "0.1.0".to_string(),
                title: "[NV] Sư Môn".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("sect", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "thien_mon_tran".to_string(),
                version: "0.1.0".to_string(),
                title: "[NV] Thiên Môn Trận".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("thien_mon_tran", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "seed".to_string(),
                version: "0.1.0".to_string(),
                title: "[HĐ] Hạt giống".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("seed", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "bat_nha_small".to_string(),
                version: "0.1.0".to_string(),
                title: "[HĐ] Cây Bát Nhã nhỏ".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("bat_nha_small", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "bat_nha_certificate".to_string(),
                version: "0.1.0".to_string(),
                title: "[HĐ] Bát Nhã Chứng Thư".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("bat_nha_certificate", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "bat_nha_large".to_string(),
                version: "0.1.0".to_string(),
                title: "[HĐ] Cây Bát Nhã lớn".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("bat_nha_large", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "follow".to_string(),
                version: "0.1.0".to_string(),
                title: "[TĐ] Theo sau".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec![],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("follow", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "side_quest".to_string(),
                version: "0.1.0".to_string(),
                title: "[NV] Nhiệm vụ phụ".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("side_quest", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "rabbit_banquet".to_string(),
                version: "0.1.0".to_string(),
                title: "[HĐ] Yến Tiệc Thỏ Nướng".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("rabbit_banquet", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
            TaskManifest {
                id: "trade_send".to_string(),
                version: "0.1.0".to_string(),
                title: "[TĐ] Giao Dịch(Gửi)".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec![],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("trade_send", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: true,
            },
            TaskManifest {
                id: "trade_receive".to_string(),
                version: "0.1.0".to_string(),
                title: "[TĐ] Giao Dịch(Nhận)".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec![],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("trade_receive", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: true,
            },
            TaskManifest {
                id: "bat_nha_bag".to_string(),
                version: "0.1.0".to_string(),
                title: "Nhặt túi Bát Nhã".to_string(),
                enabled: false,
                availability: TaskAvailability::Unsupported,
                dependencies: vec!["tutorial".to_string()],
                config_schema_version: 1,
                revision_hash: compute_revision_hash("bat_nha_bag", "0.1.0", 1),
                one_shot: false,
                sensitive_scope: false,
            },
        ];

        let sect_catalog = vec![
            SectCatalogEntry {
                sect_id: "thieu_lam".to_string(),
                display_name: "Thiếu Lâm".to_string(),
                paths: vec![
                    "Tục Gia".to_string(),
                    "Võ Tăng".to_string(),
                    "Thiền Tăng".to_string(),
                ],
                verified: false,
            },
            SectCatalogEntry {
                sect_id: "vo_dang".to_string(),
                display_name: "Võ Đang".to_string(),
                paths: vec!["Đạo Gia".to_string(), "Tục Gia".to_string()],
                verified: false,
            },
            SectCatalogEntry {
                sect_id: "nga_mi".to_string(),
                display_name: "Nga Mi".to_string(),
                paths: vec!["Phật Gia".to_string(), "Tục Gia".to_string()],
                verified: false,
            },
            SectCatalogEntry {
                sect_id: "cai_bang".to_string(),
                display_name: "Cái Bang".to_string(),
                paths: vec!["Tịnh Y".to_string(), "Ô Y".to_string()],
                verified: false,
            },
            SectCatalogEntry {
                sect_id: "duong_mon".to_string(),
                display_name: "Đường Môn".to_string(),
                paths: vec!["Đường Môn".to_string()],
                verified: false,
            },
        ];

        Self {
            tasks,
            sect_catalog,
            verified_optional_flags: HashSet::new(),
        }
    }

    /// Loads and validates an arbitrary manifest set, rejecting duplicates, unsupported schema, or dependency cycles (ATF-16-01..16-04).
    pub fn from_manifests(
        manifests: Vec<TaskManifest>,
        correlation_id: &str,
    ) -> Result<Self, ServiceError> {
        let mut seen = HashSet::new();
        for m in &manifests {
            if !seen.insert(m.id.clone()) {
                return Err(ServiceError::new(
                    "DUPLICATE_TASK_ID",
                    format!("Trùng lặp task ID '{}' trong registry", m.id),
                    false,
                    correlation_id,
                ));
            }
            if m.config_schema_version > SUPPORTED_CONFIG_SCHEMA_VERSION {
                return Err(ServiceError::new(
                    "UNSUPPORTED_CONFIG_SCHEMA",
                    format!(
                        "Task '{}' dùng configSchemaVersion {} chưa được hỗ trợ",
                        m.id, m.config_schema_version
                    ),
                    false,
                    correlation_id,
                ));
            }
        }

        validate_dependency_graph(&manifests, correlation_id)?;

        let mut reg = Self::with_default_vhtk2_catalog();
        reg.tasks = manifests;
        Ok(reg)
    }

    pub fn list_tasks(&self) -> &[TaskManifest] {
        &self.tasks
    }

    pub fn get_task(&self, task_id: &str) -> Option<&TaskManifest> {
        self.tasks.iter().find(|t| t.id == task_id)
    }

    pub fn sect_catalog(&self) -> &[SectCatalogEntry] {
        &self.sect_catalog
    }

    pub fn approve_optional_flag(&mut self, flag_name: &str) {
        self.verified_optional_flags.insert(flag_name.to_string());
    }

    /// Verifies that a task is released and its revision hash matches before allowing enable/live run (ATF-03-02, ATF-16-03, ATF-16-05, ATF-V5-18).
    pub fn ensure_task_selectable(
        &self,
        task_id: &str,
        expected_revision_hash: Option<&str>,
        correlation_id: &str,
    ) -> Result<&TaskManifest, ServiceError> {
        let Some(manifest) = self.get_task(task_id) else {
            return Err(ServiceError::new(
                "TASK_NOT_FOUND",
                format!("Không tìm thấy nhiệm vụ '{task_id}'"),
                false,
                correlation_id,
            ));
        };
        if manifest.config_schema_version > SUPPORTED_CONFIG_SCHEMA_VERSION {
            return Err(ServiceError::new(
                "UNSUPPORTED_CONFIG_SCHEMA",
                format!("Schema cấu hình của '{task_id}' không tương thích"),
                false,
                correlation_id,
            ));
        }
        if manifest.sensitive_scope {
            return Err(ServiceError::new(
                "SENSITIVE_TASK_SCOPE_BLOCKED",
                format!("Nhiệm vụ '{}' thuộc nhóm giao dịch nhạy cảm ngoài MVP", manifest.title),
                false,
                correlation_id,
            ));
        }
        if manifest.availability != TaskAvailability::Released {
            return Err(ServiceError::new(
                "TASK_NOT_RELEASED",
                format!(
                    "Nhiệm vụ '{}' chưa được phát hành (trạng thái: {:?})",
                    manifest.title, manifest.availability
                ),
                false,
                correlation_id,
            ));
        }
        if let Some(expected_hash) = expected_revision_hash {
            if manifest.revision_hash != expected_hash {
                return Err(ServiceError::new(
                    "TASK_REVISION_HASH_MISMATCH",
                    format!(
                        "Revision hash của nhiệm vụ '{}' đã thay đổi, cần review lại",
                        manifest.title
                    ),
                    false,
                    correlation_id,
                ));
            }
        }
        Ok(manifest)
    }

    /// Validates user task ordering against task dependencies (ATF-03-03, ATF-16-04).
    pub fn validate_task_order(
        &self,
        ordered_task_ids: &[String],
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        let mut position_map = HashMap::new();
        for (idx, id) in ordered_task_ids.iter().enumerate() {
            position_map.insert(id.as_str(), idx);
        }

        for id in ordered_task_ids {
            let Some(manifest) = self.get_task(id) else {
                return Err(ServiceError::new(
                    "TASK_NOT_FOUND",
                    format!("Task '{id}' không tồn tại"),
                    false,
                    correlation_id,
                ));
            };
            let pos = position_map[id.as_str()];
            for dep in &manifest.dependencies {
                if let Some(&dep_pos) = position_map.get(dep.as_str()) {
                    if dep_pos > pos {
                        return Err(ServiceError::new(
                            "DEPENDENCY_ORDER_VIOLATION",
                            format!(
                                "Không thể xếp '{}' trước nhiệm vụ tiên quyết '{}'",
                                manifest.title, dep
                            ),
                            false,
                            correlation_id,
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Validates TutorialTaskConfig against defaults, sect catalog, unverified options, and sensitive purchase prohibition (ATF-04-01..04-05, E2E-018).
    pub fn validate_tutorial_config(
        &self,
        cfg: &TutorialTaskConfig,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        if cfg.schema_version != SUPPORTED_CONFIG_SCHEMA_VERSION {
            return Err(ServiceError::new(
                "UNSUPPORTED_CONFIG_SCHEMA",
                format!("Schema version {} không được hỗ trợ", cfg.schema_version),
                false,
                correlation_id,
            ));
        }
        if cfg.task_id != "tutorial" {
            return Err(ServiceError::new(
                "INVALID_TASK_ID",
                "Cấu hình không thuộc nhiệm vụ tutorial",
                false,
                correlation_id,
            ));
        }
        if cfg.goal_level != 10 {
            return Err(ServiceError::new(
                "INVALID_GOAL_LEVEL",
                "Mục tiêu cấp độ Tân thủ trong MVP phải là Level 10",
                false,
                correlation_id,
            ));
        }

        // ATF-04-05: Automatic purchase/spending prohibited in MVP
        if cfg.buy_item_at_location {
            return Err(ServiceError::new(
                "SENSITIVE_ACTION_UNAVAILABLE_IN_MVP",
                "Tùy chọn 'Mua Thiếu Tử ở Minh Nguyệt–Võ Đang' liên quan chi tiêu tài nguyên và bị khóa trong MVP",
                false,
                correlation_id,
            ));
        }

        // ATF-04-02: Validate sect/path pair if provided
        if let (Some(ref sect_name), Some(ref path_name)) =
            (&cfg.join_sect.sect, &cfg.join_sect.path)
        {
            let Some(sect_entry) = self
                .sect_catalog
                .iter()
                .find(|s| s.display_name == *sect_name || s.sect_id == *sect_name)
            else {
                return Err(ServiceError::new(
                    "INVALID_SECT_SELECTION",
                    format!("Môn phái '{sect_name}' không có trong danh mục"),
                    false,
                    correlation_id,
                ));
            };
            if !sect_entry.paths.contains(path_name) {
                return Err(ServiceError::new(
                    "INVALID_SECT_PATH_COMBINATION",
                    format!(
                        "Hệ '{path_name}' không hợp lệ cho môn phái '{}'",
                        sect_entry.display_name
                    ),
                    false,
                    correlation_id,
                ));
            }
        } else if cfg.join_sect.enabled {
            return Err(ServiceError::new(
                "INCOMPLETE_SECT_SELECTION",
                "Phải chọn đầy đủ Môn phái và Hệ khi bật Tự gia nhập môn phái",
                false,
                correlation_id,
            ));
        }

        // ATF-04-03 / E2E-018: Unverified options cannot be enabled before discovery approval
        for (flag_key, enabled, label) in [
            ("joinSect", cfg.join_sect.enabled, "Tự gia nhập môn phái"),
            (
                "skipFinalLetter",
                cfg.skip_final_letter,
                "Bỏ qua nhiệm vụ chuyển thư",
            ),
            (
                "equipStarterGear",
                cfg.equip_starter_gear,
                "Mặc trang bị tân thủ",
            ),
            ("claimLevel10Gift", cfg.claim_level10_gift, "Nhận quà cấp 10"),
        ] {
            if enabled && !self.verified_optional_flags.contains(flag_key) {
                return Err(ServiceError::new(
                    "UNVERIFIED_TASK_OPTION",
                    format!(
                        "Tùy chọn '{label}' chưa được xác minh trên ledger thực tế (Chưa xác minh)"
                    ),
                    false,
                    correlation_id,
                ));
            }
        }

        Ok(())
    }
}

pub fn compute_revision_hash(task_id: &str, version: &str, schema_version: u32) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{task_id}:{version}:schema={schema_version}").as_bytes());
    hex::encode(hasher.finalize())
}

fn validate_dependency_graph(
    manifests: &[TaskManifest],
    correlation_id: &str,
) -> Result<(), ServiceError> {
    let map: HashMap<&str, &TaskManifest> = manifests.iter().map(|m| (m.id.as_str(), m)).collect();
    for m in manifests {
        for dep in &m.dependencies {
            if !map.contains_key(dep.as_str()) {
                return Err(ServiceError::new(
                    "MISSING_TASK_DEPENDENCY",
                    format!("Task '{}' phụ thuộc vào task không tồn tại '{}'", m.id, dep),
                    false,
                    correlation_id,
                ));
            }
        }
    }

    // DFS cycle check
    let mut visiting = HashSet::new();
    let mut visited = HashSet::new();

    fn dfs<'a>(
        node: &'a str,
        map: &HashMap<&'a str, &'a TaskManifest>,
        visiting: &mut HashSet<&'a str>,
        visited: &mut HashSet<&'a str>,
    ) -> bool {
        if visited.contains(node) {
            return true;
        }
        if !visiting.insert(node) {
            return false; // cycle
        }
        if let Some(m) = map.get(node) {
            for dep in &m.dependencies {
                if !dfs(dep.as_str(), map, visiting, visited) {
                    return false;
                }
            }
        }
        visiting.remove(node);
        visited.insert(node);
        true
    }

    for m in manifests {
        if !dfs(m.id.as_str(), &map, &mut visiting, &mut visited) {
            return Err(ServiceError::new(
                "TASK_DEPENDENCY_CYCLE",
                format!("Phát hiện vòng lặp phụ thuộc tại task '{}'", m.id),
                false,
                correlation_id,
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tutorial_config_defaults_and_sect_and_sensitive_atf_04_01_to_04_05() {
        let mut reg = TaskRegistry::with_default_vhtk2_catalog();
        let mut cfg = TutorialTaskConfig::default();
        assert_eq!(cfg.goal_level, 10);
        assert!(reg.validate_tutorial_config(&cfg, "c1").is_ok());

        // Sensitive purchase option rejected in MVP (ATF-04-05)
        cfg.buy_item_at_location = true;
        assert_eq!(
            reg.validate_tutorial_config(&cfg, "c2").unwrap_err().code,
            "SENSITIVE_ACTION_UNAVAILABLE_IN_MVP"
        );
        cfg.buy_item_at_location = false;

        // Invalid sect/path combination rejected (ATF-04-02)
        cfg.join_sect.enabled = true;
        cfg.join_sect.sect = Some("Thiếu Lâm".to_string());
        cfg.join_sect.path = Some("Đạo Gia".to_string()); // Belongs to Võ Đang
        assert_eq!(
            reg.validate_tutorial_config(&cfg, "c3").unwrap_err().code,
            "INVALID_SECT_PATH_COMBINATION"
        );

        // Valid sect/path but option not yet discovery-approved (ATF-04-03)
        cfg.join_sect.path = Some("Tục Gia".to_string());
        assert_eq!(
            reg.validate_tutorial_config(&cfg, "c4").unwrap_err().code,
            "UNVERIFIED_TASK_OPTION"
        );

        // After discovery approval, valid sect/path is accepted (ATF-04-03-T03)
        reg.approve_optional_flag("joinSect");
        assert!(reg.validate_tutorial_config(&cfg, "c5").is_ok());
    }

    #[test]
    fn test_task_availability_and_order_validation_atf_03_02_atf_03_03_atf_16() {
        let reg = TaskRegistry::with_default_vhtk2_catalog();
        assert!(reg.ensure_task_selectable("tutorial", None, "c1").is_ok());
        assert_eq!(
            reg.ensure_task_selectable("gift_code", None, "c2")
                .unwrap_err()
                .code,
            "TASK_NOT_RELEASED"
        );
        assert_eq!(
            reg.ensure_task_selectable("trade_send", None, "c3")
                .unwrap_err()
                .code,
            "SENSITIVE_TASK_SCOPE_BLOCKED"
        );

        // Order check: "sect" depends on "tutorial" (ATF-03-03)
        assert!(reg
            .validate_task_order(&["tutorial".to_string(), "sect".to_string()], "c4")
            .is_ok());
        assert_eq!(
            reg.validate_task_order(&["sect".to_string(), "tutorial".to_string()], "c5")
                .unwrap_err()
                .code,
            "DEPENDENCY_ORDER_VIOLATION"
        );
    }
}
