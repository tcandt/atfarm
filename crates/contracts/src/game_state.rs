use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Canonical synthetic dialog IDs derived from verified JX2 UI singletons (SPEC_04).
/// - `DIALOG_ID_INFO_CONFIRM` (9001): `KUiInformation` OK/Cancel popup visible (`m_Style & 0x80000000`)
/// - `DIALOG_ID_TALK_ADVANCE` (9002): `KUiInformation2` text-only `Talk(...)` dialog visible (`m_Style & 0x80000000`)
/// - `DIALOG_ID_MSGSEL_BASE + N` (9100..=9199): `KUiMsgSel` multi-option NPC dialog visible with `N` options
pub const DIALOG_ID_INFO_CONFIRM: u32 = 9001;
pub const DIALOG_ID_TALK_ADVANCE: u32 = 9002;
pub const DIALOG_ID_MSGSEL_BASE: u32 = 9100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerValueType {
    U32,
    I32,
    U16,
    I16,
    U8,
    I8,
    F32,
    U8Bool,
    U32Nonzero,
    U32HighBit,
    Ptr32,
    Utf8Zstr64,
    Utf8Zstr128,
    Utf8Zstr256,
    Tcvn3Zstr128,
    Tcvn3Zstr256,
}

impl PointerValueType {
    pub fn byte_len(self) -> usize {
        match self {
            PointerValueType::U32
            | PointerValueType::I32
            | PointerValueType::F32
            | PointerValueType::U32Nonzero
            | PointerValueType::U32HighBit
            | PointerValueType::Ptr32 => 4,
            PointerValueType::U16 | PointerValueType::I16 => 2,
            PointerValueType::U8 | PointerValueType::I8 | PointerValueType::U8Bool => 1,
            PointerValueType::Utf8Zstr64 => 64,
            PointerValueType::Utf8Zstr128 | PointerValueType::Tcvn3Zstr128 => 128,
            PointerValueType::Utf8Zstr256 | PointerValueType::Tcvn3Zstr256 => 256,
        }
    }

    pub fn from_str_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "u32" => Some(Self::U32),
            "i32" => Some(Self::I32),
            "u16" => Some(Self::U16),
            "i16" => Some(Self::I16),
            "u8" => Some(Self::U8),
            "i8" => Some(Self::I8),
            "f32" => Some(Self::F32),
            "u8_bool" => Some(Self::U8Bool),
            "u32_nonzero" => Some(Self::U32Nonzero),
            "u32_high_bit" => Some(Self::U32HighBit),
            "ptr32" => Some(Self::Ptr32),
            "utf8_zstr_64" => Some(Self::Utf8Zstr64),
            "utf8_zstr_128" => Some(Self::Utf8Zstr128),
            "utf8_zstr_256" => Some(Self::Utf8Zstr256),
            "tcvn3_zstr_128" => Some(Self::Tcvn3Zstr128),
            "tcvn3_zstr_256" => Some(Self::Tcvn3Zstr256),
            _ => None,
        }
    }
}

/// Core-RAM `KTask::nSave[]` contiguous span spec (read directly without opening Quest UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KTaskCoreSpec {
    pub base_rva: u64,
    pub array_offset: u64,
    pub max_task: u32,
    pub span_start: u32,
    pub span_count: u32,
    #[serde(default)]
    pub extra_var_ids: Vec<u32>,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointerChainSpec {
    pub base_rva: u64,
    pub base_rva_hex: String,
    #[serde(default)]
    pub offsets: Vec<i64>,
    pub value_type: PointerValueType,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub evidence: Option<String>,
}

