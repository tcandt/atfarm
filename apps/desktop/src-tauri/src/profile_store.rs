use crate::ldplayer::LdPlayerSettings;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSummary {
    pub id: String,
    pub name: String,
    pub package: String,
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRegistry {
    pub version: String,
    #[serde(rename = "defaultAppId")]
    pub default_app_id: String,
    pub apps: Vec<AppSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioManifest {
    pub id: String,
    pub title: String,
    pub script: String,
    #[serde(rename = "dataFile")]
    pub data_file: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_one")]
    pub priority: u32,
    #[serde(rename = "hasConfig", default)]
    pub has_config: bool,
}

fn default_one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRuntimeConfig {
    pub engine: String,
    #[serde(rename = "nativeLibrary", default)]
    pub native_library: Option<String>,
    #[serde(rename = "baseAddress", default)]
    pub base_address: Option<String>,
    #[serde(rename = "binarySize", default)]
    pub binary_size: Option<u64>,
    #[serde(default)]
    pub resolution: HashMap<String, u32>,
    #[serde(rename = "defaultAdbPort", default)]
    pub default_adb_port: Option<u16>,
    #[serde(rename = "defaultAdbSerial", default)]
    pub default_adb_serial: Option<String>,
}

fn default_version() -> String {
    "1.0.0".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    pub package: String,
    #[serde(rename = "mainActivity", default)]
    pub main_activity: Option<String>,
    #[serde(default)]
    pub arch: String,
    pub runtime: AppRuntimeConfig,
    pub scenarios: Vec<ScenarioManifest>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountDetails {
    #[serde(rename = "accountType", default)]
    pub account_type: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(rename = "serverGroup", default)]
    pub server_group: String,
    #[serde(rename = "serverName", default)]
    pub server_name: String,
    #[serde(rename = "characterName", default)]
    pub character_name: String,
    #[serde(rename = "characterSlot", default = "default_one")]
    pub character_slot: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AccountsConfig {
    #[serde(rename = "defaultAccount", default)]
    pub default_account: AccountDetails,
    #[serde(default)]
    pub devices: HashMap<String, AccountDetails>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionStep {
    pub step: u32,
    pub action: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(rename = "dialogOption", default)]
    pub dialog_option: Option<String>,
    #[serde(default)]
    pub route: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionManifest {
    pub id: String,
    pub faction: String,
    pub route: String,
    pub npc: String,
    pub map: String,
    #[serde(rename = "requiredLevel", default)]
    pub required_level: u32,
    #[serde(default)]
    pub steps: Vec<FactionStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectDefinition {
    pub sect: String,
    pub branches: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TenSectSupportConfig {
    pub claim_after_join_sect: bool,
    pub claim_lv1: bool,
    pub claim_lv10: bool,
    pub claim_lv70: bool,
    pub boost_lv73_cuu_thien: bool,
    pub faction_side: String,
}

impl Default for TenSectSupportConfig {
    fn default() -> Self {
        Self {
            claim_after_join_sect: true,
            claim_lv1: true,
            claim_lv10: false,
            claim_lv70: false,
            boost_lv73_cuu_thien: false,
            faction_side: "Ngẫu nhiên".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NvChinhTuyenConfig {
    pub auto_join_sect: bool,
    pub sect: String,
    pub branch: String,
    pub equip_newbie_gear: bool,
    pub claim_lv10_gift_7sect: bool,
    #[serde(default)]
    pub ten_sect_support: TenSectSupportConfig,
}

impl Default for NvChinhTuyenConfig {
    fn default() -> Self {
        Self {
            auto_join_sect: false,
            sect: "Võ Đang".to_string(),
            branch: "Tục Gia".to_string(),
            equip_newbie_gear: false,
            claim_lv10_gift_7sect: false,
            ten_sect_support: TenSectSupportConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoordEntry {
    pub map: String,
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NvSuMonConfig {
    pub on_death_enabled: bool,
    pub max_deaths: u32,
    pub on_death_action: String,
    pub cancel_on_task_error: bool,
    pub use_sect_flag: bool,
    pub use_sect_letter: bool,
    pub stop_on_contribution_enabled: bool,
    pub target_contribution: u32,
    pub stop_on_level_enabled: bool,
    pub target_level: u32,
    #[serde(default)]
    pub wolf_coords: Vec<CoordEntry>,
    pub change_wolf_coord_enabled: bool,
    pub change_wolf_coord_sec: u32,
    pub cancel_on_monster_enabled: bool,
    #[serde(default)]
    pub blacklist_monsters: Vec<String>,
}

impl Default for NvSuMonConfig {
    fn default() -> Self {
        Self {
            on_death_enabled: false,
            max_deaths: 3,
            on_death_action: "Dừng chức năng".to_string(),
            cancel_on_task_error: false,
            use_sect_flag: false,
            use_sect_letter: false,
            stop_on_contribution_enabled: false,
            target_contribution: 30,
            stop_on_level_enabled: false,
            target_level: 15,
            wolf_coords: Vec::new(),
            change_wolf_coord_enabled: false,
            change_wolf_coord_sec: 45,
            cancel_on_monster_enabled: false,
            blacklist_monsters: vec![
                "Cô Lâu đao thủ".to_string(),
                "Cô Lâu thương thủ".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NvBatNhaLonConfig {
    pub location_mode: String,
    pub selected_map: String,
    #[serde(default)]
    pub custom_coords: Vec<CoordEntry>,
    pub gather_while_waiting_enabled: bool,
    #[serde(default)]
    pub gather_coords: Vec<CoordEntry>,
    pub move_around_tree: bool,
    pub move_around_mode: String,
    pub enable_auto_attack: bool,
    pub change_coord_on_return_city: bool,
    pub avoid_pk_players: bool,
    pub return_city_when_done: bool,
    pub plant_delay_enabled: bool,
    pub plant_delay_sec: u32,
    pub random_pos_if_blocked: bool,
    pub buy_lo_thuy_when_empty: bool,
    pub buy_lo_thuy_qty: u32,
}

impl Default for NvBatNhaLonConfig {
    fn default() -> Self {
        Self {
            location_mode: "map".to_string(),
            selected_map: "Ngẫu nhiên".to_string(),
            custom_coords: Vec::new(),
            gather_while_waiting_enabled: false,
            gather_coords: Vec::new(),
            move_around_tree: false,
            move_around_mode: "Ngẫu nhiên".to_string(),
            enable_auto_attack: false,
            change_coord_on_return_city: false,
            avoid_pk_players: false,
            return_city_when_done: false,
            plant_delay_enabled: false,
            plant_delay_sec: 10,
            random_pos_if_blocked: true,
            buy_lo_thuy_when_empty: true,
            buy_lo_thuy_qty: 9,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NvBnctConfig {
    pub selected_city: String,
    pub wait_for_bnct_reward: bool,
}

impl Default for NvBnctConfig {
    fn default() -> Self {
        Self {
            selected_city: "Thành hiện tại".to_string(),
            wait_for_bnct_reward: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideQuestItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NvPhuConfig {
    #[serde(default)]
    pub quests: Vec<SideQuestItem>,
    pub unlock_storage_quest: bool,
    pub stop_at_level_enabled: bool,
    pub stop_at_level: u32,
    pub stop_at_reputation_enabled: bool,
    pub stop_at_reputation: u32,
}

impl Default for NvPhuConfig {
    fn default() -> Self {
        Self {
            quests: Vec::new(),
            unlock_storage_quest: false,
            stop_at_level_enabled: false,
            stop_at_level: 30,
            stop_at_reputation_enabled: false,
            stop_at_reputation: 300,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProfileStore {
    base_dir: PathBuf,
}

impl Default for ProfileStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfileStore {
    pub fn new() -> Self {
        let base_dir = Self::find_profiles_dir();
        Self { base_dir }
    }

    pub fn base_dir(&self) -> &std::path::Path {
        &self.base_dir
    }

    fn find_profiles_dir() -> PathBuf {
        if let Ok(env_path) = std::env::var("ATFARM_PROFILES_DIR") {
            let p = PathBuf::from(env_path);
            if p.exists() {
                return p;
            }
        }
        let candidates = [
            PathBuf::from("profiles"),
            PathBuf::from("../profiles"),
            PathBuf::from("../../profiles"),
        ];
        for c in &candidates {
            if c.join("registry.json").exists() {
                if let Ok(canon) = c.canonicalize() {
                    return canon;
                }
                return c.clone();
            }
        }
        PathBuf::from("profiles")
    }

    pub fn get_registry(&self) -> Result<AppRegistry, String> {
        let reg_path = self.base_dir.join("registry.json");
        let content = fs::read_to_string(&reg_path)
            .map_err(|e| format!("Không đọc được registry.json tại {:?}: {e}", reg_path))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse registry.json: {e}"))
    }

    pub fn get_app_profile(&self, app_id: &str) -> Result<AppProfile, String> {
        let app_dir = self.base_dir.join(app_id);
        let app_path = app_dir.join("app.json");
        let content = fs::read_to_string(&app_path)
            .map_err(|e| format!("Không đọc được app.json cho app '{app_id}' tại {:?}: {e}", app_path))?;
        let mut profile: AppProfile = serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse app.json cho app '{app_id}': {e}"))?;

        let scenarios_path = app_dir.join("scenarios.json");
        if scenarios_path.exists() {
            if let Ok(sc_content) = fs::read_to_string(&scenarios_path) {
                if let Ok(sc_list) = serde_json::from_str::<Vec<ScenarioManifest>>(&sc_content) {
                    profile.scenarios = sc_list;
                }
            }
        }
        Ok(profile)
    }

    pub fn get_accounts(&self, app_id: &str) -> Result<AccountsConfig, String> {
        let acc_path = self.base_dir.join(app_id).join("accounts.json");
        if !acc_path.exists() {
            return Ok(AccountsConfig::default());
        }
        let content = fs::read_to_string(&acc_path)
            .map_err(|e| format!("Không đọc được accounts.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse accounts.json: {e}"))
    }

    pub fn save_accounts(&self, app_id: &str, accounts: &AccountsConfig) -> Result<(), String> {
        let acc_path = self.base_dir.join(app_id).join("accounts.json");
        let json_str = serde_json::to_string_pretty(accounts)
            .map_err(|e| format!("Lỗi serialize accounts: {e}"))?;
        fs::write(&acc_path, json_str)
            .map_err(|e| format!("Không ghi được accounts.json: {e}"))
    }

    pub fn get_telemetry(&self, app_id: &str) -> Result<serde_json::Value, String> {
        let telem_path = self.base_dir.join(app_id).join("telemetry.json");
        if !telem_path.exists() {
            return Ok(serde_json::json!({}));
        }
        let content = fs::read_to_string(&telem_path)
            .map_err(|e| format!("Không đọc được telemetry.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse telemetry.json: {e}"))
    }

    pub fn get_factions(&self, app_id: &str) -> Result<Vec<FactionManifest>, String> {
        let factions_dir = self.base_dir.join(app_id).join("factions");
        if !factions_dir.exists() {
            return Ok(Vec::new());
        }
        let mut list = Vec::new();
        if let Ok(entries) = fs::read_dir(&factions_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    if let Ok(content) = fs::read_to_string(&path) {
                        if let Ok(fac) = serde_json::from_str::<FactionManifest>(&content) {
                            list.push(fac);
                        }
                    }
                }
            }
        }
        list.sort_by(|a, b| a.faction.cmp(&b.faction).then(a.route.cmp(&b.route)));
        Ok(list)
    }

    pub fn get_scenario_data(&self, app_id: &str, file_rel_path: &str) -> Result<serde_json::Value, String> {
        let path = self.base_dir.join(app_id).join(file_rel_path);
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được file {:?}: {e}", path))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse JSON file {:?}: {e}", path))
    }

    pub fn save_scenario_data(&self, app_id: &str, file_rel_path: &str, data: &serde_json::Value) -> Result<(), String> {
        let path = self.base_dir.join(app_id).join(file_rel_path);
        let json_str = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Lỗi serialize scenario data: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được file {:?}: {e}", path))
    }

    pub fn get_ldplayer_settings(&self) -> LdPlayerSettings {
        let path = self.base_dir.join("ldplayer_settings.json");
        if !path.exists() {
            return LdPlayerSettings::default();
        }
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(settings) = serde_json::from_str::<LdPlayerSettings>(&content) {
                return settings;
            }
        }
        LdPlayerSettings::default()
    }

    pub fn save_ldplayer_settings(&self, settings: &LdPlayerSettings) -> Result<(), String> {
        let path = self.base_dir.join("ldplayer_settings.json");
        let json_str = serde_json::to_string_pretty(settings)
            .map_err(|e| format!("Lỗi serialize ldplayer_settings: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được ldplayer_settings.json: {e}"))
    }

    pub fn get_sect_registry(&self, app_id: &str) -> Result<Vec<SectDefinition>, String> {
        let path = self.base_dir.join(app_id).join("factions").join("registry.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được factions/registry.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse factions/registry.json: {e}"))
    }

    pub fn get_nv_chinhtuyen_config(&self, app_id: &str) -> Result<NvChinhTuyenConfig, String> {
        let path = self.base_dir.join(app_id).join("data").join("nv-chinhtuyen.json");
        if !path.exists() {
            return Ok(NvChinhTuyenConfig::default());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được nv-chinhtuyen.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse nv-chinhtuyen.json: {e}"))
    }

    pub fn save_nv_chinhtuyen_config(&self, app_id: &str, config: &NvChinhTuyenConfig) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("nv-chinhtuyen.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize nv-chinhtuyen.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được nv-chinhtuyen.json: {e}"))
    }

    pub fn get_sumon_monsters(&self, app_id: &str) -> Result<Vec<String>, String> {
        let path = self.base_dir.join(app_id).join("data").join("sumon-monsters.json");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được sumon-monsters.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse sumon-monsters.json: {e}"))
    }

    pub fn get_nv_sumon_config(&self, app_id: &str) -> Result<NvSuMonConfig, String> {
        let path = self.base_dir.join(app_id).join("data").join("nv-sumon.json");
        if !path.exists() {
            return Ok(NvSuMonConfig::default());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được nv-sumon.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse nv-sumon.json: {e}"))
    }

    pub fn save_nv_sumon_config(&self, app_id: &str, config: &NvSuMonConfig) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("nv-sumon.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize nv-sumon.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được nv-sumon.json: {e}"))
    }

    pub fn get_nv_batnha_lon_config(&self, app_id: &str) -> Result<NvBatNhaLonConfig, String> {
        let path = self.base_dir.join(app_id).join("data").join("nv-batnha-lon.json");
        if !path.exists() {
            return Ok(NvBatNhaLonConfig::default());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được nv-batnha-lon.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse nv-batnha-lon.json: {e}"))
    }

    pub fn save_nv_batnha_lon_config(&self, app_id: &str, config: &NvBatNhaLonConfig) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("nv-batnha-lon.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize nv-batnha-lon.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được nv-batnha-lon.json: {e}"))
    }

    pub fn get_nv_bnct_config(&self, app_id: &str) -> Result<NvBnctConfig, String> {
        let path = self.base_dir.join(app_id).join("data").join("nv-bnct.json");
        if !path.exists() {
            return Ok(NvBnctConfig::default());
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được nv-bnct.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse nv-bnct.json: {e}"))
    }

    pub fn save_nv_bnct_config(&self, app_id: &str, config: &NvBnctConfig) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("nv-bnct.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize nv-bnct.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được nv-bnct.json: {e}"))
    }

    pub fn get_nv_phu_config(&self, app_id: &str) -> Result<NvPhuConfig, String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        let path = data_dir.join("nv-phu.json");
        if path.exists() {
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("Không đọc được nv-phu.json: {e}"))?;
            return serde_json::from_str(&content)
                .map_err(|e| format!("Lỗi parse nv-phu.json: {e}"));
        }
        let mut cfg = NvPhuConfig::default();
        let list_path = data_dir.join("nv-phu-list.json");
        if list_path.exists() {
            if let Ok(list_content) = fs::read_to_string(&list_path) {
                if let Ok(items) = serde_json::from_str::<Vec<SideQuestItem>>(&list_content) {
                    cfg.quests = items;
                }
            }
        }
        Ok(cfg)
    }

    pub fn save_nv_phu_config(&self, app_id: &str, config: &NvPhuConfig) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("nv-phu.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize nv-phu.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được nv-phu.json: {e}"))
    }

    pub fn copy_device_config(
        &self,
        app_id: &str,
        from_device: &str,
        to_devices: &[String],
    ) -> Result<String, String> {
        let accounts = self.get_accounts(app_id)?;
        let mut updated_accounts = accounts.clone();
        if let Some(src_acc) = accounts.devices.get(from_device) {
            for target in to_devices {
                if target != from_device {
                    updated_accounts
                        .devices
                        .insert(target.clone(), src_acc.clone());
                }
            }
            self.save_accounts(app_id, &updated_accounts)?;
        }

        // Also copy per-device scenario overrides if present
        let data_dir = self.base_dir.join(app_id).join("data");
        let devices_dir = data_dir.join("devices");
        let safe_src = from_device.replace([':', '.'], "_");
        let src_dir = devices_dir.join(&safe_src);
        if src_dir.exists() {
            for target in to_devices {
                if target == from_device {
                    continue;
                }
                let safe_dst = target.replace([':', '.'], "_");
                let dst_dir = devices_dir.join(&safe_dst);
                let _ = fs::create_dir_all(&dst_dir);
                if let Ok(entries) = fs::read_dir(&src_dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            if let Some(fname) = p.file_name() {
                                let _ = fs::copy(&p, dst_dir.join(fname));
                            }
                        }
                    }
                }
            }
        }

        Ok(format!(
            "Đã sao chép cấu hình từ {from_device} sang {} giả lập.",
            to_devices.len()
        ))
    }

    pub fn reset_device_config(&self, app_id: &str, device: &str) -> Result<String, String> {
        let mut accounts = self.get_accounts(app_id)?;
        accounts.devices.remove(device);
        self.save_accounts(app_id, &accounts)?;

        let safe_dev = device.replace([':', '.'], "_");
        let dev_dir = self.base_dir.join(app_id).join("data").join("devices").join(&safe_dev);
        if dev_dir.exists() {
            let _ = fs::remove_dir_all(&dev_dir);
        }

        // Reset shared task defaults
        let _ = self.save_nv_chinhtuyen_config(app_id, &NvChinhTuyenConfig::default());
        let _ = self.save_nv_sumon_config(app_id, &NvSuMonConfig::default());
        let _ = self.save_nv_batnha_lon_config(app_id, &NvBatNhaLonConfig::default());
        let _ = self.save_nv_bnct_config(app_id, &NvBnctConfig::default());
        let mut nvp = NvPhuConfig::default();
        if let Ok(list_content) = fs::read_to_string(
            self.base_dir.join(app_id).join("data").join("nv-phu-list.json"),
        ) {
            if let Ok(items) = serde_json::from_str::<Vec<SideQuestItem>>(&list_content) {
                nvp.quests = items;
            }
        }
        let _ = self.save_nv_phu_config(app_id, &nvp);

        Ok(format!("Đã khôi phục cấu hình mặc định cho giả lập {device}."))
    }

    pub fn get_utilities_config(&self, app_id: &str) -> Result<serde_json::Value, String> {
        let path = self.base_dir.join(app_id).join("data").join("utilities.json");
        if !path.exists() {
            return Ok(serde_json::json!({}));
        }
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Không đọc được utilities.json: {e}"))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Lỗi parse utilities.json: {e}"))
    }

    pub fn save_utilities_config(
        &self,
        app_id: &str,
        config: &serde_json::Value,
    ) -> Result<(), String> {
        let data_dir = self.base_dir.join(app_id).join("data");
        if !data_dir.exists() {
            fs::create_dir_all(&data_dir)
                .map_err(|e| format!("Không tạo được thư mục data: {e}"))?;
        }
        let path = data_dir.join("utilities.json");
        let json_str = serde_json::to_string_pretty(config)
            .map_err(|e| format!("Lỗi serialize utilities.json: {e}"))?;
        fs::write(&path, json_str)
            .map_err(|e| format!("Không ghi được utilities.json: {e}"))
    }
}
