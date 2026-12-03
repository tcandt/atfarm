use atfarm_contracts::{InstanceProfile, InstanceTaskToggle, ServiceError};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Per-device atomic JSON profile store for `profiles/<app_id>/instances/<device_id>.json`.
/// Guarantees atomic writes (`.tmp.<uuid>` -> `sync_all()` -> `.bak` -> `rename`) and
/// automatic backup recovery on corrupt JSON, while preserving `extensions` intact for SPEC_02/03.
#[derive(Debug, Clone)]
pub struct InstanceStore {
    profiles_root: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

impl InstanceStore {
    pub fn new(profiles_root: impl Into<PathBuf>) -> Self {
        Self {
            profiles_root: profiles_root.into(),
            write_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn profiles_root(&self) -> &Path {
        &self.profiles_root
    }

    pub fn instances_dir(&self, app_id: &str) -> PathBuf {
        self.profiles_root.join(app_id).join("instances")
    }

    pub fn profile_path(&self, app_id: &str, device_id: &str) -> PathBuf {
        self.instances_dir(app_id).join(format!("{device_id}.json"))
    }

    pub fn backup_path(&self, app_id: &str, device_id: &str) -> PathBuf {
        self.instances_dir(app_id)
            .join(format!("{device_id}.json.bak"))
    }

    pub fn template_path(&self, app_id: &str) -> PathBuf {
        self.instances_dir(app_id).join("_template.json")
    }

    /// Saves an `InstanceProfile` atomically via 5-step protocol (Section 2.3):
    /// 1. Serialize to pretty JSON.
    /// 2. Write all bytes to `<device_id>.json.tmp.<uuid>` in `instances/`.
    /// 3. Call `file.sync_all()`.
    /// 4. Copy existing valid target file to `<device_id>.json.bak`.
    /// 5. Atomic rename `tmp_path` -> `target_path`.
    pub fn save(&self, profile: &InstanceProfile) -> Result<(), ServiceError> {
        let _guard = self.write_lock.lock().map_err(|_| {
            ServiceError::new(
                "INSTANCE_STORE_LOCK_POISONED",
                "Lỗi khóa đồng bộ hóa lưu hồ sơ thiết bị",
                false,
                "instance_store",
            )
        })?;
        self.save_unlocked(profile)
    }

    fn save_unlocked(&self, profile: &InstanceProfile) -> Result<(), ServiceError> {
        let dir = self.instances_dir(&profile.app_id);
        fs::create_dir_all(&dir).map_err(|e| {
            ServiceError::new(
                "INSTANCE_DIR_CREATE_FAILED",
                format!("Không thể tạo thư mục hồ sơ thiết bị {:?}: {e}", dir),
                false,
                "instance_store",
            )
        })?;

        let target_path = self.profile_path(&profile.app_id, &profile.device_id);
        let bak_path = self.backup_path(&profile.app_id, &profile.device_id);
        let tmp_name = format!("{}.json.tmp.{}", profile.device_id, Uuid::new_v4().simple());
        let tmp_path = dir.join(tmp_name);

        // Step 1: Serialize
        let serialized = serde_json::to_string_pretty(profile).map_err(|e| {
            ServiceError::new(
                "INSTANCE_SERIALIZE_FAILED",
                format!("Lỗi serialize hồ sơ {}: {e}", profile.device_id),
                false,
                "instance_store",
            )
        })?;

        // Step 2 & 3: Write to tmp and sync_all
        {
            let mut file = File::create(&tmp_path).map_err(|e| {
                ServiceError::new(
                    "INSTANCE_TMP_CREATE_FAILED",
                    format!("Không tạo được tệp tạm {:?}: {e}", tmp_path),
                    true,
                    "instance_store",
                )
            })?;
            file.write_all(serialized.as_bytes()).map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                ServiceError::new(
                    "INSTANCE_TMP_WRITE_FAILED",
                    format!("Không ghi được tệp tạm {:?}: {e}", tmp_path),
                    true,
                    "instance_store",
                )
            })?;
            file.sync_all().map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                ServiceError::new(
                    "INSTANCE_TMP_SYNC_FAILED",
                    format!("Không đồng bộ được đĩa cho {:?}: {e}", tmp_path),
                    true,
                    "instance_store",
                )
            })?;
        }