impl PointerChainSpec {
    pub fn new(
        base_rva: u64,
        offsets: Vec<i64>,
        value_type: PointerValueType,
        verified: bool,
        evidence: Option<String>,
    ) -> Self {
        Self {
            base_rva,
            base_rva_hex: format!("0x{base_rva:X}"),
            offsets,
            value_type,
            verified,
            evidence,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetrySymbol {
    pub name: String,
    pub group: String,
    pub category: String,
    pub rva: u64,
    pub rva_hex: String,
    pub verified: bool,
    pub evidence: Option<String>,
}

impl TelemetrySymbol {
    pub fn new(
        name: impl Into<String>,
        group: impl Into<String>,
        category: impl Into<String>,
        rva: u64,
        verified: bool,
        evidence: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            group: group.into(),
            category: category.into(),
            rva,
            rva_hex: format!("0x{rva:X}"),
            verified,
            evidence,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryManifest {
    pub target_package: String,
    pub main_activity: String,
    pub native_library: String,
    pub architecture: String,
    pub expected_sha256: Vec<String>,
    /// Explicit KHT2 profile. Omitted configuration always selects stock.
    #[serde(default = "stock_pin_profile")]
    pub pin_profile: String,
    pub symbols: Vec<TelemetrySymbol>,
    #[serde(default)]
    pub pointer_chains: BTreeMap<String, PointerChainSpec>,
    #[serde(default)]
    pub ktask_core: Option<KTaskCoreSpec>,
}

/// Exact bytes retained only for an open, coherent MsgSel. Not a server ACK.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MsgSelIdentity {
    pub self_va: u32,
    pub page: i32,
    pub uparam: u32,
    pub option_hex: Vec<String>,
}

fn stock_pin_profile() -> String { "stock_10384".into() }
pub const KHT2_STOCK_SHA256: &str = "5707deb382eb6979af03504d5238dc7deb866385b4ae38d7637bf1cc6b219b5c";
/// B11 operator-approved host (post-round-7); critical sections/RVAs match stock (pin-review).
pub const KHT2_COEXIST_SHA256: &str = "e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e";
pub const KHT2_PIN_STOCK: &str = "stock_10384";
pub const KHT2_PIN_COEXIST: &str = "coexist_autokht_10384";
/// The only two runtime pin profiles authorized by the operator (AGENTS.md §5.1).
pub const KHT2_PIN_PROFILES: [&str; 2] = [KHT2_PIN_STOCK, KHT2_PIN_COEXIST];
/// `InstanceProfile.extensions` key holding the per-device explicit pin selection.
pub const KHT2_PIN_PROFILE_EXTENSION_KEY: &str = "kht2_pin_profile";

#[cfg(test)]
mod b10_pin_tests {
    use super::*;
    #[test]
    fn u182_two_pin_profiles_require_explicit_selection_and_reject_unknown_hashes() {
        let mut m=TelemetryManifest::from_json_value(&serde_json::json!({
            "expected_sha256":[KHT2_STOCK_SHA256,KHT2_COEXIST_SHA256,"a".repeat(64)]
        }));
        assert_eq!(m.pin_profile,"stock_10384");
        assert!(m.is_sha256_allowed(KHT2_STOCK_SHA256));
        assert!(!m.is_sha256_allowed(KHT2_COEXIST_SHA256));
        assert!(!m.is_sha256_allowed(&"a".repeat(64)));
        m.pin_profile="coexist_autokht_10384".into();
        assert!(m.is_sha256_allowed(KHT2_COEXIST_SHA256));
        assert!(!m.is_sha256_allowed(KHT2_STOCK_SHA256));
        assert!(!m.is_sha256_allowed("f62e879e2418cfb5945c5aa66279c523a7676107df49273b106dfe5f88a3091d"));
        assert!(!m.is_sha256_allowed("659ff65a384c9b9e425b2d311d524bb41aaeb0d9e6809bf77e6646b5a2d4059e"));
        assert!(!m.is_sha256_allowed("bd3e50ad85f7aab918ab2eee36359e826c434e9b069a42b0f57bf12b5ee82bfb"));
        m.pin_profile="unknown".into();
        assert!(!m.is_sha256_allowed(KHT2_COEXIST_SHA256));
        m.pin_profile="coexist_autokht_10384".into();m.expected_sha256.clear();
        assert!(!m.is_sha256_allowed(KHT2_COEXIST_SHA256));
    }

    #[test]
    fn u183_explicit_pin_selection_accepts_only_authorized_profiles() {
        let file = serde_json::json!({"pin_profile":"stock_10384","expected_sha256":[KHT2_STOCK_SHA256]});
        let mut m = TelemetryManifest::from_json_value(&file);
        assert!(!m.is_sha256_allowed(KHT2_COEXIST_SHA256));
        m.apply_explicit_kht2_pin_profile(" coexist_autokht_10384 ").unwrap();
        assert!(m.is_sha256_allowed(KHT2_COEXIST_SHA256));
        assert!(!m.is_sha256_allowed(KHT2_STOCK_SHA256));
        let mut bad = TelemetryManifest::from_json_value(&file);
        assert!(bad.apply_explicit_kht2_pin_profile("auto").is_err());
        assert_eq!(bad.pin_profile, "stock_10384");
        assert!(!bad.is_sha256_allowed(KHT2_COEXIST_SHA256));
        assert_eq!(TelemetryManifest::kht2_profile_for_sha256(KHT2_COEXIST_SHA256), Some(KHT2_PIN_COEXIST));
        assert_eq!(TelemetryManifest::kht2_profile_for_sha256(&"a".repeat(64)), None);
    }
}

impl Default for TelemetryManifest {
    fn default() -> Self {
        Self {
            target_package: "com.tepaylink.kiemhieptinh2mobile".to_string(),
            main_activity: "org.cocos2dx.cpp.AppActivity".to_string(),
            native_library: "libMyGame.so".to_string(),
            architecture: "x86".to_string(),
            expected_sha256: Vec::new(),
            pin_profile: stock_pin_profile(),
            symbols: Vec::new(),
            pointer_chains: BTreeMap::new(),
            ktask_core: None,
        }
    }
}

impl TelemetryManifest {
    /// Parses both SPEC_02 normalized telemetry.json and legacy nested `symbols.{group}[]` schema.
    pub fn from_json_value(value: &serde_json::Value) -> Self {
        let target_package = value
            .get("target_package")
            .or_else(|| value.get("target"))
            .and_then(|v| v.as_str())
            .unwrap_or("com.tepaylink.kiemhieptinh2mobile")
            .to_string();

        let main_activity = value
            .get("main_activity")
            .or_else(|| value.get("mainActivity"))
            .and_then(|v| v.as_str())
            .unwrap_or("org.cocos2dx.cpp.AppActivity")
            .to_string();

        let inspection = value.get("inspection");
        let native_library = value
            .get("native_library")
            .or_else(|| inspection.and_then(|i| i.get("nativeLibrary")))
            .and_then(|v| v.as_str())
            .unwrap_or("libMyGame.so")
            .to_string();

        let architecture = value
            .get("architecture")
            .or_else(|| inspection.and_then(|i| i.get("architecture")))
            .and_then(|v| v.as_str())
            .unwrap_or("x86")
            .to_string();

        let expected_sha256: Vec<String> = value
            .get("expected_sha256")
            .or_else(|| inspection.and_then(|i| i.get("expected_sha256")))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|item| item.as_str())
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))
                    .collect()
            })
            .unwrap_or_default();

        let mut symbols = Vec::new();
        if let Some(raw_symbols) = value.get("symbols") {
            if let Some(arr) = raw_symbols.as_array() {
                for item in arr {
                    if let Some(sym) = parse_symbol_item(item, None) {
                        symbols.push(sym);
                    }
                }
            } else if let Some(obj) = raw_symbols.as_object() {
                let ordered_groups = ["auth", "server", "character", "tasks"];
                for group in ordered_groups {
                    if let Some(arr) = obj.get(group).and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(sym) = parse_symbol_item(item, Some(group)) {
                                symbols.push(sym);
                            }
                        }
                    }
                }
                for (group, val) in obj {
                    if ordered_groups.contains(&group.as_str()) {
                        continue;
                    }
                    if let Some(arr) = val.as_array() {
                        for item in arr {
                            if let Some(sym) = parse_symbol_item(item, Some(group.as_str())) {
                                symbols.push(sym);
                            }
                        }
                    }
                }
            }
        }

        let mut pointer_chains = BTreeMap::new();
        if let Some(chains_obj) = value.get("pointer_chains").and_then(|v| v.as_object()) {
            for (key, item) in chains_obj {
                if let Some(spec) = parse_pointer_chain_item(item) {
                    pointer_chains.insert(key.clone(), spec);
                }
            }
        }

        let ktask_core = value.get("ktask_core").and_then(|obj| {
            let base_rva = obj.get("base_rva").and_then(parse_u64_hex_or_dec)?;
            let array_offset = obj.get("array_offset").and_then(parse_u64_hex_or_dec)?;
            let max_task = obj.get("max_task").and_then(|v| v.as_u64()).unwrap_or(5000) as u32;
            let span_start = obj.get("span_start").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let span_count = obj
                .get("span_count")
                .and_then(|v| v.as_u64())
                .unwrap_or(128) as u32;
            let extra_var_ids = obj
                .get("extra_var_ids")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_u64().map(|n| n as u32))
                        .collect()
                })
                .unwrap_or_default();
            let verified = obj
                .get("verified")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            Some(KTaskCoreSpec {
                base_rva,
                array_offset,
                max_task,
                span_start,
                span_count,
                extra_var_ids,
                verified,
            })
        });

        Self {
            target_package,
            main_activity,
            native_library,
            architecture,
            expected_sha256,
            pin_profile: value.get("pin_profile").and_then(|v| v.as_str())
                .unwrap_or("stock_10384").to_owned(),
            symbols,
            pointer_chains,
            ktask_core,
        }
    }

    pub fn is_sha256_allowed(&self, actual_sha256: &str) -> bool {
        if self.expected_sha256.is_empty() {
            return false;
        }
        let normalized = actual_sha256.trim().to_ascii_lowercase();
        if normalized.len() != 64 || !normalized.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
        if self.target_package == "com.tepaylink.kiemhieptinh2mobile" {
            return self.selected_kht2_sha256().is_some_and(|pin| pin == normalized);
        }
        self.expected_sha256.iter().any(|h| h == &normalized)
    }

    /// Applies an explicit operator selection of one of the two authorized KHT2 pin profiles
    /// (per-device persisted setting or `ATFARM_KHT2_PIN_PROFILE`). Unknown names are rejected
    /// so the manifest stays fail-closed on its file/default (`stock_10384`).
    pub fn apply_explicit_kht2_pin_profile(&mut self, profile: &str) -> Result<(), String> {
        let profile = profile.trim();
        if !KHT2_PIN_PROFILES.contains(&profile) {
            return Err(format!(
                "Hồ sơ pin '{profile}' không thuộc danh sách được ủy quyền ({}).",
                KHT2_PIN_PROFILES.join(", ")
            ));
        }
        self.pin_profile = profile.to_owned();
        self.expected_sha256 = vec![KHT2_STOCK_SHA256.into(), KHT2_COEXIST_SHA256.into()];
        Ok(())
    }

    /// Name of the authorized KHT2 profile whose pin equals `actual_sha256`, if any.
    pub fn kht2_profile_for_sha256(actual_sha256: &str) -> Option<&'static str> {
        let normalized = actual_sha256.trim().to_ascii_lowercase();
        if normalized == KHT2_STOCK_SHA256 {
            Some(KHT2_PIN_STOCK)
        } else if normalized == KHT2_COEXIST_SHA256 {
            Some(KHT2_PIN_COEXIST)
        } else {
            None
        }
    }

    pub fn selected_kht2_sha256(&self) -> Option<&'static str> {
        let pin = match self.pin_profile.as_str() {
            "stock_10384" => KHT2_STOCK_SHA256,
            "coexist_autokht_10384" => KHT2_COEXIST_SHA256,
            _ => return None,
        };
        self.expected_sha256.iter().any(|hash| hash == pin).then_some(pin)
    }

    pub fn symbol_rva(&self, name: &str) -> Option<u64> {
        self.symbols.iter().find(|s| s.name == name).map(|s| s.rva)
    }
}