        // Step 4: Backup existing valid file to `.bak`
        if target_path.exists() {
            if let Ok(existing_content) = fs::read_to_string(&target_path) {
                if serde_json::from_str::<InstanceProfile>(&existing_content).is_ok() {
                    let _ = fs::copy(&target_path, &bak_path);
                }
            }
        }

        // Step 5: Atomic replace / rename
        atomic_replace_file(&tmp_path, &target_path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            ServiceError::new(
                "INSTANCE_RENAME_FAILED",
                format!(
                    "Không thể đổi tên nguyên tử {:?} -> {:?}: {e}",
                    tmp_path, target_path
                ),
                true,
                "instance_store",
            )
        })?;

        Ok(())
    }

    pub fn ensure_template(
        &self,
        app_id: &str,
        default_tasks: &[InstanceTaskToggle],
    ) -> Result<InstanceProfile, ServiceError> {
        let template_path = self.template_path(app_id);
        if template_path.exists() {
            if let Ok(raw) = fs::read_to_string(&template_path) {
                if let Ok(parsed) = serde_json::from_str::<InstanceProfile>(&raw) {
                    return Ok(parsed);
                }
            }
        }
        let dir = self.instances_dir(app_id);
        fs::create_dir_all(&dir).map_err(|e| {
            ServiceError::new(
                "INSTANCE_DIR_CREATE_FAILED",
                format!("Không thể tạo thư mục instances: {e}"),
                false,
                "instance_store",
            )
        })?;
        let template = InstanceProfile {
            schema_version: InstanceProfile::CURRENT_SCHEMA_VERSION,
            app_id: app_id.to_string(),
            device_id: "_template".to_string(),
            ld_index: 0,
            display_name: "Template".to_string(),
            enabled: false,
            tasks: default_tasks.to_vec(),
            extensions: serde_json::json!({}),
        };
        let serialized = serde_json::to_string_pretty(&template).map_err(|e| {
            ServiceError::new("TEMPLATE_SERIALIZE_FAILED", e.to_string(), false, "instance_store")
        })?;
        let tmp_path = dir.join(format!("_template.json.tmp.{}", Uuid::new_v4().simple()));
        {
            let mut f = File::create(&tmp_path).map_err(|e| {
                ServiceError::new("TEMPLATE_WRITE_FAILED", e.to_string(), true, "instance_store")
            })?;
            f.write_all(serialized.as_bytes()).map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                ServiceError::new("TEMPLATE_WRITE_FAILED", e.to_string(), true, "instance_store")
            })?;
            let _ = f.sync_all();
        }
        let _ = atomic_replace_file(&tmp_path, &template_path);
        Ok(template)
    }

    /// Loads `ld-k.json` safely, recovering from `ld-k.json.bak` if corrupt, or creating from `_template.json`.
    /// Returns `(profile, recovered_from_backup)`.
    pub fn load_or_create(
        &self,
        app_id: &str,
        device_id: &str,
        ld_index: u32,
        display_name: &str,
        default_tasks: &[InstanceTaskToggle],
    ) -> Result<(InstanceProfile, bool), ServiceError> {
        let _guard = self.write_lock.lock().map_err(|_| {
            ServiceError::new(
                "INSTANCE_STORE_LOCK_POISONED",
                "Lỗi khóa đồng bộ hóa đọc hồ sơ thiết bị",
                false,
                "instance_store",
            )
        })?;

        let target_path = self.profile_path(app_id, device_id);
        let bak_path = self.backup_path(app_id, device_id);

        if target_path.exists() {
            if let Ok(raw) = fs::read_to_string(&target_path) {
                if let Ok(mut profile) = serde_json::from_str::<InstanceProfile>(&raw) {
                    let mut dirty = false;
                    if !display_name.trim().is_empty() && profile.display_name != display_name {
                        profile.display_name = display_name.to_string();
                        dirty = true;
                    }
                    if profile.ld_index != ld_index {
                        profile.ld_index = ld_index;
                        dirty = true;
                    }
                    // Ensure newly added default tasks exist without altering existing choices
                    for dt in default_tasks {
                        if !profile.tasks.iter().any(|t| t.task_id == dt.task_id) {
                            profile.tasks.push(dt.clone());
                            dirty = true;
                        }
                    }
                    if dirty {
                        self.save_unlocked(&profile)?;
                    }
                    return Ok((profile, false));
                }
            }

            // Target exists but is corrupted -> attempt recovery from `.bak`
            if bak_path.exists() {
                if let Ok(bak_raw) = fs::read_to_string(&bak_path) {
                    if let Ok(mut recovered) = serde_json::from_str::<InstanceProfile>(&bak_raw) {
                        if !display_name.trim().is_empty() {
                            recovered.display_name = display_name.to_string();
                        }
                        recovered.ld_index = ld_index;
                        self.save_unlocked(&recovered)?;
                        return Ok((recovered, true));
                    }
                }
            }
        }

        // Neither valid target nor valid backup -> clone from `_template.json`
        let template = self.ensure_template(app_id, default_tasks)?;
        let tasks = if !template.tasks.is_empty() {
            template.tasks
        } else {
            default_tasks.to_vec()
        };
        let fresh = InstanceProfile {
            schema_version: InstanceProfile::CURRENT_SCHEMA_VERSION,
            app_id: app_id.to_string(),
            device_id: device_id.to_string(),
            ld_index,
            display_name: display_name.to_string(),
            enabled: false,
            tasks,
            extensions: if template.extensions.is_null() {
                serde_json::json!({})
            } else {
                template.extensions
            },
        };
        self.save_unlocked(&fresh)?;
        Ok((fresh, false))
    }

    pub fn load_existing(
        &self,
        app_id: &str,
        device_id: &str,
    ) -> Result<Option<(InstanceProfile, bool)>, ServiceError> {
        let target_path = self.profile_path(app_id, device_id);
        let bak_path = self.backup_path(app_id, device_id);
        if !target_path.exists() && !bak_path.exists() {
            return Ok(None);
        }
        if let Ok(raw) = fs::read_to_string(&target_path) {
            if let Ok(profile) = serde_json::from_str::<InstanceProfile>(&raw) {
                return Ok(Some((profile, false)));
            }
        }
        if let Ok(bak_raw) = fs::read_to_string(&bak_path) {
            if let Ok(recovered) = serde_json::from_str::<InstanceProfile>(&bak_raw) {
                let _ = self.save(&recovered);
                return Ok(Some((recovered, true)));
            }
        }
        Ok(None)
    }

    pub fn list_profiles(&self, app_id: &str) -> Result<Vec<InstanceProfile>, ServiceError> {
        let dir = self.instances_dir(app_id);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut profiles = Vec::new();
        let entries = fs::read_dir(&dir).map_err(|e| {
            ServiceError::new("INSTANCE_LIST_FAILED", e.to_string(), false, "instance_store")
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !fname.ends_with(".json") || fname == "_template.json" {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(profile) = serde_json::from_str::<InstanceProfile>(&raw) {
                    profiles.push(profile);
                }
            }
        }
        profiles.sort_by_key(|p| p.ld_index);
        Ok(profiles)
    }
}