fn parse_symbol_item(
    item: &serde_json::Value,
    default_group: Option<&str>,
) -> Option<TelemetrySymbol> {
    let name = item.get("name").and_then(|v| v.as_str())?.to_string();
    let rva = item
        .get("rva")
        .or_else(|| item.get("offset"))
        .and_then(|v| {
            if let Some(n) = v.as_u64() {
                Some(n)
            } else if let Some(s) = v.as_str() {
                let clean = s.trim();
                if let Some(hex) = clean
                    .strip_prefix("0x")
                    .or_else(|| clean.strip_prefix("0X"))
                {
                    u64::from_str_radix(hex, 16).ok()
                } else {
                    clean.parse::<u64>().ok()
                }
            } else {
                None
            }
        })?;
    let group = item
        .get("group")
        .and_then(|v| v.as_str())
        .or(default_group)
        .unwrap_or("runtime")
        .to_string();
    let category = item
        .get("category")
        .and_then(|v| v.as_str())
        .unwrap_or("ui")
        .to_string();
    let verified = item
        .get("verified")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let evidence = item
        .get("evidence")
        .and_then(|v| v.as_str())
        .map(String::from);
    Some(TelemetrySymbol::new(
        name, group, category, rva, verified, evidence,
    ))
}

fn parse_u64_hex_or_dec(v: &serde_json::Value) -> Option<u64> {
    if let Some(n) = v.as_u64() {
        Some(n)
    } else if let Some(s) = v.as_str() {
        let clean = s.trim();
        if let Some(hex) = clean
            .strip_prefix("0x")
            .or_else(|| clean.strip_prefix("0X"))
        {
            u64::from_str_radix(hex, 16).ok()
        } else {
            clean.parse::<u64>().ok()
        }
    } else {
        None
    }
}

fn parse_i64_hex_or_dec(v: &serde_json::Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        Some(n)
    } else if let Some(n) = v.as_u64() {
        i64::try_from(n).ok()
    } else if let Some(s) = v.as_str() {
        let clean = s.trim();
        if let Some(rest) = clean.strip_prefix('-') {
            let mag = if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
            {
                i64::from_str_radix(hex, 16).ok()?
            } else {
                rest.parse::<i64>().ok()?
            };
            Some(-mag)
        } else if let Some(hex) = clean
            .strip_prefix("0x")
            .or_else(|| clean.strip_prefix("0X"))
        {
            i64::from_str_radix(hex, 16).ok()
        } else {
            clean.parse::<i64>().ok()
        }
    } else {
        None
    }
}

fn parse_pointer_chain_item(item: &serde_json::Value) -> Option<PointerChainSpec> {
    let base_rva = item
        .get("base_rva")
        .or_else(|| item.get("baseRva"))
        .and_then(parse_u64_hex_or_dec)?;
    let value_type_str = item
        .get("value_type")
        .or_else(|| item.get("valueType"))
        .and_then(|v| v.as_str())?;
    let value_type = PointerValueType::from_str_name(value_type_str)?;
    let offsets = item
        .get("offsets")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(parse_i64_hex_or_dec).collect())
        .unwrap_or_default();
    let verified = item
        .get("verified")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let evidence = item
        .get("evidence")
        .and_then(|v| v.as_str())
        .map(String::from);
    Some(PointerChainSpec::new(
        base_rva, offsets, value_type, verified, evidence,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScreenState {
    Splash,
    Login,
    SelectServer,
    SelectRole,
    LoadingMap,
    InGame,
    DisconnectedModal,
    DuplicateLoginModal,
    MaintenanceModal,
    Unknown { signature: String },
}

impl ScreenState {
    pub fn label_vi(&self) -> &'static str {
        match self {
            ScreenState::Splash => "Màn hình chờ",
            ScreenState::Login => "Đăng nhập",
            ScreenState::SelectServer => "Chọn máy chủ",
            ScreenState::SelectRole => "Chọn nhân vật",
            ScreenState::LoadingMap => "Đang tải bản đồ",
            ScreenState::InGame => "Trong game",
            ScreenState::DisconnectedModal => "Mất kết nối",
            ScreenState::DuplicateLoginModal => "Đăng nhập trùng",
            ScreenState::MaintenanceModal => "Bảo trì máy chủ",
            ScreenState::Unknown { .. } => "Không xác định",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveMission {
    pub mission_id: u32,
    pub step_id: Option<u32>,
    pub progress_current: u32,
    pub progress_target: u32,
    pub hyperlink_payload: Option<String>,
}

/// Snapshot of a nearby player entity read from `NpcPool` (`m_Kind == 5`, SPEC_04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NearbyPlayerSnapshot {
    pub npc_id: u32,
    pub npc_index: i32,
    pub name: String,
    pub map_id: u32,
    pub level: u32,
    pub pos_x: i32,
    pub pos_y: i32,
    #[serde(default)]
    pub in_team: bool,
    #[serde(default)]
    pub refuse_team: bool,
    /// Observed normal PK mode. Missing telemetry is unknown, never Luyện Công.
    #[serde(default)]
    pub pk_mode: Option<crate::quest::PkMode>,
}

/// Inventory / equipment item snapshot read directly from `KItemList + 0x2D0` & `ItemPool` (`SPEC_05`/`SPEC_06`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BagItemSnapshot {
    pub slot: u16,
    pub n_idx: i32,
    /// `1 = room_equip (đang mặc)`, `2 = room_equipment (hành trang)`, `3 = repository`
    pub place: i32,
    pub dw_id: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub count: u32,
    pub max_count: u32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default)]
    pub level_req: u16,
    #[serde(default)]
    pub magic_type: i32,
    #[serde(default)]
    pub quality_tier: u32,
    #[serde(default)]
    pub sect_flag: u32,
    /// `true` nếu trang bị chưa giám định (`KItem+0xB84` bit 0 == 0 hoặc `KItem+0xB90 > 0`, `SPEC_16`).
    #[serde(default)]
    pub is_unidentified: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub repair: Option<crate::RepairItemFacts>,
}