fn atomic_replace_file(tmp_path: &Path, target_path: &Path) -> std::io::Result<()> {
    match fs::rename(tmp_path, target_path) {
        Ok(()) => Ok(()),
        Err(_first_err) => {
            // Fallback for platforms/filesystems where rename over existing fails
            #[cfg(target_os = "windows")]
            {
                let mut last_err = None;
                for _ in 0..5 {
                    match fs::rename(tmp_path, target_path) {
                        Ok(()) => return Ok(()),
                        Err(e) => {
                            last_err = Some(e);
                            std::thread::sleep(std::time::Duration::from_millis(15));
                        }
                    }
                }
                if target_path.exists() {
                    let _ = fs::remove_file(target_path);
                    return fs::rename(tmp_path, target_path);
                }
                Err(last_err.unwrap_or_else(|| {
                    std::io::Error::other("atomic replace failed")
                }))
            }
            #[cfg(not(target_os = "windows"))]
            {
                Err(_first_err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use tempfile::TempDir;

    fn sample_tasks() -> Vec<InstanceTaskToggle> {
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

    fn sha256_file(path: &Path) -> String {
        let bytes = fs::read(path).expect("read file for sha256");
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        hex::encode(hasher.finalize())
    }

    /// U02: Atomic Store (`InstanceStore`) + Self-recovery from `.bak` on corrupt JSON + extensions preservation
    #[test]
    fn u02_atomic_store_and_backup_recovery() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path());

        let (mut p0, recovered) = store
            .load_or_create("kht2", "ld-0", 0, "LDPlayer", &sample_tasks())
            .unwrap();
        assert!(!recovered);
        assert_eq!(p0.device_id, "ld-0");
        assert!(!p0.enabled);

        // First update with extensions (SPEC_02/03 region) -> creates initial valid target
        p0.enabled = true;
        p0.tasks[0].enabled = true;
        p0.extensions = serde_json::json!({
            "mission_configs": { "nv-chinhtuyen": { "sect": "Võ Đang" } },
            "utilities": { "hp_pct": 80 }
        });
        store.save(&p0).unwrap();

        // Second save creates `.bak` from the first valid save
        p0.display_name = "LDPlayer_Custom".to_string();
        store.save(&p0).unwrap();

        let target_path = store.profile_path("kht2", "ld-0");
        let bak_path = store.backup_path("kht2", "ld-0");
        assert!(target_path.exists());
        assert!(bak_path.exists());
        assert!(fs::metadata(&target_path).unwrap().len() > 0);

        // Corrupt target JSON (e.g., power loss / invalid truncation)
        fs::write(&target_path, "{ corrupt json !!!").unwrap();

        // Load should automatically recover from `.bak` and preserve extensions!
        let (recovered_profile, was_recovered) = store
            .load_or_create("kht2", "ld-0", 0, "LDPlayer_Custom", &sample_tasks())
            .unwrap();
        assert!(was_recovered);
        assert!(recovered_profile.enabled);
        assert!(recovered_profile.tasks[0].enabled);
        assert_eq!(
            recovered_profile.extensions["mission_configs"]["nv-chinhtuyen"]["sect"],
            "Võ Đang"
        );
        // Repaired file on disk must now be valid non-empty JSON
        let repaired_raw = fs::read_to_string(&target_path).unwrap();
        assert!(!repaired_raw.is_empty());
        assert!(serde_json::from_str::<InstanceProfile>(&repaired_raw).is_ok());
    }

    /// U03: Per-Account Isolation — mutating `ld-0` must never change SHA-256 of `ld-1.json`
    #[test]
    fn u03_per_account_isolation() {
        let tmp = TempDir::new().unwrap();
        let store = InstanceStore::new(tmp.path());

        let (mut p0, _) = store
            .load_or_create("kht2", "ld-0", 0, "LDPlayer", &sample_tasks())
            .unwrap();
        let (p1, _) = store
            .load_or_create("kht2", "ld-1", 1, "LDPlayer-1", &sample_tasks())
            .unwrap();

        let p1_path = store.profile_path("kht2", "ld-1");
        let hash_before = sha256_file(&p1_path);

        // Mutate ld-0 heavily (enabled + tasks + extensions)
        p0.enabled = true;
        p0.tasks[0].enabled = true;
        p0.tasks[1].enabled = true;
        p0.extensions = serde_json::json!({ "account": "acc_0_only" });
        store.save(&p0).unwrap();

        let hash_after = sha256_file(&p1_path);
        assert_eq!(hash_before, hash_after, "ld-1.json hash must remain completely unchanged");

        let (reloaded_p1, _) = store
            .load_or_create("kht2", "ld-1", 1, "LDPlayer-1", &sample_tasks())
            .unwrap();
        assert_eq!(reloaded_p1.enabled, p1.enabled);
        assert!(!reloaded_p1.tasks[0].enabled);
        assert!(!reloaded_p1.tasks[1].enabled);
    }
}