/// Base skill level from KNpc + 0x6FFC, physical slots 1..=63; no native getter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnedSkillSnapshot {
    pub skill_id: u32,
    pub level: u16,
}

/// Read-only combat prerequisites from the pinned native skill manager.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatSkillSnapshot {
    pub skill_id: u16,
    pub level: u16,
    pub style: i32,
    pub radius_mps: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CombatRamSnapshot {
    /// Pinned SkillOperation right-target branch moves instead of arming when set.
    /// This does not establish a server safe-zone or an m_FightMode offset.
    #[serde(default)]
    pub right_target_moves_only: Option<bool>,
    pub normal_skill_id: Option<u16>,
    pub doing: Option<i32>,
    pub current_skill_id: Option<u16>,
    pub skills: Vec<CombatSkillSnapshot>,
    pub target_id: Option<u32>,
    pub target_mps: Option<crate::MpsCoord>,
    #[serde(default)]
    pub cast_state: Option<String>,
    /// Identity-checked NPC facts sampled together with player MPS and bindings.
    /// The client context may clear independently of the engine's sticky target.
    #[serde(default)]
    pub targets: Vec<CombatTargetSnapshot>,
    #[serde(default)]
    pub coherent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatTargetSnapshot {
    pub dw_id: u32,
    pub npc_index: i32,
    pub map_id: u32,
    pub mps: crate::MpsCoord,
    pub hp: i32,
    pub hp_max: i32,
}

/// Combat entity from NpcPool: KNpc+0xD4:i32 must be 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MonsterSnapshot {
    pub npc_id: u32,
    pub npc_index: i32,
    pub kind: u8,
    /// Historical +0x71 template byte retained for diagnostics, never classification.
    #[serde(default)]
    pub raw_kind: i8,
    #[serde(default)]
    pub template_key: Option<u32>,
    pub name: String,
    pub map_id: u32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub hp: i32,
    pub hp_max: i32,
}

/// Shop item entry scanned from `KUiShop` (`+0x208`/`+0x20C`) & `KBuySell` (`SPEC_07`/`SPEC_08`).
pub fn kht2_map_name(map_id: u32) -> Option<String> {
    static NAMES: std::sync::OnceLock<BTreeMap<u32, String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let raw = include_str!("../../../profiles/kht2/kb/maps_catalog.json");
        serde_json::from_str::<serde_json::Value>(raw).ok()
            .and_then(|v| v.get("maps").and_then(|m| m.as_array()).cloned())
            .unwrap_or_default().into_iter().filter_map(|m| {
                Some((u32::try_from(m.get("map_id")?.as_u64()?).ok()?, m.get("name")?.as_str()?.to_string()))
            }).collect()
    }).get(&map_id).cloned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ShopItemSnapshot {
    pub n_idx: i32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub level_req: u16,
    pub price_xu: u32,
    pub name: String,
}

/// Live ground drop object scanned from `KObjSet` (`[g_pCoreShell + 0x2AD55C]`, `SPEC_08`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GroundItemSnapshot {
    pub obj_index: i32,
    pub obj_id: u32,
    pub kind: i32,
    pub name: String,
    pub map_id: u32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub item_key: u32,
    pub genre: u8,
    pub detail: u8,
    pub particular: u16,
    pub quality_tier: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct QuestExecutionAudit {
    #[serde(default)]
    pub last_interact_npc_id: Option<u32>,
    #[serde(default)]
    pub last_interact_npc_name: Option<String>,
    #[serde(default)]
    pub last_interact_map_id: Option<u32>,
    pub observed_ticks: u64,
    pub combat_actions_dispatched: u64,
    pub loot_actions_dispatched: u64,
    pub premature_loot_before_kill: u64,
    pub party_actions_dispatched: u64,
    pub action_failures: u64,
    pub verified_monster_events: u64,
    pub last_action_at_ms: Option<u64>,
    pub last_action: Option<String>,
    #[serde(default)]
    pub walk_actions_dispatched: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NavigationTelemetry {
    pub path_plans: u64,
    pub waypoint_cache_hits: u64,
    pub duplicate_walks_suppressed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldSnapshot {
    #[serde(default)]
    pub device_id: String,
    // 1. Meta
    pub captured_at_ms: u64,
    pub pid: u32,
    pub lib_base_va: u64,
    pub sha256_verified: bool,
    pub read_latency_ms: u64,
    pub integrity_ok: bool,

    // 2. Screen
    pub screen: ScreenState,

    // 3. Character
    pub role_name: Option<String>,
    pub level: Option<u32>,
    pub hp: Option<u32>,
    pub hp_max: Option<u32>,
    pub mp: Option<u32>,
    pub mp_max: Option<u32>,
    pub is_dead: bool,
    pub map_id: Option<u32>,
    pub pos_x: Option<i32>,
    pub pos_y: Option<i32>,
    /// Exact KNpc MPS position. Display map coordinates cannot recover the sub-cell position.
    #[serde(default)]
    pub position_mps: Option<crate::MpsCoord>,
    pub is_moving: bool,
    pub stat_points_free: Option<u32>,
    pub faction_side: Option<String>,
    pub sect_id: Option<u32>,
    pub branch_id: Option<u32>,

    // 4. Quests
    pub active_missions: Vec<ActiveMission>,
    /// Active task identity exists, but its typed progress is not ready yet.
    /// These tasks must never be shown or interpreted as a fabricated 0/1.
    #[serde(default)]
    pub pending_mission_progress: Vec<u32>,
    pub completed_mission_ids: HashSet<u32>,

    // 5. UI Overlay
    pub active_dialog_id: Option<u32>,
    pub is_revive_modal_open: bool,
    pub unknown_modal_signature: Option<String>,

    // 6. Extended survival / guard telemetry (SPEC_03, backwards-compatible defaults)
    #[serde(default)]
    pub in_combat: bool,
    #[serde(default)]
    pub pk_mode: Option<crate::quest::PkMode>,
    #[serde(default)]
    pub durability_min_pct: Option<u8>,
    #[serde(default)]
    pub bag_used: Option<u16>,
    #[serde(default)]
    pub bag_capacity: Option<u16>,
    #[serde(default)]
    pub free_bag_slots: Option<u16>,
    /// SPEC_21: Trọng lượng túi hiện tại & tối đa đọc từ Core RAM (để kích hoạt bán đồ khi nặng >= 85%).
    #[serde(default)]
    pub bag_weight: Option<u32>,
    #[serde(default)]
    pub bag_weight_max: Option<u32>,
    #[serde(default)]
    pub ui_storebox_open: bool,
    /// SPEC_19: Bản đồ lớn (`KUiWorldmap::m_pSelf->m_Style`) đang mở che màn hình.
    #[serde(default)]
    pub is_map_overlay_open: bool,
    /// SPEC_19: Cửa sổ Hành Trang (`KUiItem::m_pSelf->m_Style`) đang mở che màn hình.
    #[serde(default)]
    pub is_bag_open: bool,
    /// SPEC_20: Vòng kỹ năng chiến đấu góc dưới phải (`KUiPlayerBar::m_pSelf+0x2F10`: `Some(true)` = vòng chiêu, `Some(false)` = bảng Menu).
    #[serde(default)]
    pub skill_wheel_open: Option<bool>,
    #[serde(default)]
    pub has_free_buff: Option<bool>,
    #[serde(default)]
    pub reputation: Option<u32>,
    // 7. SPEC_04 Core RAM telemetry (EXP, Gold, Live Dialog text/options, KTask::nSave[])
    #[serde(default)]
    pub exp: Option<u32>,
    #[serde(default)]
    pub exp_next_level: Option<u32>,
    /// SPEC_15: `true` khi Core RAM xác nhận `player_exp >= exp_next_level` (nút `Tăng` khả dụng).
    #[serde(default)]
    pub can_level_up: bool,
    #[serde(default)]
    pub gold: Option<u32>,
    #[serde(default)]
    pub dialog_text: Option<String>,
    #[serde(default)]
    pub dialog_options: Vec<String>,
    #[serde(default)]
    pub msgsel_identity: Option<MsgSelIdentity>,
    #[serde(default)]
    pub ktask_vars: BTreeMap<u32, i32>,
    // 8. SPEC_04 Social / Party / Friend RAM telemetry (Zero-UI)
    #[serde(default)]
    pub self_npc_id: Option<u32>,
    #[serde(default)]
    pub is_in_team: bool,
    #[serde(default)]
    pub is_team_captain: bool,
    #[serde(default)]
    pub team_member_count: u8,
    /// SPEC_25 §3.2: `true` khi `KUiInformation` (`DIALOG_ID_INFO_CONFIRM`) đang hiển thị lời mời tổ đội.
    #[serde(default)]
    pub has_pending_party_invite: Option<bool>,
    #[serde(default)]
    pub team: Option<crate::TeamSnapshot>,
    #[serde(default)]
    pub trade: Option<crate::TradeSnapshot>,
    #[serde(default)]
    pub cash: Option<i32>,
    #[serde(default)]
    pub yin_piao: Option<i32>,
    #[serde(default)]
    pub yin_piao_bound: Option<i32>,
    #[serde(default)]
    pub gold_coin: Option<i32>,
    #[serde(default)]
    pub task_sources: Vec<crate::TaskSourceSnapshot>,
    #[serde(default)]
    pub nearby_npcs: Vec<crate::DialogNpcSnapshot>,
    #[serde(default)]
    pub client_context_target: Option<crate::ClientContextTarget>,
    #[serde(default)]
    pub terrain: Option<crate::TerrainSnapshot>,
    #[serde(default)]
    pub terrain_regions_loaded: Option<usize>,
    /// None means the party chains were not read successfully. Legacy bools remain compatible.
    #[serde(default)]
    pub party_telemetry_known: bool,
    #[serde(default)]
    pub in_party: Option<bool>,
    #[serde(default)]
    pub is_party_leader: Option<bool>,
    #[serde(default)]
    pub party_member_count: Option<u8>,
    /// Combat intent supplied by Rust, never inferred from a UI selection.
    #[serde(default)]
    pub locked_target_npc_id: Option<u32>,
    #[serde(default)]
    pub verified_quest_monster_count: Option<u32>,
    #[serde(default)]
    pub map_name: Option<String>,
    /// False distinguishes an unreadable NPC batch from an observed absent target.
    #[serde(default)]
    pub entities_read_ok: Option<bool>,
    #[serde(default)]
    pub execution_audit: Option<QuestExecutionAudit>,
    #[serde(default)]
    pub friend_count: Option<u32>,
    #[serde(default)]
    pub nearby_players: Vec<NearbyPlayerSnapshot>,
    // 9. SPEC_05 Core RAM Inventory / Equipment & Skills (Zero-Tab UI)
    #[serde(default)]
    pub bag_items: Vec<BagItemSnapshot>,
    /// Timestamp of a complete, coherent bag scan; missing/partial scans stay unknown.
    #[serde(default)]
    pub inventory_observed_at_ms: Option<u64>,
    #[serde(default)]
    pub learned_skills: Vec<LearnedSkillSnapshot>,
    #[serde(default)]
    pub left_skill_id: Option<u16>,
    #[serde(default)]
    pub right_skill_id: Option<u16>,
    #[serde(default)]
    pub combat_ram: Option<CombatRamSnapshot>,
    // 10. SPEC_07 Core RAM Shop, Monsters & Quest Kill Target
    #[serde(default)]
    pub ui_shop_open: bool,
    #[serde(default)]
    pub shop_items: Vec<ShopItemSnapshot>,
    #[serde(default)]
    pub nearby_monsters: Vec<MonsterSnapshot>,
    #[serde(default)]
    pub target_monster_name: Option<String>,
    // 11. SPEC_08 Ground ObjPool & Meditate State + SPEC_23 Mount State
    #[serde(default)]
    pub is_meditating: bool,
    /// SPEC_23: Cờ cưỡi ngựa chỉ-đọc từ `KNpc[1] + 0x6F6C` (`m_dwState & 0x02`, `m_bRideHorse`).
    #[serde(default)]
    pub is_mounted: bool,
    #[serde(default)]
    pub ground_items: Vec<GroundItemSnapshot>,
    // 12. SPEC_13 Sư Môn Core RAM telemetry (KTask[336] contribution, KTask[346]/KTask[3286] daily completed)
    #[serde(default)]
    pub sect_contribution: Option<u32>,
    #[serde(default)]
    pub sumon_daily_completed: Option<u32>,
    /// Unknown until an independent accepted-count binding is verified.
    #[serde(default)]
    pub sumon_daily_accepted: Option<u32>,
    #[serde(default)]
    pub sumon_server_day: Option<String>,
    #[serde(default)]
    pub sumon_reset_at_ms: Option<u64>,
    #[serde(default)]
    pub sumon: Option<crate::sumon::SumonTelemetry>,
    #[serde(default)]
    pub main_quest: Option<crate::main_quest::MainQuestExecutionSnapshot>,
    #[serde(default)]
    pub live_task_summary: Option<crate::DeviceLiveTaskSummary>,
    #[serde(default)]
    pub navigation: Option<NavigationTelemetry>,
    /// No Windows-clock fallback. Unmapped server time remains None.
    #[serde(default)]
    pub server_clock: Option<crate::quest_safety::ServerClockObservation>,
    #[serde(default)]
    pub quest_safety: Option<crate::quest_safety::QuestSafetyTelemetry>,
    #[serde(default)]
    pub objective_progress: Vec<crate::quest_safety::ObjectiveProgressTelemetry>,
    #[serde(default)]
    pub quest_progress_observations: Vec<crate::quest_safety::QuestProgressObservation>,
    #[serde(default)]
    pub quest_history_read_at_ms: Option<u64>,
    #[serde(default)]
    pub quest_history_read_error: Option<String>,
    #[serde(default)]
    pub observation_mode: Option<String>,
}

impl WorldSnapshot {
    pub fn session_identity(&self) -> (String, u32, u64) {
        (self.device_id.clone(), self.pid, self.lib_base_va)
    }

    /// Checks whether the character owns an item matching `(genre, detail, particular)` in `place` (`Some(1)` equipped, `Some(2)` bag, `None` anywhere).
    pub fn find_item(
        &self,
        genre: u8,
        detail: u8,
        particular: u16,
        place_filter: Option<i32>,
    ) -> Option<&BagItemSnapshot> {
        self.bag_items.iter().find(|it| {
            it.genre == genre
                && it.detail == detail
                && it.particular == particular
                && place_filter.map(|p| it.place == p).unwrap_or(true)
        })
    }

    pub fn has_skill(&self, skill_id: u32) -> bool {
        self.learned_skills
            .iter()
            .any(|s| s.skill_id == skill_id && s.level > 0)
    }

    pub fn empty(pid: u32, lib_base_va: u64, sha256_verified: bool, captured_at_ms: u64) -> Self {
        Self {
            device_id: String::new(),
            captured_at_ms,
            pid,
            lib_base_va,
            sha256_verified,
            read_latency_ms: 0,
            integrity_ok: false,
            screen: ScreenState::Splash,
            role_name: None,
            level: None,
            hp: None,
            hp_max: None,
            mp: None,
            mp_max: None,
            is_dead: false,
            map_id: None,
            pos_x: None,
            pos_y: None,
            position_mps: None,
            is_moving: false,
            stat_points_free: None,
            faction_side: None,
            sect_id: None,
            branch_id: None,
            active_missions: Vec::new(),
            pending_mission_progress: Vec::new(),
            completed_mission_ids: HashSet::new(),
            active_dialog_id: None,
            is_revive_modal_open: false,
            unknown_modal_signature: None,
            in_combat: false,
            pk_mode: None,
            durability_min_pct: None,
            bag_used: None,
            bag_capacity: None,
            free_bag_slots: None,
            bag_weight: None,
            bag_weight_max: None,
            ui_storebox_open: false,
            is_map_overlay_open: false,
            is_bag_open: false,
            skill_wheel_open: None,
            has_free_buff: None,
            reputation: None,
            exp: None,
            exp_next_level: None,
            can_level_up: false,
            gold: None,
            dialog_text: None,
            dialog_options: Vec::new(),
            msgsel_identity: None,
            ktask_vars: BTreeMap::new(),
            self_npc_id: None,
            is_in_team: false,
            is_team_captain: false,
            team_member_count: 0,
            has_pending_party_invite: None,
            team: None,
            trade: None,
            cash: None,
            yin_piao: None,
            yin_piao_bound: None,
            gold_coin: None,
            task_sources: Vec::new(),
            nearby_npcs: Vec::new(),
            client_context_target: None,
            terrain: None,
            terrain_regions_loaded: None,
            party_telemetry_known: false,
            in_party: None,
            is_party_leader: None,
            party_member_count: None,
            locked_target_npc_id: None,
            verified_quest_monster_count: None,
            map_name: None,
            entities_read_ok: None,
            execution_audit: None,
            friend_count: None,
            nearby_players: Vec::new(),
            bag_items: Vec::new(),
            inventory_observed_at_ms: None,
            learned_skills: Vec::new(),
            left_skill_id: None,
            right_skill_id: None,
            combat_ram: None,
            ui_shop_open: false,
            shop_items: Vec::new(),
            nearby_monsters: Vec::new(),
            target_monster_name: None,
            is_meditating: false,
            is_mounted: false,
            ground_items: Vec::new(),
            sect_contribution: None,
            sumon_daily_completed: None,
            sumon_daily_accepted: None,
            sumon_server_day: None,
            sumon_reset_at_ms: None,
            sumon: None,
            main_quest: None,
            live_task_summary: None,
            navigation: None,
            server_clock: None,
            quest_safety: None,
            objective_progress: Vec::new(),
            quest_progress_observations: Vec::new(),
            quest_history_read_at_ms: None,
            quest_history_read_error: None,
            observation_mode: None,
        }
    }

    /// Formats the compact InGame summary line per SPEC_02 Section 7:
    /// `InGame · <Tên NV> (Lv.<level>) · Map <map_id>`
    pub fn format_in_game_summary(&self) -> Option<String> {
        if self.screen != ScreenState::InGame {
            return None;
        }
        let role = self
            .role_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Nhân vật");
        let level_part = self
            .level
            .map(|lv| format!(" (Lv.{lv})"))
            .unwrap_or_default();
        let map_part = self
            .map_id
            .map(|m| format!(" · Map {m}"))
            .unwrap_or_default();
        Some(format!("InGame · {role}{level_part}{map_part}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameRuntimeTelemetry {
    pub device_id: String,
    pub attached: bool,
    pub pid: Option<u32>,
    pub lib_name: String,
    pub lib_path: Option<String>,
    pub lib_base_va: Option<u64>,
    pub lib_base_va_hex: Option<String>,
    pub sha256_actual: Option<String>,
    pub sha256_verified: bool,
    pub sha256_status: String,
    pub sanity_probe_ok: bool,
    pub crash_count_in_60m: u32,
    pub updated_at_ms: u64,
}

impl GameRuntimeTelemetry {
    pub fn unattached(
        device_id: impl Into<String>,
        lib_name: impl Into<String>,
        now_ms: u64,
    ) -> Self {
        Self {
            device_id: device_id.into(),
            attached: false,
            pid: None,
            lib_name: lib_name.into(),
            lib_path: None,
            lib_base_va: None,
            lib_base_va_hex: None,
            sha256_actual: None,
            sha256_verified: false,
            sha256_status: "unattached".to_string(),
            sanity_probe_ok: false,
            crash_count_in_60m: 0,
            updated_at_ms: now_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameTelemetryPayload {
    pub manifest: TelemetryManifest,
    pub runtime: Option<GameRuntimeTelemetry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSnapshotUpdatedEvent {
    pub device_id: String,
    pub snapshot: WorldSnapshot,
    pub runtime_telemetry: GameRuntimeTelemetry,
}
