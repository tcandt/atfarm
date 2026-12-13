use crate::mission_hook::{GameStateProvider, PROCESS_LOST_ERR_PREFIX};
use async_trait::async_trait;
use atfarm_contracts::game_state::{
    ActiveMission, GroundItemSnapshot, MonsterSnapshot, NearbyPlayerSnapshot, PointerChainSpec,
    PointerValueType, ScreenState, ShopItemSnapshot, TelemetryManifest, WorldSnapshot,
    DIALOG_ID_INFO_CONFIRM, DIALOG_ID_MSGSEL_BASE, DIALOG_ID_TALK_ADVANCE,
};
use atfarm_device_adb::{compute_va, MemoryReadError, ProcessMemoryClient};
use atfarm_diagnostics::current_epoch_ms;
use atfarm_task_engine::missions::kht2::common::combat_and_loot::MonsterSpawnsCatalog;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

fn verified_pk_mode(raw: u32) -> Option<atfarm_contracts::PkMode> {
    match raw {
        0 => Some(atfarm_contracts::PkMode::LuyenCong),
        1 => Some(atfarm_contracts::PkMode::Fight),
        2 => Some(atfarm_contracts::PkMode::Slaughter),
        _ => None,
    }
}

fn sumon_event_target_name(event_id: u32) -> Option<String> {
    static MAP: OnceLock<HashMap<u32, String>> = OnceLock::new();
    let tbl = MAP.get_or_init(|| {
        let mut m = HashMap::new();
        let raw = include_str!("../../../profiles/kht2/kb/monster_spawns.json");
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) {
            if let Some(arr) = v.get("sumon_tasks").and_then(|x| x.as_array()) {
                for row in arr {
                    if let (Some(eid), Some(name)) = (
                        row.get("event_id").and_then(|x| x.as_u64()),
                        row.get("npc_name").and_then(|x| x.as_str()),
                    ) {
                        if !name.trim().is_empty() {
                            m.entry(eid as u32)
                                .or_insert_with(|| name.trim().to_string());
                        }
                    }
                }
            }
        }
        m
    });
    tbl.get(&event_id).cloned()
}

fn mission_target_monster_name(
    mission_id: u32,
    map_id: Option<u32>,
    event_id: Option<u32>,
) -> Option<String> {
    let catalog = MonsterSpawnsCatalog::global();
    catalog
        .find_combat_target(mission_id, None, event_id, map_id)
        .map(|(name, _, _, _)| name)
        .or_else(|| catalog.quest_target_label(mission_id))
        .or_else(|| event_id.and_then(sumon_event_target_name))
}

/// SPEC_23: Chọn tên mục tiêu chính xác ưu tiên nhiệm vụ chiến đấu / Sư Môn đang thực thi
/// (hoặc khớp đúng bản đồ hiện tại) thay vì bám dòng đầu của nhiệm vụ kỹ năng sống (`#756 Lý Phong Thu`).
pub fn select_primary_target_monster_name(
    active_missions: &[ActiveMission],
    map_id: Option<u32>,
    event_id: Option<u32>,
) -> Option<String> {
    if active_missions.is_empty() {
        return None;
    }
    let catalog = MonsterSpawnsCatalog::global();
    // 1. Ưu tiên cao nhất: nhiệm vụ có tiến độ săn quái (`progress_target > 1`, chưa xong)
    //    và có bãi quái khớp ngay bản đồ hiện tại hoặc thuộc tuyến Sư Môn (`1600..=1799`).
    let mut best: Option<(u8, String)> = None;
    for m in active_missions {
        let is_incomplete_combat = m.progress_target > 1 && m.progress_current < m.progress_target;
        let is_sumon = (1600..=1799).contains(&m.mission_id);
        let combat_hit = catalog.find_combat_target(m.mission_id, None, event_id, map_id);
        let on_cur_map = combat_hit
            .as_ref()
            .is_some_and(|(_, mid, _, _)| map_id == Some(*mid));
        let Some(name) = combat_hit
            .map(|(n, _, _, _)| n)
            .or_else(|| catalog.quest_target_label(m.mission_id))
            .or_else(|| {
                if is_sumon {
                    event_id.and_then(sumon_event_target_name)
                } else {
                    None
                }
            })
        else {
            continue;
        };
        let rank = if is_incomplete_combat && on_cur_map {
            0
        } else if is_incomplete_combat && is_sumon {
            1
        } else if is_incomplete_combat {
            2
        } else if is_sumon {
            3
        } else if on_cur_map {
            4
        } else {
            5
        };
        if best.as_ref().map(|(br, _)| rank < *br).unwrap_or(true) {
            best = Some((rank, name));
        }
    }
    if let Some((_, name)) = best {
        return Some(name);
    }
    active_missions
        .first()
        .and_then(|m| mission_target_monster_name(m.mission_id, map_id, event_id))
}

const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];

/// Valid 32-bit x86 user-space pointer bounds for Fail-Closed dereference (SPEC_04 §5.1).
pub const USER_SPACE_MIN: u64 = 0x0001_0000;
pub const USER_SPACE_MAX: u64 = 0xFFFF_0000;

#[derive(Debug, Clone, PartialEq)]
pub enum PointerValue {
    U32(u32),
    I32(i32),
    F32(f32),
    Bool(bool),
    Ptr32(u32),
    Text(String),
}

impl PointerValue {
    pub fn as_u32(&self) -> Option<u32> {
        match *self {
            PointerValue::U32(v) => Some(v),
            PointerValue::Ptr32(v) => Some(v),
            PointerValue::I32(v) if v >= 0 => Some(v as u32),
            PointerValue::F32(v) if v.is_finite() && v >= 0.0 => Some(v as u32),
            _ => None,
        }
    }

    pub fn as_i32(&self) -> Option<i32> {
        match *self {
            PointerValue::I32(v) => Some(v),
            PointerValue::U32(v) => i32::try_from(v).ok(),
            PointerValue::F32(v) if v.is_finite() => Some(v.round() as i32),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            PointerValue::Bool(b) => Some(b),
            PointerValue::U32(v) => Some(v != 0),
            PointerValue::Ptr32(v) => Some(v != 0),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            PointerValue::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

pub(crate) fn is_valid_userspace_addr(addr: u64) -> bool {
    (USER_SPACE_MIN..=USER_SPACE_MAX).contains(&addr)
}

fn checked_offset_addr(base: u64, offset: i64) -> Option<u64> {
    if offset >= 0 {
        base.checked_add(offset as u64)
    } else {
        base.checked_sub(offset.unsigned_abs())
    }
}

/// Decodes Kingsoft JX2 single-byte TCVN3 (ABC) Vietnamese text into clean UTF-8,
/// stripping inline JX2 color control sequences (`0x02 R G B` and `0x03` reset) cleanly.
pub fn decode_tcvn3_to_utf8(raw: &[u8]) -> String {
    // Strip 4-byte inline color tags (0x02 R G B — note B may be 0x00!) before null-termination
    let mut cleaned: Vec<u8> = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            0x00 => break,
            0x02 => {
                // Skip 0x02 + 3 RGB bytes
                i = (i + 4).min(raw.len());
            }
            0x03..=0x05 => {
                i += 1;
            }
            b => {
                cleaned.push(b);
                i += 1;
            }
        }
    }
    let slice = &cleaned[..];
    if let Ok(s) = std::str::from_utf8(slice) {
        if s.bytes().any(|b| b >= 0x80) {
            return s.trim().to_string();
        }
    }
    let mut out = String::with_capacity(slice.len() + slice.len() / 3);
    for &b in slice {
        if b < 0x80 {
            out.push(b as char);
        } else {
            let ch = match b {
                0xA8 => 'ă',
                0xA9 => 'â',
                0xAA => 'ê',
                0xAB => 'ô',
                0xAC => 'ơ',
                0xAD => 'ư',
                0xAE => 'đ',
                0xA1 => 'Ă',
                0xA2 => 'Â',
                0xA3 => 'Ê',
                0xA4 => 'Ô',
                0xA5 => 'Ơ',
                0xA6 => 'Ư',
                0xA7 => 'Đ',
                0xB5 => 'à',
                0xB6 => 'ả',
                0xB7 => 'ã',
                0xB8 => 'á',
                0xB9 => 'ạ',
                0xBB => 'ằ',
                0xBC => 'ẳ',
                0xBD => 'ẵ',
                0xBE => 'ắ',
                0xC6 => 'ặ',
                0xC7 => 'ầ',
                0xC8 => 'ẩ',
                0xC9 => 'ẫ',
                0xCA => 'ấ',
                0xCB => 'ậ',
                0xCC => 'è',
                0xCE => 'ẻ',
                0xCF => 'ẽ',
                0xD0 => 'é',
                0xD1 => 'ẹ',
                0xD2 => 'ề',
                0xD3 => 'ể',
                0xD4 => 'ễ',
                0xD5 => 'ế',
                0xD6 => 'ệ',
                0xD7 => 'ì',
                0xD8 => 'ỉ',
                0xDC => 'ĩ',
                0xDD => 'í',
                0xDE => 'ị',
                0xDF => 'ò',
                0xE1 => 'ỏ',
                0xE2 => 'õ',
                0xE3 => 'ó',
                0xE4 => 'ọ',
                0xE5 => 'ồ',
                0xE6 => 'ổ',
                0xE7 => 'ỗ',
                0xE8 => 'ố',
                0xE9 => 'ộ',
                0xEA => 'ờ',
                0xEB => 'ở',
                0xEC => 'ỡ',
                0xED => 'ớ',
                0xEE => 'ợ',
                0xEF => 'ù',
                0xF1 => 'ủ',
                0xF2 => 'ũ',
                0xF3 => 'ú',
                0xF4 => 'ụ',
                0xF5 => 'ừ',
                0xF6 => 'ử',
                0xF7 => 'ữ',
                0xF8 => 'ứ',
                0xF9 => 'ự',
                0xFA => 'ỳ',
                0xFB => 'ỷ',
                0xFC => 'ỹ',
                0xFD => 'ý',
                0xFE => 'ỵ',
                0xA0 => ' ',
                _ => b as char,
            };
            out.push(ch);
        }
    }
    out.trim().to_string()
}

/// Exact KHT2M Lv 1..98 -> Lv 2..99 level-up EXP thresholds extracted verbatim from
/// `settings_c.pak:0x2f3096c6` (column `Kinh nghiệm thăng cấp nhân vật chưa chuyển sinh`).
/// E.g. at Lv 13 -> Lv 14 requires `4000` EXP (`AutoTinhVippro` Lv 13 with 4797/4800 EXP -> `can_level_up = true`).
pub fn kht2_level_up_exp_threshold(level: u32) -> Option<u32> {
    match level {
        1 => Some(10),
        2 => Some(30),
        3 => Some(50),
        4 => Some(100),
        5 => Some(200),
        6 => Some(300),
        7 => Some(500),
        8 => Some(700),
        9 => Some(1_000),
        10 => Some(1_500),
        11 => Some(2_000),
        12 => Some(3_000),
        13 => Some(4_000),
        14 => Some(5_000),
        15 => Some(6_000),
        16 => Some(8_000),
        17 => Some(10_000),
        18 => Some(12_000),
        19 => Some(15_000),
        20 => Some(18_000),
        21 => Some(22_000),
        22 => Some(26_000),
        23 => Some(30_000),
        24 => Some(35_000),
        25 => Some(40_000),
        26 => Some(45_000),
        27 => Some(50_000),
        28 => Some(55_000),
        29 => Some(60_000),
        30 => Some(65_000),
        31 => Some(70_000),
        32 => Some(75_000),
        33 => Some(80_000),
        34 => Some(90_000),
        35 => Some(100_000),
        36 => Some(110_000),
        37 => Some(120_000),
        38 => Some(130_000),
        39 => Some(150_000),
        40 => Some(170_000),
        41 => Some(190_000),
        42 => Some(220_000),
        43 => Some(250_000),
        44 => Some(300_000),
        45 => Some(350_000),
        46 => Some(400_000),
        47 => Some(500_000),
        48 => Some(600_000),
        49 => Some(800_000),
        50 => Some(1_000_000),
        51 => Some(1_200_000),
        52 => Some(1_500_000),
        53 => Some(1_800_000),
        54 => Some(2_100_000),
        55 => Some(2_400_000),
        56 => Some(2_700_000),
        57 => Some(3_000_000),
        58 => Some(3_500_000),
        59 => Some(4_000_000),
        60 => Some(4_500_000),
        61 => Some(5_000_000),
        62 => Some(5_500_000),
        63 => Some(7_000_000),
        64 => Some(10_000_000),
        65 => Some(13_000_000),
        66 => Some(16_000_000),
        67 => Some(20_000_000),
        68 => Some(25_000_000),
        69 => Some(30_000_000),
        70 => Some(35_000_000),
        71 => Some(40_000_000),
        72 => Some(50_000_000),
        73 => Some(60_000_000),
        74 => Some(100_000_000),
        75 => Some(150_000_000),
        76 => Some(200_000_000),
        77 => Some(300_000_000),
        78 => Some(400_000_000),
        79 => Some(500_000_000),
        80 => Some(750_000_000),
        81 => Some(1_000_000_000),
        82 => Some(1_500_000_000),
        83..=98 => Some(2_000_000_000),
        _ => None,
    }
}

pub fn decode_pointer_leaf(value_type: PointerValueType, bytes: &[u8]) -> Option<PointerValue> {
    match value_type {
        PointerValueType::U32 => {
            if bytes.len() < 4 {
                return None;
            }
            Some(PointerValue::U32(u32::from_le_bytes(
                bytes[..4].try_into().ok()?,
            )))
        }
        PointerValueType::I32 => {
            if bytes.len() < 4 {
                return None;
            }
            Some(PointerValue::I32(i32::from_le_bytes(
                bytes[..4].try_into().ok()?,
            )))
        }
        PointerValueType::U16 => {
            if bytes.len() < 2 {
                return None;
            }
            Some(PointerValue::U32(u32::from(u16::from_le_bytes(
                bytes[..2].try_into().ok()?,
            ))))
        }
        PointerValueType::I16 => {
            if bytes.len() < 2 {
                return None;
            }
            Some(PointerValue::I32(i32::from(i16::from_le_bytes(
                bytes[..2].try_into().ok()?,
            ))))
        }
        PointerValueType::U8 => bytes.first().map(|&b| PointerValue::U32(u32::from(b))),
        PointerValueType::I8 => bytes
            .first()
            .map(|&b| PointerValue::I32(i32::from(b as i8))),
        PointerValueType::F32 => {
            if bytes.len() < 4 {
                return None;
            }
            let val = f32::from_le_bytes(bytes[..4].try_into().ok()?);
            if val.is_finite() {
                Some(PointerValue::F32(val))
            } else {
                None
            }
        }
        PointerValueType::U8Bool => bytes.first().map(|b| PointerValue::Bool(*b != 0)),
        PointerValueType::U32Nonzero => {
            if bytes.len() < 4 {
                return None;
            }
            let raw = u32::from_le_bytes(bytes[..4].try_into().ok()?);
            Some(PointerValue::Bool(raw != 0))
        }
        PointerValueType::U32HighBit => {
            if bytes.len() < 4 {
                return None;
            }
            let raw = u32::from_le_bytes(bytes[..4].try_into().ok()?);
            Some(PointerValue::Bool((raw & 0x8000_0000) != 0))
        }
        PointerValueType::Ptr32 => {
            if bytes.len() < 4 {
                return None;
            }
            Some(PointerValue::Ptr32(u32::from_le_bytes(
                bytes[..4].try_into().ok()?,
            )))
        }
        PointerValueType::Utf8Zstr64
        | PointerValueType::Utf8Zstr128
        | PointerValueType::Utf8Zstr256 => {
            let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
            let s = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
            if s.is_empty() {
                None
            } else {
                Some(PointerValue::Text(s))
            }
        }
        PointerValueType::Tcvn3Zstr128 | PointerValueType::Tcvn3Zstr256 => {
            let s = decode_tcvn3_to_utf8(bytes);
            if s.is_empty() {
                None
            } else {
                Some(PointerValue::Text(s))
            }
        }
    }
}

/// Fail-Closed 32-bit ELF pointer chain resolver (`SPEC_04 §5.1`).
/// - Returns `Ok(None)` immediately when `verified == false` or `base_rva == 0`.
/// - Dereferences each hop as 32-bit little-endian user-space address (`0x0001_0000..=0xFFFF_0000`).
pub async fn resolve_pointer_chain(
    mem_client: &dyn ProcessMemoryClient,
    adb_serial: &str,
    pid: u32,
    lib_base_va: u64,
    spec: &PointerChainSpec,
) -> Result<Option<PointerValue>, MemoryReadError> {
    if !spec.verified || spec.base_rva == 0 {
        return Ok(None);
    }
    let Some(mut addr) = compute_va(lib_base_va, spec.base_rva) else {
        return Ok(None);
    };
    if !is_valid_userspace_addr(addr) {
        return Ok(None);
    }

    for &offset in &spec.offsets {
        let batch = mem_client
            .read_memory_batch(adb_serial, pid, &[(addr, 4)])
            .await?;
        let Some(Some(bytes)) = batch.first() else {
            return Ok(None);
        };
        if bytes.len() < 4 {
            return Ok(None);
        }
        let ptr = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as u64;
        if !is_valid_userspace_addr(ptr) {
            return Ok(None);
        }
        let Some(next_addr) = checked_offset_addr(ptr, offset) else {
            return Ok(None);
        };
        if !is_valid_userspace_addr(next_addr) {
            return Ok(None);
        }
        addr = next_addr;
    }

    let len = spec.value_type.byte_len();
    let batch = mem_client
        .read_memory_batch(adb_serial, pid, &[(addr, len)])
        .await?;
    let Some(Some(leaf_bytes)) = batch.first() else {
        return Ok(None);
    };
    Ok(decode_pointer_leaf(spec.value_type, leaf_bytes))
}

#[derive(Debug, Clone)]
struct ResolvedChainCache {
    /// Every unique intermediate pointer address read during chain resolution and its exact `u32` value.
    /// Includes null (`0`) UI singletons so if a modal (e.g. `KUiConnectInfo`) later allocates, the cache
    /// immediately invalidates on the same tick (100% Fail-Closed).
    parent_checks: Vec<(u64, u32)>,
    /// Final resolved leaf addresses `(chain_key, leaf_va, value_type)`.
    leaves: Vec<(String, u64, PointerValueType)>,
    /// Resolved Core-RAM `KTask::nSave[]` contiguous span `(span_va, span_start, span_count)` for single-batch reads.
    ktask_span: Option<(u64, u32, u32)>,
    /// Coalesced additional `KTask::nSave[]` contiguous spans `(span_va, start_var_id, count)`.
    ktask_extras: Vec<(u64, u32, u32)>,
    /// Cached `KUiMsgSel::m_pSelf` base VA for 1-span contiguous dialog + 8-option read (`SPEC_05`).
    msgsel_self_va: Option<u64>,
    /// Cached `KNpc[1]` VA for single-batch `m_SkillList` (`+0x6FFC`, slots 1..=63) reads (`SPEC_05`).
    k_npc_va: Option<u64>,
    /// Cached `KItemList` (`KPlayer[1] + 0x190`) VA for cached `KItemList + 0x2D0` scans (`SPEC_05`).
    k_item_list_va: Option<u64>,
    /// SPEC_19: Direct `KUiWorldmap::m_pSelf` pointer slot `(ptr_va, style_offset, value_type)`
    /// polled inline in Batch 1 so opening/closing Big Map never invalidates the 5-level `chain_cache`.
    map_overlay_spec: Option<(u64, i64, PointerValueType)>,
}

fn decode_ktask_span_into(bytes: &[u8], span_start: u32, out: &mut BTreeMap<u32, i32>) {
    for (idx, chunk) in bytes.chunks_exact(4).enumerate() {
        let val = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if span_start.checked_add(idx as u32).is_some_and(|id| id < 5000) {
            out.insert(span_start + idx as u32, val);
        }
    }
}

fn coalesce_ktask_extra_spans(
    arr_base: u64,
    span_start: u32,
    span_count: u32,
    max_task: u32,
    extra_var_ids: &[u32],
) -> Vec<(u64, u32, u32)> {
    let mut ids: Vec<u32> = extra_var_ids
        .iter()
        .copied()
        .filter(|&vid| vid < max_task.min(5000) && !(span_start..span_start.saturating_add(span_count)).contains(&vid))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut spans: Vec<(u64, u32, u32)> = Vec::new();
    for vid in ids {
        if let Some(last) = spans.last_mut() {
            let last_end = last.1 + last.2;
            if vid <= last_end + 32 && (vid - last.1) < 256 {
                last.2 = (vid - last.1) + 1;
                continue;
            }
        }
        if let Some(va) = arr_base.checked_add(u64::from(vid) * 4) {
            spans.push((va, vid, 1));
        }
    }
    spans
}

/// Resolves all verified pointer chains in depth-synchronized batch reads and returns
/// both the decoded values and a verifiable `(parent_checks, leaves)` cache for single-batch steady-state reads.
async fn resolve_pointer_chains_batched_traced(
    mem_client: &dyn ProcessMemoryClient,
    adb_serial: &str,
    pid: u32,
    lib_base_va: u64,
    chains: &BTreeMap<String, PointerChainSpec>,
) -> Result<(BTreeMap<String, PointerValue>, ResolvedChainCache), MemoryReadError> {
    struct ActiveChain<'a> {
        key: &'a str,
        spec: &'a PointerChainSpec,
        addr: u64,
        hop_idx: usize,
    }

    let mut map_overlay_spec: Option<(u64, i64, PointerValueType)> = None;
    let mut active: Vec<ActiveChain<'_>> = Vec::new();
    for (key, spec) in chains {
        if !spec.verified || spec.base_rva == 0 {
            continue;
        }
        if key == "ui_map_overlay_visible" && spec.offsets.len() == 1 {
            if let Some(va) = compute_va(lib_base_va, spec.base_rva) {
                if is_valid_userspace_addr(va) {
                    map_overlay_spec = Some((va, spec.offsets[0], spec.value_type));
                    continue;
                }
            }
        }
        if let Some(va) = compute_va(lib_base_va, spec.base_rva) {
            if is_valid_userspace_addr(va) {
                active.push(ActiveChain {
                    key: key.as_str(),
                    spec,
                    addr: va,
                    hop_idx: 0,
                });
            }
        }
    }

    let mut resolved = BTreeMap::new();
    let mut parent_checks_map: BTreeMap<u64, u32> = BTreeMap::new();
    let mut leaves: Vec<(String, u64, PointerValueType)> = Vec::new();

    while !active.is_empty() {
        let mut unique_reqs: Vec<(u64, usize)> = Vec::with_capacity(active.len());
        let mut dedup_idx: HashMap<(u64, usize), usize> = HashMap::with_capacity(active.len());
        let mut item_req_idx: Vec<usize> = Vec::with_capacity(active.len());

        for item in &active {
            let req = if item.hop_idx < item.spec.offsets.len() {
                (item.addr, 4)
            } else {
                (item.addr, item.spec.value_type.byte_len())
            };
            let idx = *dedup_idx.entry(req).or_insert_with(|| {
                let next_i = unique_reqs.len();
                unique_reqs.push(req);
                next_i
            });
            item_req_idx.push(idx);
        }

        let batch = mem_client
            .read_memory_batch(adb_serial, pid, &unique_reqs)
            .await?;
        let mut next_active = Vec::new();

        for (item, req_i) in active.into_iter().zip(item_req_idx) {
            let Some(bytes) = batch.get(req_i).and_then(|opt| opt.as_deref()) else {
                continue;
            };
            if item.hop_idx < item.spec.offsets.len() {
                if bytes.len() < 4 {
                    continue;
                }
                let ptr_u32 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                parent_checks_map.insert(item.addr, ptr_u32);
                let ptr = ptr_u32 as u64;
                if !is_valid_userspace_addr(ptr) {
                    continue;
                }
                let offset = item.spec.offsets[item.hop_idx];
                if let Some(next_addr) = checked_offset_addr(ptr, offset) {
                    if is_valid_userspace_addr(next_addr) {
                        next_active.push(ActiveChain {
                            key: item.key,
                            spec: item.spec,
                            addr: next_addr,
                            hop_idx: item.hop_idx + 1,
                        });
                    }
                }
            } else {
                leaves.push((item.key.to_string(), item.addr, item.spec.value_type));
                if let Some(val) = decode_pointer_leaf(item.spec.value_type, bytes) {
                    resolved.insert(item.key.to_string(), val);
                }
            }
        }
        active = next_active;
    }

    let mut msgsel_self_va: Option<u64> = None;
    let mut k_npc_va: Option<u64> = None;
    let mut k_item_list_va: Option<u64> = None;
    for (key, spec) in chains {
        if !spec.verified || spec.base_rva == 0 {
            continue;
        }
        if key == "dialog_msgsel_visible" {
            if let Some(va) = compute_va(lib_base_va, spec.base_rva) {
                if let Some(&ptr) = parent_checks_map.get(&va) {
                    if is_valid_userspace_addr(u64::from(ptr)) {
                        msgsel_self_va = Some(u64::from(ptr));
                    }
                }
            }
        }
    }
    for (key, leaf_va, _) in &leaves {
        if key == "player_level" {
            k_npc_va = leaf_va
                .checked_sub(0x72)
                .filter(|&v| is_valid_userspace_addr(v));
        } else if key == "player_item_count" {
            k_item_list_va = leaf_va
                .checked_sub(0x2C4)
                .filter(|&v| is_valid_userspace_addr(v));
        }
    }

    let cache = ResolvedChainCache {
        parent_checks: parent_checks_map.into_iter().collect(),
        leaves,
        ktask_span: None,
        ktask_extras: Vec::new(),
        msgsel_self_va,
        k_npc_va,
        k_item_list_va,
        map_overlay_spec,
    };
    Ok((resolved, cache))
}

/// Resolves all verified pointer chains in depth-synchronized batch reads so total snapshot latency stays <= 150ms.
pub async fn resolve_pointer_chains_batched(
    mem_client: &dyn ProcessMemoryClient,
    adb_serial: &str,
    pid: u32,
    lib_base_va: u64,
    chains: &BTreeMap<String, PointerChainSpec>,
) -> Result<BTreeMap<String, PointerValue>, MemoryReadError> {
    let (resolved, _) =
        resolve_pointer_chains_batched_traced(mem_client, adb_serial, pid, lib_base_va, chains)
            .await?;
    Ok(resolved)
}

#[derive(Debug, Default)]
struct CachedSkillsState {
    refreshed_at: Option<Instant>,
    level_key: u32,
    skills: Vec<atfarm_contracts::LearnedSkillSnapshot>,
    left_id: Option<u16>,
    right_id: Option<u16>,
}

#[derive(Debug, Default)]
struct SessionMissionTracker {
    seen_active: HashSet<u32>,
    missing_streak: HashMap<u32, u8>,
    completed: HashSet<u32>,
}

impl SessionMissionTracker {
    fn observe_in_game(&mut self, active_ids: &HashSet<u32>) -> HashSet<u32> {
        for &id in active_ids {
            self.seen_active.insert(id);
            self.missing_streak.remove(&id);
            self.completed.remove(&id);
        }
        let previously_seen: Vec<u32> = self.seen_active.iter().copied().collect();
        for id in previously_seen {
            if !active_ids.contains(&id) {
                let streak = self.missing_streak.entry(id).or_insert(0);
                *streak = streak.saturating_add(1);
                if *streak >= 2 {
                    self.completed.insert(id);
                }
            }
        }
        self.completed.clone()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct CachedMonsterSlot {
    pub(crate) slot_idx: i32,
    pub(crate) va: u64,
    pub(crate) npc_id: u32,
    pub(crate) kind: u8,
    pub(crate) raw_kind: i8,
    pub(crate) map_id: u32,
    pub(crate) name: String,
    pub(crate) template_key: Option<u32>,
    pub(crate) last_mps: atfarm_contracts::MpsCoord,
}

#[derive(Debug, Default)]
pub(crate) struct NpcPoolScanCache {
    pub(crate) last_map_id: u32,
    pub(crate) last_table_refresh: Option<Instant>,
    pub(crate) high_water_slot: usize,
    pub(crate) scan_cursor: usize,
    pub(crate) cached_tbl_va: u64,
    pub(crate) cached_tbl_ptrs: Vec<(i32, u64)>,
    pub(crate) known_monsters: HashMap<i32, CachedMonsterSlot>,
    /// SPEC_15: Slots that held a living monster within the last 30s so respawns (e.g. Mã Hầu slots 82..119)
    /// are probed on the very next tick without waiting for cursor wraparound.
    pub(crate) hot_monster_slots: HashMap<i32, Instant>,
}

/// External read-only memory reader backed by `ProcessMemoryClient` (`/proc/<pid>/mem`).
/// Always calculates runtime virtual addresses via `VA = lib_base_va + rva` (never hardcoded).
type BagScanCache = (Option<Instant>, u32, Option<u32>, Option<String>, Vec<atfarm_contracts::BagItemSnapshot>, u64);

#[derive(Default)]
struct QuestHistoryCache {
    identity: Option<(u64, Option<u32>, Option<String>)>,
    read_at: Option<Instant>,
    captured_at_ms: Option<u64>,
    observations: Vec<atfarm_contracts::quest_safety::QuestProgressObservation>,
    error: Option<String>,
    session: String,
}

pub struct LiveMemoryStateProvider {
    pub device_id: String,
    pub adb_serial: String,
    pub package_name: String,
    pub pid: u32,
    pub lib_base_va: u64,
    pub sha256_verified: bool,
    pub manifest: TelemetryManifest,
    pub(crate) mem_client: Arc<dyn ProcessMemoryClient>,
    started_at: Instant,
    unknown_after: Duration,
    chain_cache: Mutex<Option<ResolvedChainCache>>,
    pub(crate) nearby_players_cache: Mutex<(Option<Instant>, Vec<NearbyPlayerSnapshot>)>,
    nearby_monsters_cache: Mutex<(Option<Instant>, Vec<MonsterSnapshot>)>,
    pub(crate) npc_pool_scan_cache: Mutex<NpcPoolScanCache>,
    pub(crate) npc_pool_read_ok: AtomicBool,
    pub(crate) npc_meta_cache: Mutex<HashMap<u32, (u8, String, Instant)>>,
    bag_items_cache: Mutex<BagScanCache>,
    shop_items_cache: Mutex<(Option<Instant>, u64, Vec<ShopItemSnapshot>)>,
    ground_items_cache: Mutex<(Option<Instant>, Vec<GroundItemSnapshot>)>,
    skills_cache: Mutex<CachedSkillsState>,
    mission_tracker: Mutex<SessionMissionTracker>,
    roots_cache: Mutex<Option<crate::readers::roots::Roots>>,
    combat_skills_cache: Mutex<Vec<atfarm_contracts::game_state::CombatSkillSnapshot>>,
    terrain_cache: tokio::sync::Mutex<crate::readers::terrain::TerrainCache>,
    last_snapshot_map: Mutex<Option<u32>>,
    /// SPEC_18: When `true`, forces 1-batch fresh dialog reads (0 stale cache) and skips field scans
    /// so active dialog ticks stay `<= 120 ms`.
    last_dialog_active: AtomicBool,
    /// SPEC_20: Pinned `npc_id` of the active combat target so `NpcPool` scanning always reads its slot first.
    pub(crate) pinned_combat_npc_id: Mutex<Option<u32>>,
    /// SPEC_23: Tổng tiến độ nhiệm vụ chiến đấu lần đọc trước để kích hoạt quét tươi `KObjSet` ngay khi hạ quái.
    last_combat_progress_sum: std::sync::atomic::AtomicU32,
    /// SPEC_23: Bộ đếm nhịp để làm tươi `KObjSet` định kỳ mỗi 2 tick ngoài lúc dồn đòn.
    kobj_tick_counter: std::sync::atomic::AtomicU32,
    quest_history: tokio::sync::Mutex<QuestHistoryCache>,
    objective_tracker: Mutex<atfarm_task_engine::data_kb::objectives::ObjectiveTracker>,
}

impl LiveMemoryStateProvider {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device_id: impl Into<String>,
        adb_serial: impl Into<String>,
        package_name: impl Into<String>,
        pid: u32,
        lib_base_va: u64,
        sha256_verified: bool,
        manifest: TelemetryManifest,
        mem_client: Arc<dyn ProcessMemoryClient>,
    ) -> Self {
        Self {
            device_id: device_id.into(),
            adb_serial: adb_serial.into(),
            package_name: package_name.into(),
            pid,
            lib_base_va,
            sha256_verified,
            manifest,
            mem_client,
            started_at: Instant::now(),
            unknown_after: Duration::from_secs(20),
            chain_cache: Mutex::new(None),
            nearby_players_cache: Mutex::new((None, Vec::new())),
            nearby_monsters_cache: Mutex::new((None, Vec::new())),
            npc_pool_scan_cache: Mutex::new(NpcPoolScanCache::default()),
            npc_pool_read_ok: AtomicBool::new(false),
            npc_meta_cache: Mutex::new(HashMap::new()),
            bag_items_cache: Mutex::new(BagScanCache::default()),
            shop_items_cache: Mutex::new((None, 0, Vec::new())),
            ground_items_cache: Mutex::new((None, Vec::new())),
            skills_cache: Mutex::new(CachedSkillsState::default()),
            mission_tracker: Mutex::new(SessionMissionTracker::default()),
            roots_cache: Mutex::new(None),
            combat_skills_cache: Mutex::new(Vec::new()),
            terrain_cache: tokio::sync::Mutex::new(crate::readers::terrain::TerrainCache::default()),
            last_snapshot_map: Mutex::new(None),
            last_dialog_active: AtomicBool::new(false),
            pinned_combat_npc_id: Mutex::new(None),
            last_combat_progress_sum: std::sync::atomic::AtomicU32::new(0),
            kobj_tick_counter: std::sync::atomic::AtomicU32::new(0),
            quest_history: tokio::sync::Mutex::new(QuestHistoryCache::default()),
            objective_tracker: Mutex::new(Default::default()),
        }
    }

    fn is_lazy_dialog_text_key(key: &str) -> bool {
        key == "dialog_talk_text"
            || key == "dialog_info_text"
            || key == "dialog_msgsel_text"
            || key.starts_with("dialog_msgsel_opt")
    }

    fn msgsel_live_count(map: &BTreeMap<String, PointerValue>) -> Option<u32> {
        map.get("dialog_msgsel_count")
            .and_then(PointerValue::as_u32)
            .filter(|count| (1..=9).contains(count))
    }

    /// Decodes `KUiMsgSel::m_nOptionIndex[10]` (`+0x3404`, `0, 1, ..., k-1, -1, ...`) to recover
    /// the exact live option count even when `KUiMsgSel + 0x070C` only stores visible rows (`3` vs `7` options!).
    fn parse_msgsel_option_index_count(idx_bytes: &[u8]) -> Option<u32> {
        if idx_bytes.len() < 40 {
            return None;
        }
        let mut count = 0u32;
        let mut ended = false;
        for i in 0..10usize {
            let v = i32::from_le_bytes([
                idx_bytes[i * 4],
                idx_bytes[i * 4 + 1],
                idx_bytes[i * 4 + 2],
                idx_bytes[i * 4 + 3],
            ]);
            if !ended {
                if v == i as i32 {
                    count += 1;
                } else if v == -1 && count > 0 {
                    ended = true;
                } else {
                    return None;
                }
            } else if v != -1 {
                return None;
            }
        }
        (1..=9).contains(&count).then_some(count)
    }

    fn decode_msgsel_spans_into(
        hdr: &[u8],
        opts: &[u8],
        idx_bytes: Option<&[u8]>,
        map: &mut BTreeMap<String, PointerValue>,
    ) -> bool {
        // SPEC_18: Clear any stale dialog text/option keys so every tick is 100% fresh.
        map.remove("dialog_msgsel_text");
        for i in 0..9 {
            map.remove(&format!("dialog_msgsel_opt{i}"));
        }
        if hdr.len() < 8 {
            return false;
        }
        let hdr_count = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
        let count = idx_bytes
            .and_then(Self::parse_msgsel_option_index_count)
            .unwrap_or(hdr_count);
        map.insert("dialog_msgsel_count".to_string(), PointerValue::U32(count));
        if !(1..=9).contains(&count) {
            return false;
        }
        let text_off = 0x079C - 0x0708;
        if hdr.len() > text_off {
            let text = decode_tcvn3_to_utf8(&hdr[text_off..(text_off + 256).min(hdr.len())]);
            if !text.is_empty() {
                map.insert("dialog_msgsel_text".to_string(), PointerValue::Text(text));
            }
        }
        for i in 0..(count as usize) {
            let opt_off = i * 0x1BC;
            if opt_off + 4 >= opts.len() {
                break;
            }
            let end = (opt_off + 0x1B0).min(opts.len());
            let opt = decode_tcvn3_to_utf8(&opts[opt_off..end]);
            if !opt.is_empty() {
                map.insert(format!("dialog_msgsel_opt{i}"), PointerValue::Text(opt));
            }
        }
        Self::msgsel_dialog_ready(map).is_some()
    }

    fn msgsel_visible_signal(map: &BTreeMap<String, PointerValue>) -> bool {
        map.get("dialog_msgsel_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false)
    }

    fn derive_death_state(
        hp: Option<u32>,
        hp_max: Option<u32>,
        death_modal_visible: bool,
        verified_other_modal: bool,
    ) -> (bool, bool) {
        // The revive sheet is observed with HP=1 on the live client. HP alone
        // is never enough: the verified death style must also be present.
        let hp_supports_revive =
            hp_max.is_some_and(|max| max > 0) && hp.is_some_and(|current| current <= 1);
        let confirmed = death_modal_visible && hp_supports_revive && !verified_other_modal;
        (confirmed, confirmed)
    }

    fn msgsel_open_signal(map: &BTreeMap<String, PointerValue>) -> bool {
        // Count/options remain populated after a menu closes.  They are useful
        // content only after the lifecycle style says that KUiMsgSel is live.
        Self::msgsel_visible_signal(map)
    }

    fn msgsel_dialog_ready(map: &BTreeMap<String, PointerValue>) -> Option<u32> {
        if !Self::msgsel_visible_signal(map) {
            return None;
        }
        let count = Self::msgsel_live_count(map)?;
        (0..count)
            .all(|idx| {
                map.get(&format!("dialog_msgsel_opt{idx}"))
                    .and_then(PointerValue::as_text)
                    .is_some_and(|text| !text.trim().is_empty())
            })
            .then_some(count)
    }

    /// Reads `KUiMsgSel` count+question (`+0x0708`, 408B), up to 9 options (`+0x2088`, 3996B <= 4096B cap),
    /// and exact option index table `m_nOptionIndex[10]` (`+0x3404`, 40B) in 1 batched call (`SPEC_05` / `SPEC_18`).
    async fn read_msgsel_single_span(
        &self,
        msgsel_self_va: u64,
        map: &mut BTreeMap<String, PointerValue>,
    ) -> bool {
        map.remove("dialog_msgsel_identity");
        const HDR_START: u64 = 0x0708;
        const HDR_LEN: usize = 408; // covers count (+0) & question text (+0x94..+0x194)
        const OPTS_START: u64 = 0x2088;
        const OPTS_LEN: usize = 8 * 0x1BC; // 3552 bytes (<= 4096 dd cap, covers opt0..opt7 including scrolled opt6!)
        const IDX_START: u64 = 0x3404;
        const IDX_LEN: usize = 40; // m_nOptionIndex[10]
        for _ in 0..2 {
            let Ok(batch) = self.mem_client.read_memory_batch(&self.adb_serial,self.pid,&[
                (msgsel_self_va+4,4), (msgsel_self_va+IDX_START,IDX_LEN),
                (msgsel_self_va+HDR_START,HDR_LEN), (msgsel_self_va+OPTS_START,OPTS_LEN),
                (msgsel_self_va+IDX_START,IDX_LEN), (msgsel_self_va+4,4),
            ]).await else { continue; };
            let style = batch.first().and_then(|b| b.as_ref());
            if style != batch.get(5).and_then(|b| b.as_ref())
                || batch.get(1) != batch.get(4)
                || !style.is_some_and(|b| b.len()==4 && u32::from_le_bytes([b[0],b[1],b[2],b[3]]) & 0x80000000 != 0) {
                continue;
            }
            if let (Some(Some(hdr)),Some(Some(opts))) = (batch.get(2),batch.get(3)) {
                map.insert("dialog_msgsel_visible".into(),PointerValue::Bool(true));
                if Self::decode_msgsel_spans_into(hdr,opts,batch.get(1).and_then(|b| b.as_deref()),map) {
                    let reader = crate::readers::RamReader::new(
                        self.mem_client.as_ref(), &self.adb_serial, self.pid, self.lib_base_va);
                    if let Some(identity) = crate::readers::dialog::read_identity(&reader,msgsel_self_va).await {
                        let count = Self::msgsel_live_count(map).unwrap_or(0) as usize;
                        let labels_match = count == identity.option_hex.len()
                            && identity.option_hex.iter().enumerate().all(|(i, hex)| {
                                let raw: Option<Vec<u8>> = (0..hex.len()).step_by(2)
                                    .map(|j| u8::from_str_radix(&hex[j..j+2],16).ok()).collect();
                                raw.is_some_and(|raw| map.get(&format!("dialog_msgsel_opt{i}"))
                                    .and_then(PointerValue::as_text)
                                    == Some(decode_tcvn3_to_utf8(&raw).as_str()))
                            });
                        let style_after = reader.read(msgsel_self_va+4,4).await;
                        if labels_match && style_after.as_ref() == style {
                            if let Ok(json) = serde_json::to_string(&identity) {
                                map.insert("dialog_msgsel_identity".into(),PointerValue::Text(json));
                                return true;
                            }
                        }
                    }
                }
            }
        }
        map.insert("dialog_msgsel_visible".into(),PointerValue::Bool(false));
        false
    }

    fn decode_learned_skills(buf: &[u8]) -> Vec<atfarm_contracts::LearnedSkillSnapshot> {
        crate::readers::skills::parse(buf).unwrap_or_default()
    }

    /// Reads active shop inventory from `KPlayer+0x170` (`m_nBuyIdx`) & `KBuySell` (`g_pCoreShell + 0x2AD0A4`),
    /// resolving item names (`+0xB30`), GDP (`+0xB8C`), level (`+0xA8`), and verified copper price (`+0x4A4`, fallback `+0x9C`) (`SPEC_08`/`SPEC_12B`).
    async fn scan_shop_items_from_kuishop(
        &self,
        _shop_va: u64,
        core_va: u64,
        k_player_va: Option<u64>,
    ) -> Vec<ShopItemSnapshot> {
        let Some(player_va) = k_player_va else {
            return Vec::new();
        };
        let kbuysell_va = core_va + 0x2AD0A4;
        let Ok(hdr_batch) = self
            .mem_client
            .read_memory_batch(
                &self.adb_serial,
                self.pid,
                &[(kbuysell_va, 0x18), (player_va + 0x170, 4)],
            )
            .await
        else {
            return Vec::new();
        };
        let (Some(Some(kbs_buf)), Some(Some(bidx_buf))) = (hdr_batch.first(), hdr_batch.get(1))
        else {
            return Vec::new();
        };
        if kbs_buf.len() < 0x18 || bidx_buf.len() < 4 {
            return Vec::new();
        }
        let buy_idx = i32::from_le_bytes([bidx_buf[0], bidx_buf[1], bidx_buf[2], bidx_buf[3]]);
        let pp_sell_va =
            u32::from_le_bytes([kbs_buf[0], kbs_buf[1], kbs_buf[2], kbs_buf[3]]) as u64;
        let p_items_va =
            u32::from_le_bytes([kbs_buf[4], kbs_buf[5], kbs_buf[6], kbs_buf[7]]) as u64;
        let width =
            i32::from_le_bytes([kbs_buf[0x0C], kbs_buf[0x0D], kbs_buf[0x0E], kbs_buf[0x0F]]);
        let height =
            i32::from_le_bytes([kbs_buf[0x10], kbs_buf[0x11], kbs_buf[0x12], kbs_buf[0x13]]);
        let max_item =
            i32::from_le_bytes([kbs_buf[0x14], kbs_buf[0x15], kbs_buf[0x16], kbs_buf[0x17]]);
        if buy_idx < 0
            || buy_idx >= height
            || width <= 0
            || max_item <= 0
            || !is_valid_userspace_addr(pp_sell_va)
            || !is_valid_userspace_addr(p_items_va)
        {
            return Vec::new();
        }
        let Ok(row_ptr_batch) = self
            .mem_client
            .read_memory_batch(
                &self.adb_serial,
                self.pid,
                &[(pp_sell_va + (buy_idx as u64) * 4, 4)],
            )
            .await
        else {
            return Vec::new();
        };
        let Some(Some(row_ptr_buf)) = row_ptr_batch.first() else {
            return Vec::new();
        };
        if row_ptr_buf.len() < 4 {
            return Vec::new();
        }
        let row_va = u32::from_le_bytes([
            row_ptr_buf[0],
            row_ptr_buf[1],
            row_ptr_buf[2],
            row_ptr_buf[3],
        ]) as u64;
        if !is_valid_userspace_addr(row_va) {
            return Vec::new();
        }
        let max_cols = (width.min(64) as usize).max(1);
        let Ok(row_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &[(row_va, max_cols * 4)])
            .await
        else {
            return Vec::new();
        };
        let Some(Some(row_bytes)) = row_batch.first() else {
            return Vec::new();
        };
        let mut valid_idxs: Vec<i32> = Vec::new();
        let mut reqs: Vec<(u64, usize)> = Vec::new();
        for shop_n_idx in 0..max_cols {
            let r_off = shop_n_idx * 4;
            if r_off + 4 > row_bytes.len() {
                break;
            }
            let kbs_item_idx = i32::from_le_bytes([
                row_bytes[r_off],
                row_bytes[r_off + 1],
                row_bytes[r_off + 2],
                row_bytes[r_off + 3],
            ]);
            if kbs_item_idx < 0 {
                break;
            }
            if kbs_item_idx >= max_item {
                continue;
            }
            let it_va = p_items_va + (kbs_item_idx as u64) * 0xC48;
            if is_valid_userspace_addr(it_va) {
                valid_idxs.push(shop_n_idx as i32);
                reqs.push((it_va + 0x94, 0x30));
                reqs.push((it_va + 0x4A4, 4));
                reqs.push((it_va + 0xB30, 64));
                reqs.push((it_va + 0xB8C, 4));
            }
        }
        if reqs.is_empty() {
            return Vec::new();
        }
        let Ok(it_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &reqs)
            .await
        else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(valid_idxs.len());
        for (i, n_idx) in valid_idxs.into_iter().enumerate() {
            let Some(Some(b_attr)) = it_batch.get(i * 4) else {
                continue;
            };
            let Some(Some(b_price4a4)) = it_batch.get(i * 4 + 1) else {
                continue;
            };
            let Some(Some(b_name)) = it_batch.get(i * 4 + 2) else {
                continue;
            };
            let Some(Some(b_gdp)) = it_batch.get(i * 4 + 3) else {
                continue;
            };
            if b_attr.len() < 0x30 || b_price4a4.len() < 4 || b_gdp.len() < 4 {
                continue;
            }
            let price_4a4 = u32::from_le_bytes([
                b_price4a4[0],
                b_price4a4[1],
                b_price4a4[2],
                b_price4a4[3],
            ]);
            let price_9c = u32::from_le_bytes([
                b_attr[0x08],
                b_attr[0x09],
                b_attr[0x0A],
                b_attr[0x0B],
            ]);
            let price_xu = if price_4a4 > 0 { price_4a4 } else { price_9c };
            out.push(ShopItemSnapshot {
                n_idx,
                genre: b_gdp[0],
                detail: b_gdp[1],
                particular: u16::from_le_bytes([b_gdp[2], b_gdp[3]]),
                level_req: u16::from_le_bytes([b_attr[0x14], b_attr[0x15]]),
                price_xu,
                name: decode_tcvn3_to_utf8(b_name),
            });
        }
        out
    }

    /// Scans active ground drop items from `KObjSet` (`[g_pCoreShell + 0x2AD55C]`, `SPEC_08`).
    async fn scan_ground_objs_from_kobjset(
        &self,
        obj_set_va: u64,
        sw_arr_va: u64,
        map_id: u32,
    ) -> Vec<GroundItemSnapshot> {
        let Ok(hdr_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &[(obj_set_va + 0x50, 0x10)])
            .await
        else {
            return Vec::new();
        };
        let Some(Some(hdr)) = hdr_batch.first() else {
            return Vec::new();
        };
        if hdr.len() < 0x10 {
            return Vec::new();
        }
        let link_tbl_va = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]) as u64;
        let cap = i32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]).clamp(0, 512);
        let obj_arr_va = u32::from_le_bytes([hdr[0x0C], hdr[0x0D], hdr[0x0E], hdr[0x0F]]) as u64;
        if cap <= 0 || !is_valid_userspace_addr(link_tbl_va) || !is_valid_userspace_addr(obj_arr_va)
        {
            return Vec::new();
        }
        let Ok(link_batch) = self
            .mem_client
            .read_memory_batch(
                &self.adb_serial,
                self.pid,
                &[(link_tbl_va, (cap as usize).min(256) * 8)],
            )
            .await
        else {
            return Vec::new();
        };
        let Some(Some(link_bytes)) = link_batch.first() else {
            return Vec::new();
        };
        let mut active_indices: Vec<i32> = Vec::new();
        let mut cur = 0usize;
        for _ in 0..cap.min(256) {
            let next_off = cur * 8 + 8;
            if next_off + 4 > link_bytes.len() {
                break;
            }
            let next_idx = i32::from_le_bytes([
                link_bytes[next_off],
                link_bytes[next_off + 1],
                link_bytes[next_off + 2],
                link_bytes[next_off + 3],
            ]);
            if next_idx <= 0 || next_idx >= cap {
                break;
            }
            if active_indices.contains(&next_idx) {
                break;
            }
            active_indices.push(next_idx);
            cur = next_idx as usize;
            if active_indices.len() >= 48 {
                break;
            }
        }
        if active_indices.is_empty() {
            return Vec::new();
        }
        let obj_reqs: Vec<(u64, usize)> = active_indices
            .iter()
            .map(|&idx| (obj_arr_va + (idx as u64) * 0x1184, 0x70))
            .collect();
        let Ok(obj_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &obj_reqs)
            .await
        else {
            return Vec::new();
        };
        struct RawGroundObj {
            idx: i32,
            id: u32,
            kind: i32,
            sw_idx: i32,
            reg_idx: i32,
            map_x: i32,
            map_y: i32,
            off_x: i32,
            off_y: i32,
            name: String,
            item_key: u32,
            quality_tier: u32,
        }
        let mut parsed: Vec<RawGroundObj> = Vec::new();
        for (i, &idx) in active_indices.iter().enumerate() {
            let Some(Some(b)) = obj_batch.get(i) else {
                continue;
            };
            if b.len() < 0x70 {
                continue;
            }
            let id = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let kind = i32::from_le_bytes([b[0x08], b[0x09], b[0x0A], b[0x0B]]);
            let sw_idx = i32::from_le_bytes([b[0x14], b[0x15], b[0x16], b[0x17]]);
            let reg_idx = i32::from_le_bytes([b[0x18], b[0x19], b[0x1A], b[0x1B]]);
            if id == 0 || !(0..64).contains(&sw_idx) || reg_idx < 0 || (kind != 2 && kind != 3) {
                continue;
            }
            let map_x = i32::from_le_bytes([b[0x1C], b[0x1D], b[0x1E], b[0x1F]]);
            let map_y = i32::from_le_bytes([b[0x20], b[0x21], b[0x22], b[0x23]]);
            let off_x = i32::from_le_bytes([b[0x24], b[0x25], b[0x26], b[0x27]]);
            let off_y = i32::from_le_bytes([b[0x28], b[0x29], b[0x2A], b[0x2B]]);
            let raw_name = &b[0x40..0x60];
            let name_end = raw_name
                .iter()
                .position(|&c| c == 0 || c == 0xCC)
                .unwrap_or(raw_name.len());
            let name = decode_tcvn3_to_utf8(&raw_name[..name_end]);
            let item_key = u32::from_le_bytes([b[0x68], b[0x69], b[0x6A], b[0x6B]]);
            let quality_tier = u32::from_le_bytes([b[0x6C], b[0x6D], b[0x6E], b[0x6F]]);
            parsed.push(RawGroundObj {
                idx,
                id,
                kind,
                sw_idx,
                reg_idx,
                map_x,
                map_y,
                off_x,
                off_y,
                name,
                item_key,
                quality_tier,
            });
        }
        if parsed.is_empty() {
            return Vec::new();
        }
        let mut unique_sw: Vec<i32> = Vec::new();
        for p in &parsed {
            if !unique_sw.contains(&p.sw_idx) {
                unique_sw.push(p.sw_idx);
            }
        }
        let sw_reqs: Vec<(u64, usize)> = unique_sw
            .iter()
            .map(|&sw_idx| (sw_arr_va + (sw_idx as u64) * 0xFC + 0x14, 4))
            .collect();
        let Ok(sw_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &sw_reqs)
            .await
        else {
            return Vec::new();
        };
        let mut sw_regs_map: HashMap<i32, u64> = HashMap::with_capacity(unique_sw.len());
        for (i, &sw_idx) in unique_sw.iter().enumerate() {
            if let Some(Some(sb)) = sw_batch.get(i) {
                if sb.len() >= 4 {
                    let regs_va = u32::from_le_bytes([sb[0], sb[1], sb[2], sb[3]]) as u64;
                    if is_valid_userspace_addr(regs_va) {
                        sw_regs_map.insert(sw_idx, regs_va);
                    }
                }
            }
        }
        let mut reg_reqs: Vec<(u64, usize)> = Vec::new();
        let mut reg_addr_to_idx: HashMap<u64, usize> = HashMap::new();
        let mut item_reg_req_idx: Vec<Option<usize>> = Vec::with_capacity(parsed.len());
        for p in &parsed {
            if let Some(&regs_va) = sw_regs_map.get(&p.sw_idx) {
                let addr = regs_va + (p.reg_idx as u64) * 0xEF4 + 0xD8;
                let r_i = *reg_addr_to_idx.entry(addr).or_insert_with(|| {
                    let idx = reg_reqs.len();
                    reg_reqs.push((addr, 8));
                    idx
                });
                item_reg_req_idx.push(Some(r_i));
            } else {
                item_reg_req_idx.push(None);
            }
        }
        if reg_reqs.is_empty() {
            return Vec::new();
        }
        let Ok(reg_batch) = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &reg_reqs)
            .await
        else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(parsed.len());
        for (i, p) in parsed.into_iter().enumerate() {
            let Some(r_idx) = item_reg_req_idx[i] else {
                continue;
            };
            let Some(Some(rb)) = reg_batch.get(r_idx) else {
                continue;
            };
            if rb.len() < 8 {
                continue;
            }
            let rx = i32::from_le_bytes([rb[0], rb[1], rb[2], rb[3]]);
            let ry = i32::from_le_bytes([rb[4], rb[5], rb[6], rb[7]]);
            let mps_x = rx + (p.map_x << 5) + (p.off_x >> 10);
            let mps_y = ry + (p.map_y << 5) + (p.off_y >> 10);
            out.push(GroundItemSnapshot {
                obj_index: p.idx,
                obj_id: p.id,
                kind: p.kind,
                name: p.name,
                map_id,
                pos_x: mps_x / 256,
                pos_y: mps_y / 512,
                item_key: p.item_key,
                genre: ((p.item_key >> 24) & 0xFF) as u8,
                detail: ((p.item_key >> 16) & 0xFF) as u8,
                particular: (p.item_key & 0xFFFF) as u16,
                quality_tier: p.quality_tier,
            });
        }
        out
    }

    /// Runs a read-only sanity probe against the ELF header and verified anchor RVAs
    /// computed dynamically from `lib_base_va + rva`.
    pub async fn sanity_probe(&self) -> Result<(), String> {
        let requests = self.build_anchor_requests();
        if requests.is_empty() {
            return Err("Manifest telemetry không có symbol anchor nào để kiểm tra.".to_string());
        }
        let batch = self
            .mem_client
            .read_memory_batch(&self.adb_serial, self.pid, &requests)
            .await
            .map_err(|e| format!("Lỗi đọc bộ nhớ khi Sanity Probe: {e}"))?;

        let elf_ok = batch
            .first()
            .and_then(|b| b.as_deref())
            .map(|b| b.len() >= 4 && b[..4] == ELF_MAGIC)
            .unwrap_or(false);

        if !elf_ok {
            return Err(format!(
                "Sanity Probe thất bại: ELF header tại 0x{:x} không hợp lệ hoặc ngoài vùng nhớ.",
                self.lib_base_va
            ));
        }

        if requests.len() > 1 {
            let anchor_hits = batch[1..].iter().filter(|b| b.is_some()).count();
            if anchor_hits == 0 {
                return Err(format!(
                    "Sanity Probe thất bại: không đọc được symbol anchor nào từ base 0x{:x}.",
                    self.lib_base_va
                ));
            }
        }

        Ok(())
    }

    fn build_anchor_requests(&self) -> Vec<(u64, usize)> {
        let mut reqs = Vec::with_capacity(8);
        // Index 0: ELF magic header at dynamic base_va
        reqs.push((self.lib_base_va, 4));

        // Anchor symbols from telemetry manifest (computed dynamically: base_va + rva)
        let preferred_anchors = [
            "KUiLogin",
            "KLogin::SendUserLoginRequest",
            "KUiSelServer",
            "SelRole",
            "KUiTaskNote",
        ];

        for anchor_name in preferred_anchors {
            if let Some(rva) = self.manifest.symbol_rva(anchor_name) {
                if let Some(va) = compute_va(self.lib_base_va, rva) {
                    reqs.push((va, 16));
                }
            }
        }

        // If manifest used custom symbol names, include up to 4 verified symbols
        if reqs.len() == 1 {
            for sym in self.manifest.symbols.iter().filter(|s| s.verified).take(4) {
                if let Some(va) = compute_va(self.lib_base_va, sym.rva) {
                    reqs.push((va, 16));
                }
            }
        }

        reqs
    }
    fn build_snapshot_requests(&self) -> Vec<(u64, usize)> {
        let mut reqs = Vec::with_capacity(3);
        // Index 0: ELF magic header at dynamic base_va (liveness + integrity check)
        reqs.push((self.lib_base_va, 4));
        // Primary auth & task anchors (dynamic VA = base_va + rva)
        for anchor_name in ["KUiLogin", "KUiTaskNote"] {
            if let Some(rva) = self.manifest.symbol_rva(anchor_name) {
                if let Some(va) = compute_va(self.lib_base_va, rva) {
                    reqs.push((va, 16));
                }
            }
        }
        reqs
    }
}

#[async_trait]
impl GameStateProvider for LiveMemoryStateProvider {
    fn set_pinned_combat_target(&self, npc_id: Option<u32>) {
        *self.pinned_combat_npc_id.lock().unwrap() = npc_id;
    }

    async fn read_snapshot(&self) -> Result<WorldSnapshot, String> {
        let t0 = Instant::now();
        let pinned = self.sha256_verified && self.manifest.selected_kht2_sha256().is_some();
        if !pinned { return Err("IntegrityError: binary SHA-256 pin is not verified".into()); }
        let reader = crate::readers::RamReader::new(self.mem_client.as_ref(), &self.adb_serial, self.pid, self.lib_base_va);
        let cached_roots = self.roots_cache.lock().unwrap().clone();
        let roots = if let Some(roots) = cached_roots {
            if roots.unchanged(&reader).await { Some(roots) } else { None }
        } else { None };
        let roots = match roots {
            Some(roots) => Some(roots),
            None => crate::readers::roots::Roots::resolve(&reader, pinned).await,
        };
        if let Some(pid) = reader.lost_pid() {
            return Err(format!("{PROCESS_LOST_ERR_PREFIX} ESRCH tiến trình PID {pid} đã kết thúc"));
        }
        *self.roots_cache.lock().unwrap() = roots.clone();

        // Fast-path steady-state single-batch read: verifies ELF magic + all cached intermediate
        // parent pointers AND reads every leaf value + contiguous KTask::nSave[] span + KNpc skills in ONE batch.
        let cached_opt = self.chain_cache.lock().unwrap().clone();
        type FastReadOutcome = (
            BTreeMap<String, PointerValue>,
            BTreeMap<u32, i32>,
            Vec<atfarm_contracts::LearnedSkillSnapshot>,
        );
        let fast_hit: Option<FastReadOutcome> = if let Some(ref cache) = cached_opt {
            if !cache.leaves.is_empty() {
                let eager_dialog_mode = self.last_dialog_active.load(Ordering::Relaxed);
                let mut eager_leaves: Vec<(usize, &(String, u64, PointerValueType))> = Vec::new();
                let mut lazy_leaves: Vec<&(String, u64, PointerValueType)> = Vec::new();
                for leaf in &cache.leaves {
                    let is_lazy = Self::is_lazy_dialog_text_key(&leaf.0);
                    let promote_talk_or_info =
                        eager_dialog_mode && (leaf.0 == "dialog_talk_text" || leaf.0 == "dialog_info_text");
                    if is_lazy && !promote_talk_or_info {
                        lazy_leaves.push(leaf);
                    } else {
                        let req_idx = 1 + cache.parent_checks.len() + eager_leaves.len();
                        eager_leaves.push((req_idx, leaf));
                    }
                }
                let extra_ktask_len =
                    usize::from(cache.ktask_span.is_some()) + cache.ktask_extras.len();
                let include_eager_msgsel = eager_dialog_mode && cache.msgsel_self_va.is_some();
                let mut reqs: Vec<(u64, usize)> = Vec::with_capacity(
                    1 + cache.parent_checks.len()
                        + eager_leaves.len()
                        + extra_ktask_len
                        + if include_eager_msgsel { 3 } else { 0 },
                );
                reqs.push((self.lib_base_va, 4));
                for &(p_addr, _) in &cache.parent_checks {
                    reqs.push((p_addr, 4));
                }
                for (_, (_, leaf_addr, vtype)) in &eager_leaves {
                    reqs.push((*leaf_addr, vtype.byte_len()));
                }
                let ktask_span_idx = if let Some((span_va, _start, span_count)) = cache.ktask_span {
                    let idx = reqs.len();
                    reqs.push((span_va, (span_count as usize * 4).min(4096)));
                    Some(idx)
                } else {
                    None
                };
                let ktask_extras_start = reqs.len();
                for &(va, _start_id, cnt) in &cache.ktask_extras {
                    reqs.push((va, (cnt as usize * 4).min(4096)));
                }
                let map_overlay_idx = if let Some((ptr_va, _, _)) = cache.map_overlay_spec {
                    let idx = reqs.len();
                    reqs.push((ptr_va, 4));
                    Some(idx)
                } else {
                    None
                };
                // SPEC_18: When dialog was active on previous tick, coalesce KUiMsgSel spans right into
                // Batch 1 for 100% fresh zero-cache dialog reads in a single ADB round-trip (<= 120 ms)!
                let eager_msgsel_start = if include_eager_msgsel {
                    let ms_va = cache.msgsel_self_va.unwrap();
                    let start = reqs.len();
                    reqs.push((ms_va + 0x0708, 408));
                    reqs.push((ms_va + 0x2088, 8 * 0x1BC));
                    reqs.push((ms_va + 0x3404, 40));
                    Some(start)
                } else {
                    None
                };

                match self
                    .mem_client
                    .read_memory_batch(&self.adb_serial, self.pid, &reqs)
                    .await
                {
                    Ok(batch) => {
                        let elf_ok = batch
                            .first()
                            .and_then(|b| b.as_deref())
                            .map(|b| b.len() >= 4 && b[..4] == ELF_MAGIC)
                            .unwrap_or(false);
                        let parents_ok = elf_ok
                            && cache
                                .parent_checks
                                .iter()
                                .enumerate()
                                .all(|(i, &(_, exp))| {
                                    batch
                                        .get(1 + i)
                                        .and_then(|b| b.as_deref())
                                        .map(|b| {
                                            b.len() >= 4
                                                && u32::from_le_bytes([b[0], b[1], b[2], b[3]])
                                                    == exp
                                        })
                                        .unwrap_or(false)
                                });
                        if parents_ok {
                            let mut map = BTreeMap::new();
                            for (req_idx, (key, _, vtype)) in &eager_leaves {
                                if let Some(bytes) = batch.get(*req_idx).and_then(|b| b.as_deref())
                                {
                                    if let Some(val) = decode_pointer_leaf(*vtype, bytes) {
                                        map.insert(key.clone(), val);
                                    }
                                }
                            }
                            if let (Some(mo_idx), Some((_, mo_off, mo_vt))) =
                                (map_overlay_idx, cache.map_overlay_spec)
                            {
                                let ptr_u32 = batch
                                    .get(mo_idx)
                                    .and_then(|b| b.as_deref())
                                    .filter(|b| b.len() >= 4)
                                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                                    .unwrap_or(0);
                                let ptr = u64::from(ptr_u32);
                                if is_valid_userspace_addr(ptr) {
                                    if let Some(leaf_va) = checked_offset_addr(ptr, mo_off) {
                                        if let Ok(mb) = self
                                            .mem_client
                                            .read_memory_batch(
                                                &self.adb_serial,
                                                self.pid,
                                                &[(leaf_va, mo_vt.byte_len())],
                                            )
                                            .await
                                        {
                                            if let Some(Some(bytes)) = mb.first() {
                                                if let Some(val) = decode_pointer_leaf(mo_vt, bytes) {
                                                    map.insert(
                                                        "ui_map_overlay_visible".to_string(),
                                                        val,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                } else {
                                    map.insert(
                                        "ui_map_overlay_visible".to_string(),
                                        PointerValue::Bool(false),
                                    );
                                }
                            }
                            // A stale count/options block is not a live dialog. The lifecycle
                            // visibility bit is required before any lazy MsgSel read.
                            let talk_open = map
                                .get("dialog_talk_visible")
                                .and_then(PointerValue::as_bool)
                                .unwrap_or(false);
                            let msgsel_open = Self::msgsel_open_signal(&map);
                            let info_open = map
                                .get("dialog_info_visible")
                                .and_then(PointerValue::as_bool)
                                .unwrap_or(false);
                            let mut msgsel_span_done = false;
                            if msgsel_open {
                                if let Some(start) = eager_msgsel_start {
                                    if let (Some(Some(hdr)), Some(Some(opts))) =
                                        (batch.get(start), batch.get(start + 1))
                                    {
                                        let idx_b = batch.get(start + 2).and_then(|b| b.as_deref());
                                        msgsel_span_done =
                                            Self::decode_msgsel_spans_into(hdr, opts, idx_b, &mut map);
                                    }
                                }
                                {
                                    if let Some(ms_va) = cache.msgsel_self_va {
                                        msgsel_span_done =
                                            self.read_msgsel_single_span(ms_va, &mut map).await;
                                    }
                                }
                            }
                            if (talk_open || (msgsel_open && !msgsel_span_done) || info_open)
                                && !lazy_leaves.is_empty()
                            {
                                let needed: Vec<&(String, u64, PointerValueType)> = lazy_leaves
                                    .into_iter()
                                    .filter(|(k, _, _)| {
                                        (talk_open && k == "dialog_talk_text" && !map.contains_key("dialog_talk_text"))
                                            || (info_open && k == "dialog_info_text" && !map.contains_key("dialog_info_text"))
                                            || (msgsel_open
                                                && !msgsel_span_done
                                                && (k == "dialog_msgsel_text"
                                                    || k.starts_with("dialog_msgsel_opt")))
                                    })
                                    .collect();
                                if !needed.is_empty() {
                                    let dreqs: Vec<(u64, usize)> = needed
                                        .iter()
                                        .map(|(_, va, vt)| (*va, vt.byte_len()))
                                        .collect();
                                    if let Ok(dbatch) = self
                                        .mem_client
                                        .read_memory_batch(&self.adb_serial, self.pid, &dreqs)
                                        .await
                                    {
                                        for (i, (key, _, vtype)) in needed.iter().enumerate() {
                                            if let Some(bytes) =
                                                dbatch.get(i).and_then(|b| b.as_deref())
                                            {
                                                if let Some(val) =
                                                    decode_pointer_leaf(*vtype, bytes)
                                                {
                                                    map.insert(key.clone(), val);
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let mut ktask_vars = BTreeMap::new();
                            if let (Some(idx), Some((_, span_start, _))) =
                                (ktask_span_idx, cache.ktask_span)
                            {
                                if let Some(bytes) = batch.get(idx).and_then(|b| b.as_deref()) {
                                    decode_ktask_span_into(bytes, span_start, &mut ktask_vars);
                                }
                            }
                            for (i, &(_va, start_id, _cnt)) in cache.ktask_extras.iter().enumerate()
                            {
                                if let Some(bytes) =
                                    batch.get(ktask_extras_start + i).and_then(|b| b.as_deref())
                                {
                                    decode_ktask_span_into(bytes, start_id, &mut ktask_vars);
                                }
                            }
                            Some((map, ktask_vars, Vec::new()))
                        } else {
                            *self.chain_cache.lock().unwrap() = None;
                            None
                        }
                    }
                    Err(MemoryReadError::ProcessExited(pid)) => {
                        *self.chain_cache.lock().unwrap() = None;
                        return Err(format!(
                            "{PROCESS_LOST_ERR_PREFIX} ESRCH tiến trình PID {pid} đã kết thúc"
                        ));
                    }
                    Err(_) => {
                        *self.chain_cache.lock().unwrap() = None;
                        None
                    }
                }
            } else {
                None
            }
        } else {
            None
        };

        let (integrity_ok, chain_values, ktask_vars, learned_skills) =
            if let Some((map, ktasks, skills)) = fast_hit {
                (true, map, ktasks, skills)
            } else {
                let requests = self.build_snapshot_requests();

                let batch = match self
                    .mem_client
                    .read_memory_batch(&self.adb_serial, self.pid, &requests)
                    .await
                {
                    Ok(b) => b,
                    Err(MemoryReadError::ProcessExited(pid)) => {
                        return Err(format!(
                            "{PROCESS_LOST_ERR_PREFIX} ESRCH tiến trình PID {pid} đã kết thúc"
                        ));
                    }
                    Err(MemoryReadError::Transport(msg)) => {
                        // Double-check whether process actually exited vs transient transport drop
                        match self
                            .mem_client
                            .pidof(&self.adb_serial, &self.package_name)
                            .await
                        {
                            Ok(None) => {
                                return Err(format!(
                                    "{PROCESS_LOST_ERR_PREFIX} pidof trả về rỗng (PID {} đã thoát)",
                                    self.pid
                                ));
                            }
                            Ok(Some(new_pid)) if new_pid != self.pid => {
                                return Err(format!(
                                    "{PROCESS_LOST_ERR_PREFIX} PID đã đổi từ {} sang {new_pid}",
                                    self.pid
                                ));
                            }
                            _ => return Err(msg),
                        }
                    }
                };

                let elf_ok = batch
                    .first()
                    .and_then(|b| b.as_deref())
                    .map(|b| b.len() >= 4 && b[..4] == ELF_MAGIC)
                    .unwrap_or(false);

                if !elf_ok {
                    // Confirm if PID disappeared or changed
                    match self
                        .mem_client
                        .pidof(&self.adb_serial, &self.package_name)
                        .await
                    {
                        Ok(None) => {
                            return Err(format!(
                                "{PROCESS_LOST_ERR_PREFIX} Tiến trình {} không còn chạy",
                                self.pid
                            ));
                        }
                        Ok(Some(new_pid)) if new_pid != self.pid => {
                            return Err(format!(
                                "{PROCESS_LOST_ERR_PREFIX} Tiến trình đổi PID {} -> {new_pid}",
                                self.pid
                            ));
                        }
                        _ => {}
                    }
                }

                let anchor_hits = batch.iter().skip(1).filter(|b| b.is_some()).count();
                let ok = elf_ok && (requests.len() <= 1 || anchor_hits > 0);

                // SPEC_04 §5.1: Batched Fail-Closed resolution of all verified pointer chains + KTask::nSave[]
                let (values, ktasks, skills_cold) = if ok
                    && self
                        .manifest
                        .pointer_chains
                        .values()
                        .any(|c| c.verified && c.base_rva > 0)
                {
                    match resolve_pointer_chains_batched_traced(
                        self.mem_client.as_ref(),
                        &self.adb_serial,
                        self.pid,
                        self.lib_base_va,
                        &self.manifest.pointer_chains,
                    )
                    .await
                    {
                        Ok((mut map, mut new_cache)) => {
                            let mut ktasks_out = BTreeMap::new();
                            if let Some(ref kc) = self.manifest.ktask_core {
                                if kc.verified && kc.base_rva > 0 {
                                    if let Some(base_ptr_va) =
                                        compute_va(self.lib_base_va, kc.base_rva)
                                    {
                                        // Reuse already-read g_pCoreShell pointer from parent_checks if present
                                        let core_ptr = new_cache
                                            .parent_checks
                                            .iter()
                                            .find(|&&(a, _)| a == base_ptr_va)
                                            .map(|&(_, v)| v as u64);
                                        if let Some(core_va) =
                                            core_ptr.filter(|&p| is_valid_userspace_addr(p))
                                        {
                                            if let Some(arr_base) =
                                                core_va.checked_add(kc.array_offset)
                                            {
                                                let count = kc
                                                    .span_count
                                                    .min(kc.max_task.saturating_sub(kc.span_start))
                                                    .min(1024);
                                                if let Some(span_va) = arr_base
                                                    .checked_add(u64::from(kc.span_start) * 4)
                                                {
                                                    let extra_spans = coalesce_ktask_extra_spans(
                                                        arr_base,
                                                        kc.span_start,
                                                        count,
                                                        kc.max_task,
                                                        &kc.extra_var_ids,
                                                    );
                                                    let mut kreqs =
                                                        vec![(span_va, (count as usize) * 4)];
                                                    for &(eva, _sid, cnt) in &extra_spans {
                                                        kreqs.push((
                                                            eva,
                                                            (cnt as usize * 4).min(4096),
                                                        ));
                                                    }
                                                    if let Ok(kbatch) = self
                                                        .mem_client
                                                        .read_memory_batch(
                                                            &self.adb_serial,
                                                            self.pid,
                                                            &kreqs,
                                                        )
                                                        .await
                                                    {
                                                        if let Some(Some(span_bytes)) =
                                                            kbatch.first()
                                                        {
                                                            decode_ktask_span_into(
                                                                span_bytes,
                                                                kc.span_start,
                                                                &mut ktasks_out,
                                                            );
                                                        }
                                                        for (i, &(_eva, sid, _cnt)) in
                                                            extra_spans.iter().enumerate()
                                                        {
                                                            if let Some(Some(eb)) =
                                                                kbatch.get(1 + i)
                                                            {
                                                                decode_ktask_span_into(
                                                                    eb,
                                                                    sid,
                                                                    &mut ktasks_out,
                                                                );
                                                            }
                                                        }
                                                    }
                                                    new_cache.ktask_span =
                                                        Some((span_va, kc.span_start, count));
                                                    new_cache.ktask_extras = extra_spans;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            let mut skills_out = Vec::new();
                            if let Some(npc_va) = new_cache.k_npc_va {
                                if let Ok(sbatch) = self
                                    .mem_client
                                    .read_memory_batch(
                                        &self.adb_serial,
                                        self.pid,
                                        &[(npc_va + crate::readers::skills::SKILL_LIST_OFFSET + 0x40, 63 * 0x0C)],
                                    )
                                    .await
                                {
                                    if let Some(Some(bytes)) = sbatch.first() {
                                        skills_out = Self::decode_learned_skills(bytes);
                                    }
                                }
                            }
                            if let Some((ptr_va, mo_off, mo_vt)) = new_cache.map_overlay_spec {
                                if let Ok(pb) = self
                                    .mem_client
                                    .read_memory_batch(&self.adb_serial, self.pid, &[(ptr_va, 4)])
                                    .await
                                {
                                    let ptr = pb
                                        .first()
                                        .and_then(|b| b.as_deref())
                                        .filter(|b| b.len() >= 4)
                                        .map(|b| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])))
                                        .unwrap_or(0);
                                    if is_valid_userspace_addr(ptr) {
                                        if let Some(leaf_va) = checked_offset_addr(ptr, mo_off) {
                                            if let Ok(mb) = self
                                                .mem_client
                                                .read_memory_batch(
                                                    &self.adb_serial,
                                                    self.pid,
                                                    &[(leaf_va, mo_vt.byte_len())],
                                                )
                                                .await
                                            {
                                                if let Some(Some(bytes)) = mb.first() {
                                                    if let Some(val) = decode_pointer_leaf(mo_vt, bytes) {
                                                        map.insert(
                                                            "ui_map_overlay_visible".to_string(),
                                                            val,
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    } else {
                                        map.insert(
                                            "ui_map_overlay_visible".to_string(),
                                            PointerValue::Bool(false),
                                        );
                                    }
                                }
                            }
                            if Self::msgsel_open_signal(&map) {
                                if let Some(ms_va) = new_cache.msgsel_self_va {
                                    let _ = self.read_msgsel_single_span(ms_va, &mut map).await;
                                }
                            }
                            if !new_cache.leaves.is_empty() {
                                *self.chain_cache.lock().unwrap() = Some(new_cache);
                            }
                            (map, ktasks_out, skills_out)
                        }
                        Err(MemoryReadError::ProcessExited(pid)) => {
                            return Err(format!(
                                "{PROCESS_LOST_ERR_PREFIX} ESRCH tiến trình PID {pid} đã kết thúc"
                            ));
                        }
                        Err(_) => (BTreeMap::new(), BTreeMap::new(), Vec::new()),
                    }
                } else {
                    (BTreeMap::new(), BTreeMap::new(), Vec::new())
                };
                (ok, values, ktasks, skills_cold)
            };

        let read_latency_ms = t0.elapsed().as_millis() as u64;

        let mut snap = WorldSnapshot::empty(
            self.pid,
            self.lib_base_va,
            self.sha256_verified,
            current_epoch_ms(),
        );
        snap.device_id.clone_from(&self.device_id);
        snap.read_latency_ms = read_latency_ms;
        snap.integrity_ok = integrity_ok;

        // Populate verified character & mission fields from RAM pointer chains
        if let Some(name) = chain_values
            .get("player_name")
            .and_then(PointerValue::as_text)
        {
            snap.role_name = Some(name.to_string());
        }
        snap.level = chain_values
            .get("player_level")
            .and_then(PointerValue::as_u32);
        snap.hp = chain_values.get("player_hp").and_then(PointerValue::as_u32);
        snap.hp_max = chain_values
            .get("player_hp_max")
            .and_then(PointerValue::as_u32);
        snap.mp = chain_values.get("player_mp").and_then(PointerValue::as_u32);
        snap.mp_max = chain_values
            .get("player_mp_max")
            .and_then(PointerValue::as_u32);
        let death_modal_vis = chain_values
            .get("player_is_dead")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let verified_other_modal = chain_values
            .get("dialog_talk_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false)
            || chain_values
                .get("dialog_info_visible")
                .and_then(PointerValue::as_bool)
                .unwrap_or(false)
            || Self::msgsel_visible_signal(&chain_values);
        let (is_dead, is_revive_modal_open) =
            Self::derive_death_state(snap.hp, snap.hp_max, death_modal_vis, verified_other_modal);
        snap.is_dead = is_dead;
        snap.is_revive_modal_open = is_revive_modal_open;
        snap.map_id = chain_values
            .get("player_map_id")
            .and_then(PointerValue::as_u32);
        let map_changed = {
            let mut last = self.last_snapshot_map.lock().unwrap();
            let changed = *last != snap.map_id;
            *last = snap.map_id;
            changed
        };
        if map_changed {
            *self.terrain_cache.lock().await = Default::default();
            *self.nearby_monsters_cache.lock().unwrap() = (None, Vec::new());
            *self.nearby_players_cache.lock().unwrap() = (None, Vec::new());
            *self.ground_items_cache.lock().unwrap() = (None, Vec::new());
            *self.npc_pool_scan_cache.lock().unwrap() = Default::default();
            *self.pinned_combat_npc_id.lock().unwrap() = None;
            self.npc_meta_cache.lock().unwrap().clear();
            self.last_dialog_active.store(false, Ordering::Relaxed);
        }
        let mps_x = chain_values
            .get("player_pos_x")
            .and_then(PointerValue::as_i32);
        let mps_y = chain_values
            .get("player_pos_y")
            .and_then(PointerValue::as_i32);
        snap.position_mps = mps_x.zip(mps_y).map(|(x, y)| atfarm_contracts::MpsCoord { x, y });
        snap.pos_x = mps_x.map(|raw| raw / 256);
        snap.pos_y = mps_y.map(|raw| raw / 512);
        let player_doing = chain_values
            .get("player_doing")
            .and_then(PointerValue::as_i32);
        snap.is_meditating = player_doing == Some(13);
        snap.is_moving = if snap.is_meditating {
            false
        } else if let Some(d) = player_doing {
            d == 1
                || chain_values
                    .get("player_auto_moving")
                    .and_then(PointerValue::as_bool)
                    .unwrap_or(false)
        } else {
            chain_values
                .get("player_is_moving")
                .and_then(PointerValue::as_bool)
                .unwrap_or(false)
                || chain_values
                    .get("player_auto_moving")
                    .and_then(PointerValue::as_bool)
                    .unwrap_or(false)
        };
        snap.stat_points_free = chain_values
            .get("player_stat_points")
            .and_then(PointerValue::as_u32);
        snap.reputation = chain_values
            .get("player_reputation")
            .and_then(PointerValue::as_u32);
        snap.exp = chain_values
            .get("player_exp")
            .and_then(PointerValue::as_u32);
        // Exact KHT2M Lv 1..98 -> Lv 2..99 level-up EXP thresholds extracted from `settings_c.pak:0x2f3096c6`
        snap.exp_next_level = chain_values
            .get("player_exp_next_level")
            .and_then(PointerValue::as_u32)
            .or_else(|| snap.level.and_then(kht2_level_up_exp_threshold));
        snap.can_level_up = matches!(
            (snap.exp, snap.exp_next_level),
            (Some(exp), Some(need)) if need > 0 && exp >= need
        );
        snap.gold = chain_values
            .get("player_gold")
            .and_then(PointerValue::as_u32);
        snap.self_npc_id = chain_values
            .get("player_npc_id")
            .and_then(PointerValue::as_u32)
            .filter(|&id| id > 0);
        let npc_state_bits = chain_values
            .get("player_npc_state")
            .and_then(PointerValue::as_u32)
            .unwrap_or(0);
        snap.is_in_team = chain_values
            .get("is_in_team")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false)
            || (npc_state_bits & 0x2000) != 0;
        snap.is_team_captain = (npc_state_bits & 0x0800) != 0;
        snap.party_telemetry_known = chain_values.get("is_in_team").and_then(PointerValue::as_bool).is_some()
            && chain_values.get("player_npc_state").and_then(PointerValue::as_u32).is_some();
        snap.in_party = snap.party_telemetry_known.then_some(snap.is_in_team);
        snap.is_party_leader = snap.party_telemetry_known.then_some(snap.is_team_captain);
        snap.party_member_count = if snap.in_party == Some(false) {
            Some(0)
        } else if snap.in_party == Some(true) {
            chain_values.get("team_member_count").and_then(PointerValue::as_u32)
                .filter(|n| (1..=8).contains(n)).map(|n| n as u8)
        } else { None };
        // SPEC_23: `KNpc[1] + 0x6F6C` bit 1 (`0x0002`) = `m_bRideHorse` (verified disasm 0x99377e / 0x993814).
        snap.is_mounted = (npc_state_bits & 0x0002) != 0;
        snap.team_member_count = if snap.is_in_team {
            chain_values
                .get("team_member_count")
                .and_then(PointerValue::as_u32)
                .unwrap_or(1)
                .min(255) as u8
        } else {
            0
        };
        snap.friend_count = chain_values
            .get("friend_count")
            .and_then(PointerValue::as_u32);
        snap.pk_mode = chain_values
            .get("player_pk_mode")
            .and_then(PointerValue::as_u32)
            .and_then(verified_pk_mode);
        snap.ktask_vars = ktask_vars;
        snap.sect_contribution = snap
            .ktask_vars
            .get(&336)
            .copied()
            .filter(|&v| v >= 0)
            .map(|v| v as u32);
        snap.sumon_daily_completed = snap
            .ktask_vars
            .get(&346)
            .or_else(|| snap.ktask_vars.get(&3286))
            .copied()
            .filter(|&v| v >= 0)
            .map(|v| v as u32);
        let cur_lv_key = snap.level.unwrap_or(0);
        let (cached_k_npc_va, cached_k_item_list_va) = {
            let g = self.chain_cache.lock().unwrap();
            (
                g.as_ref().and_then(|c| c.k_npc_va),
                g.as_ref().and_then(|c| c.k_item_list_va),
            )
        };
        if !learned_skills.is_empty() {
            snap.learned_skills = learned_skills;
        }
        if let Some(npc_va) = cached_k_npc_va.filter(|_| {
            snap.learned_skills.is_empty() || snap.right_skill_id.is_none()
        }) {
            let cached_sk = {
                let g = self.skills_cache.lock().unwrap();
                if let Some(ts) = g.refreshed_at {
                    let ttl = if g.right_id.is_none() {
                        Duration::from_millis(300)
                    } else {
                        Duration::from_secs(3)
                    };
                    if g.level_key == cur_lv_key && ts.elapsed() < ttl {
                        Some((g.skills.clone(), g.left_id, g.right_id))
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some((skills, left_s, right_s)) = cached_sk {
                snap.learned_skills = skills;
                snap.left_skill_id = left_s;
                snap.right_skill_id = right_s;
            } else {
                let mut sreqs = vec![(npc_va + crate::readers::skills::SKILL_LIST_OFFSET + 0x40, 63 * 0x0C)];
                if let Some(il_va) = cached_k_item_list_va {
                    if let Some(player_va) = il_va.checked_sub(0x190) {
                        sreqs.push((player_va + 0x4310, 16));
                    }
                }
                if let Ok(sbatch) = self
                    .mem_client
                    .read_memory_batch(&self.adb_serial, self.pid, &sreqs)
                    .await
                {
                    let skills = sbatch
                        .first()
                        .and_then(|b| b.as_deref())
                        .map(Self::decode_learned_skills)
                        .unwrap_or_default();
                    let (left_s, right_s) = sbatch
                        .get(1)
                        .and_then(|b| b.as_deref())
                        .map(crate::readers::skills::parse_active_bindings)
                        .unwrap_or((None, None));
                    *self.skills_cache.lock().unwrap() = CachedSkillsState {
                        refreshed_at: Some(Instant::now()),
                        level_key: cur_lv_key,
                        skills: skills.clone(),
                        left_id: left_s,
                        right_id: right_s,
                    };
                    snap.learned_skills = skills;
                    snap.left_skill_id = left_s;
                    snap.right_skill_id = right_s;
                }
            }
        }

        snap.ui_storebox_open = chain_values
            .get("ui_storebox_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        snap.ui_shop_open = chain_values
            .get("ui_shop_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        snap.is_map_overlay_open = chain_values
            .get("ui_map_overlay_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        snap.is_bag_open = chain_values
            .get("ui_bag_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        snap.skill_wheel_open = chain_values
            .get("ui_skill_wheel_visible")
            .and_then(PointerValue::as_bool);

        // Cached KItemList + 0x2D0 inventory/equip scan (SPEC_10/SPEC_19 <= 130ms median / <= 220ms p95 SLA:
        // Stack quantities need a fresh receipt during combat even when item count is unchanged.
        let active_item_count = chain_values
            .get("player_item_count")
            .and_then(PointerValue::as_u32);
        if let Some(active_item_count) = active_item_count {
            let bag_ttl = crate::readers::inventory::bag_refresh_interval(&snap);
            let cached_bag = {
                let g = self.bag_items_cache.lock().unwrap();
                if let Some(ts) = g.0 {
                    if g.1 == active_item_count && g.2 == snap.map_id && g.3 == snap.role_name
                        && ts.elapsed() < bag_ttl {
                        Some((g.4.clone(), g.5))
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some((items, observed_at)) = cached_bag {
                snap.bag_items = items;
                snap.inventory_observed_at_ms = Some(observed_at);
            } else if let (Some(k_il_va), Some(PointerValue::Ptr32(item_pool_va))) =
                (cached_k_item_list_va, chain_values.get("item_pool_ptr"))
            {
                let ip_va = u64::from(*item_pool_va);
                if is_valid_userspace_addr(ip_va) {
                    if let Some(scanned) = self.scan_bag_items_from_kitemlist(k_il_va, ip_va).await {
                        *self.bag_items_cache.lock().unwrap() =
                            (Some(Instant::now()), active_item_count, snap.map_id, snap.role_name.clone(), scanned.clone(), snap.captured_at_ms);
                        snap.bag_items = scanned;
                        snap.inventory_observed_at_ms = Some(snap.captured_at_ms);
                    } else {
                        *self.bag_items_cache.lock().unwrap() = BagScanCache::default();
                    }
                }
            }
            let bag_only_count = snap.bag_items.iter().filter(|it| it.place == 2).count();
            let used = bag_only_count.min(u16::MAX as usize) as u16;
            if snap.inventory_observed_at_ms.is_some() {
                snap.bag_used = Some(used);
                snap.bag_capacity = Some(90);
                snap.free_bag_slots = Some(90u16.saturating_sub(used));
            }
            snap.durability_min_pct = snap
                .bag_items
                .iter()
                .filter(|it| it.place == 1 && it.max_count > 1)
                .map(|it| ((u64::from(it.count) * 100) / u64::from(it.max_count)).min(100) as u8)
                .min();
        }

        // On-demand NpcPool (`m_Kind == 5`) scan during party/friend quest (KTask[1] == 15)
        // OR active combat missions on non-capital maps (SPEC_15 Anti-KS crowd avoidance),
        // with 6s cache so steady-state telemetry read latency remains <= 100ms.
        let has_active_combat_mission_for_players = snap
            .active_missions
            .iter()
            .any(|m| m.progress_target > 1 && m.progress_current < m.progress_target)
            && !matches!(
                snap.map_id,
                Some(100 | 150 | 200 | 300 | 350 | 400 | 500 | 501)
            );
        let need_social_scan = (snap.ktask_vars.get(&1).copied() == Some(15)
            && snap.team_member_count < 2)
            || has_active_combat_mission_for_players;
        if need_social_scan {
            let cached_players = {
                let guard = self.nearby_players_cache.lock().unwrap();
                if let Some(ts) = guard.0 {
                    if ts.elapsed() < Duration::from_secs(12) {
                        Some(guard.1.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(list) = cached_players {
                snap.nearby_players = list;
            } else if let Some(PointerValue::Ptr32(tbl_va)) = chain_values.get("npc_pool_table_ptr")
            {
                let va = u64::from(*tbl_va);
                if is_valid_userspace_addr(va) {
                    let scanned = self.scan_nearby_players_from_npc_pool(va).await;
                    *self.nearby_players_cache.lock().unwrap() =
                        (Some(Instant::now()), scanned.clone());
                    snap.nearby_players = scanned;
                }
            }
        }
        snap.sect_id = chain_values
            .get("player_sect_id")
            .and_then(PointerValue::as_u32)
            .filter(|&id| id > 0);
        snap.branch_id = chain_values
            .get("player_branch_id")
            .and_then(PointerValue::as_u32)
            .filter(|&id| id > 0);
        if let Some(faction_raw) = chain_values
            .get("player_faction_side")
            .and_then(PointerValue::as_u32)
        {
            snap.faction_side = match faction_raw {
                1 => Some("tong".to_string()),
                2 => Some("lieu".to_string()),
                _ => None,
            };
        }

        if snap.ui_shop_open {
            if let (Some(PointerValue::Ptr32(shop_va)), Some(PointerValue::Ptr32(core_va))) = (
                chain_values.get("ui_shop_self_ptr"),
                chain_values.get("core_shell_ptr"),
            ) {
                let shop = u64::from(*shop_va);
                let core = u64::from(*core_va);
                let k_player_va = cached_k_item_list_va.and_then(|v| v.checked_sub(0x190));
                if is_valid_userspace_addr(shop) && is_valid_userspace_addr(core) {
                    let cached_shop = {
                        let g = self.shop_items_cache.lock().unwrap();
                        if let Some(ts) = g.0 {
                            if g.1 == shop && !g.2.is_empty() && ts.elapsed() < Duration::from_secs(4)
                            {
                                Some(g.2.clone())
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    };
                    if let Some(items) = cached_shop {
                        snap.shop_items = items;
                    } else {
                        let scanned = self
                            .scan_shop_items_from_kuishop(shop, core, k_player_va)
                            .await;
                        if !scanned.is_empty() {
                            *self.shop_items_cache.lock().unwrap() =
                                (Some(Instant::now()), shop, scanned.clone());
                        }
                        snap.shop_items = scanned;
                    }
                }
            }
        }

        // Derive canonical active_dialog_id from verified JX2 UI singletons (or fallback chain)
        let talk_vis = chain_values
            .get("dialog_talk_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let msgsel_count = Self::msgsel_dialog_ready(&chain_values);
        let info_vis = chain_values
            .get("dialog_info_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        snap.active_dialog_id = if snap.is_dead || snap.is_revive_modal_open {
            // Death/revive owns the UI. Never expose stale MsgSel options to the
            // task engine, which would otherwise issue a blind dialog selection.
            snap.dialog_text = None;
            snap.dialog_options.clear();
            None
        } else if talk_vis {
            let talk_txt = chain_values
                .get("dialog_talk_text")
                .and_then(PointerValue::as_text);
            snap.dialog_text = talk_txt.map(String::from);
            let page_bucket = talk_txt
                .map(|s| {
                    let mut h: u32 = 2166136261;
                    for b in s.as_bytes() {
                        h ^= u32::from(*b);
                        h = h.wrapping_mul(16777619);
                    }
                    h % 90
                })
                .unwrap_or(0);
            Some(DIALOG_ID_TALK_ADVANCE + page_bucket)
        } else if let Some(opts) = msgsel_count {
            snap.msgsel_identity = chain_values.get("dialog_msgsel_identity")
                .and_then(PointerValue::as_text).and_then(|s| serde_json::from_str(s).ok());
            snap.dialog_text = chain_values
                .get("dialog_msgsel_text")
                .and_then(PointerValue::as_text)
                .map(String::from);
            for idx in 0..9 {
                let key = format!("dialog_msgsel_opt{idx}");
                if let Some(opt_txt) = chain_values.get(&key).and_then(PointerValue::as_text) {
                    if !opt_txt.is_empty() {
                        snap.dialog_options.push(opt_txt.to_string());
                    }
                }
            }
            Some(DIALOG_ID_MSGSEL_BASE + opts)
        } else if info_vis {
            snap.dialog_text = chain_values
                .get("dialog_info_text")
                .and_then(PointerValue::as_text)
                .map(String::from);
            Some(DIALOG_ID_INFO_CONFIRM)
        } else {
            chain_values
                .get("active_dialog_id")
                .and_then(PointerValue::as_u32)
                .filter(|&id| id > 0)
        };

        // Collect all active missions from UI tracker slot 0 (`KUiNewTaskInfos+0x0DC8`)
        snap.has_pending_party_invite = None;
        snap.map_name = snap.map_id.and_then(atfarm_contracts::game_state::kht2_map_name);
        // AND Core-RAM active quest slots (`KTask[2968..=2975]`).
        let mut active_ids_ordered: Vec<u32> = Vec::new();
        let primary_mission_id = chain_values
            .get("active_mission_id")
            .and_then(PointerValue::as_u32)
            .filter(|&id| id > 0);
        if let Some(mid) = primary_mission_id {
            active_ids_ordered.push(mid);
        }
        if let Some(ref roots) = roots {
        let map_id = snap.map_id;
        let own_position = snap.pos_x.zip(snap.pos_y);
        let (sources, team, trade, dialogs, city_players, terrain, ()) = tokio::join!(
            crate::readers::tasks::read(&reader, roots),
            crate::readers::team::read(&reader, roots),
            crate::readers::trade::read(&reader, roots),
            async { match map_id { Some(map) => crate::readers::npcs::read_dialogs(&reader, roots, map).await, None => None } },
            async { match map_id.zip(own_position) {
                Some((map, position)) if matches!(map, 100 | 150 | 200 | 300 | 350 | 400 | 500 | 501) =>
                    crate::readers::npcs::read_city_players(&reader, roots, map, position).await,
                _ => None,
            } },
            async { let mut cache = self.terrain_cache.lock().await; crate::readers::terrain::read(&reader, roots, &mut cache).await },
            crate::readers::inventory::read_balances(&reader, roots, &mut snap),
        );
        snap.task_sources = sources.unwrap_or_default();
        snap.team = team;
        snap.trade = trade;
        snap.entities_read_ok = Some(dialogs.is_some());
        snap.nearby_npcs = dialogs.unwrap_or_default();
        if map_id.is_some_and(|map| matches!(map, 100 | 150 | 200 | 300 | 350 | 400 | 500 | 501)) {
            snap.nearby_players = city_players.unwrap_or_default();
        }
        snap.terrain = terrain;
        snap.terrain_regions_loaded = snap.terrain.as_ref().map(|terrain| terrain.regions.len());
        snap.in_party = snap.team.as_ref().map(|team| team.in_team);
        snap.party_telemetry_known = snap.team.is_some();
        snap.is_in_team = snap.in_party.unwrap_or(false);
        snap.party_member_count = snap.team.as_ref().and_then(|team| team.member_count);
        snap.team_member_count = snap.party_member_count.unwrap_or(0);
        snap.is_party_leader = snap.team.as_ref().and_then(|team| team.captain_dw_id.zip(snap.self_npc_id).map(|(captain, own)| captain == own));
        snap.is_team_captain = snap.is_party_leader.unwrap_or(false);
        // A task acceptance can change identity before the packed counter is
        // initialized. Read both in one guarded frame, after task-source reads.
        // Never reuse a previous mission's count through a map/quest transition.
        for _ in 0..2 {
            let requests = [
                (roots.self_npc + 0x0C, 4),
                (roots.core + 0x202584 + 2968*4, 8*4),
                (roots.core + 0x202584 + 3288*4, 4),
                (roots.self_npc + 0x0C, 4),
            ];
            if let Ok(frame) = reader.batch(&requests).await {
                if frame.first().and_then(|b| b.as_ref()) == frame.get(3).and_then(|b| b.as_ref())
                    && frame.first().and_then(|b| b.as_ref()).is_some_and(|b|
                        b.len() == 4 && Some(u32::from_le_bytes([b[0],b[1],b[2],b[3]])) == snap.map_id) {
                    if let (Some(Some(ids)), Some(Some(counter))) = (frame.get(1),frame.get(2)) {
                        decode_ktask_span_into(ids,2968,&mut snap.ktask_vars);
                        decode_ktask_span_into(counter,3288,&mut snap.ktask_vars);
                        break;
                    }
                }
            }
        }
        }
        for task in &snap.task_sources {
            if task.task_id > 0 && !active_ids_ordered.contains(&(task.task_id as u32)) {
                active_ids_ordered.push(task.task_id as u32);
            }
        }
        for slot_var in 2968u32..=2975u32 {
            if let Some(&val) = snap.ktask_vars.get(&slot_var) {
                if val > 0 {
                    let mid = val as u32;
                    if !active_ids_ordered.contains(&mid) {
                        active_ids_ordered.push(mid);
                    }
                }
            }
        }

        let _step_id_default = chain_values
            .get("active_mission_step")
            .and_then(PointerValue::as_u32)
            .unwrap_or(0);
        let _ui_progress = chain_values
            .get("active_mission_progress")
            .and_then(PointerValue::as_u32)
            .unwrap_or(0);
        let _ui_target = chain_values
            .get("active_mission_target")
            .and_then(PointerValue::as_u32)
            .unwrap_or(1);
        let hyperlink_primary = chain_values
            .get("active_mission_hyperlink")
            .and_then(PointerValue::as_text)
            .map(String::from);
        let event_id = snap
            .ktask_vars
            .get(&2951)
            .copied()
            .filter(|&value| value > 0)
            .map(|value| value as u32);
        let rabbit_tails_in_bag: u32 = snap
            .bag_items
            .iter()
            .filter(|it| {
                it.place == 2
                    && atfarm_task_engine::missions::kht2::common::npc_quiz_solver::normalize_quiz_text(&it.name)
                        .contains("đuôi thỏ")
            })
            .map(|it| it.count.max(1))
            .sum();

        for mission_id in &active_ids_ordered {
            let is_sumon = (1599..=1736).contains(mission_id);
            let (progress_current, progress_target) = if *mission_id == 1827 {
                (rabbit_tails_in_bag.min(10), 10)
            } else if let Some(progress) = atfarm_task_engine::data_kb::progress::mission_progress(&snap,*mission_id) {
                progress
            } else if is_sumon
                || atfarm_task_engine::data_kb::main_workflows::WorkflowCatalog::global()
                    .find(*mission_id).is_some()
            {
                // Preserve pending identity separately until the packed counter
                // or its matching KillerCondition is available.
                snap.pending_mission_progress.push(*mission_id);
                continue;
            } else {
                (0, 1)
            };
            let hyperlink_payload = if Some(*mission_id) == primary_mission_id {
                hyperlink_primary.clone()
            } else {
                None
            };
            snap.active_missions.push(ActiveMission {
                mission_id: *mission_id,
                step_id: if (576..=600).contains(mission_id) { chain_values.get("active_mission_step").and_then(PointerValue::as_u32) } else { None },
                progress_current,
                progress_target,
                hyperlink_payload,
            });
        }

        snap.target_monster_name =
            select_primary_target_monster_name(&snap.active_missions, snap.map_id, event_id);
        if snap.target_monster_name.is_none() {
        if let Some(entry) = snap.map_id.and_then(|map| snap.active_missions.iter()
            .find_map(|m| atfarm_task_engine::missions::kht2::common::quest_monster_learner::lookup_verified_quest_monster(m.mission_id, map))) {
            snap.target_monster_name = Some(entry.verified_monster_name);
        }
        }

        self.last_dialog_active
            .store(snap.active_dialog_id.is_some(), Ordering::Relaxed);

        // Fresh hunting-field & sect-map monster scan (0 stale cache delay, `SPEC_11` / `SPEC_14`)
        // & cached ground drop scan (`<= 150ms` median SLA)
        if snap.level.map(|lv| lv > 0).unwrap_or(false)
            || snap.map_id.map(|m| m > 0).unwrap_or(false)
        {
            // SPEC_14 / SPEC_18: Khi đang mở hộp thoại NPC (`active_dialog_id.is_some()`), bỏ qua quét bãi quái/đồ rơi
            // để giữ tổng độ trễ đọc hộp thoại tươi `<= 120 ms`. Ngay khi đóng thoại sẽ quét lại bình thường.
            let in_capital_city = matches!(
                snap.map_id,
                Some(100 | 150 | 200 | 300 | 350 | 400 | 500 | 501)
            );
            let skip_field_scan =
                snap.active_dialog_id.is_some() || (in_capital_city && self.pinned_combat_npc_id.lock().unwrap().is_none());
            if skip_field_scan {
                snap.nearby_monsters = Vec::new();
            } else if let Some(PointerValue::Ptr32(tbl_va)) = chain_values.get("npc_pool_table_ptr")
            {
                let va = u64::from(*tbl_va);
                let pool_cap = chain_values
                    .get("npc_pool_cap")
                    .and_then(PointerValue::as_u32)
                    .unwrap_or(256);
                if is_valid_userspace_addr(va) {
                    let scanned = self
                        .scan_nearby_monsters_from_npc_pool(va, pool_cap, snap.map_id.unwrap_or(0), snap.pos_x.zip(snap.pos_y))
                        .await;
                    *self.nearby_monsters_cache.lock().unwrap() =
                        (Some(Instant::now()), scanned.clone());
                    snap.nearby_monsters = scanned;
                    snap.entities_read_ok = Some(self.npc_pool_read_ok.load(Ordering::Relaxed));
                    snap.nearby_players = self.nearby_players_cache.lock().unwrap().1.clone();
                }
            }

            // B7: publish combat positions, HP and bindings from one guarded
            // transaction after discovery. Client context is not target identity.
            if let Some(ref roots) = roots {
                let candidates: Vec<_> = snap.nearby_monsters.iter()
                    .map(|mob| (mob.npc_id,mob.npc_index)).collect();
                let cached = self.combat_skills_cache.lock().unwrap().clone();
                if let Some(frame) = crate::readers::skills::read_frame(&reader,roots,&candidates,&cached).await {
                    if snap.map_id != Some(frame.map_id) {
                        return Err("IntegrityError: map changed during combat snapshot".into());
                    }
                    frame.reconcile_monsters(&mut snap.nearby_monsters);
                    snap.position_mps = Some(frame.player_mps);
                    snap.pos_x = Some(frame.player_mps.map_cell().x_map);
                    snap.pos_y = Some(frame.player_mps.map_cell().y_map);
                    snap.left_skill_id = frame.left_skill;
                    snap.right_skill_id = frame.right_skill;
                    snap.learned_skills = frame.learned;
                    snap.is_moving = frame.ram.doing == Some(1);
                    snap.is_meditating = frame.ram.doing == Some(13);
                    snap.client_context_target = Some(frame.context);
                    self.npc_pool_scan_cache.lock().unwrap().known_monsters.retain(|_, mob|
                        !candidates.contains(&(mob.npc_id, mob.slot_idx))
                            || frame.ram.targets.iter().any(|target|
                                target.dw_id == mob.npc_id && target.npc_index == mob.slot_idx));
                    *self.combat_skills_cache.lock().unwrap() = frame.ram.skills.clone();
                    snap.combat_ram = Some(frame.ram);
                } else {
                    snap.entities_read_ok = Some(false);
                    snap.combat_ram = Some(Default::default());
                }
                let state = match snap.combat_ram.as_ref() {
                    Some(ram) if ram.doing.is_some_and(|d| d==5 || d==6) || snap.is_mounted => "cast_blocked",
                    _ if atfarm_task_engine::missions::kht2::common::combat_readiness::normal_attack(&snap)
                        .is_none_or(|id| snap.right_skill_id!=Some(id)) => "cast_blocked",
                    Some(ram) if ram.target_id.and_then(|id|
                        atfarm_task_engine::missions::kht2::common::combat_readiness::out_of_range(&snap,id))
                        == Some(true) => "out_of_range",
                    Some(ram) if matches!(ram.doing,Some(7 | 8)) => "attack_in_progress",
                    _ => "target_locked_only",
                };
                if let Some(ram) = snap.combat_ram.as_mut() {ram.cast_state=Some(state.into());}
            }
            let pinned_id = *self.pinned_combat_npc_id.lock().unwrap();
            snap.locked_target_npc_id = pinned_id;
            let combat_target_pinned = pinned_id.is_some();
            let cur_progress_sum: u32 = snap
                .active_missions
                .iter()
                .filter(|m| m.progress_target > 1)
                .map(|m| m.progress_current)
                .sum();
            let prev_progress_sum = self
                .last_combat_progress_sum
                .swap(cur_progress_sum, Ordering::Relaxed);
            let pinned_just_died = pinned_id.is_some_and(|pid_npc| {
                snap.nearby_monsters
                    .iter()
                    .find(|m| m.npc_id == pid_npc)
                    .map(|m| m.hp <= 0)
                    .unwrap_or(true)
            });
            let kill_just_happened =
                (prev_progress_sum > 0 && cur_progress_sum > prev_progress_sum) || pinned_just_died;
            let kobj_tick = self.kobj_tick_counter.fetch_add(1, Ordering::Relaxed);
            if skip_field_scan {
                snap.ground_items = Vec::new();
            } else {
                let cached_ground = if kill_just_happened {
                    // SPEC_23: Mục tiêu vừa chết hoặc tiến độ săn tăng -> bắt buộc quét tươi KObjSet ngay!
                    *self.ground_items_cache.lock().unwrap() = (None, Vec::new());
                    None
                } else {
                    let g = self.ground_items_cache.lock().unwrap();
                    if let Some(ts) = g.0 {
                        let ttl = if combat_target_pinned {
                            Duration::from_millis(1200)
                        } else if !g.1.is_empty() {
                            Duration::from_millis(450)
                        } else {
                            Duration::from_millis(650)
                        };
                        if ts.elapsed() < ttl {
                            Some(g.1.clone())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some(items) = cached_ground {
                    snap.ground_items = items;
                } else if combat_target_pinned && !kill_just_happened && !kobj_tick.is_multiple_of(2) {
                    // SPEC_23: Khi đang dồn đòn vào mục tiêu sống, vẫn làm tươi KObjSet mỗi 2 nhịp
                    // để nhặt đồ ngay sau khi hạ quái mà vẫn giữ median <= 130 ms.
                    snap.ground_items = self.ground_items_cache.lock().unwrap().1.clone();
                } else if let (
                    Some(PointerValue::Ptr32(obj_set_va)),
                    Some(PointerValue::Ptr32(sw_arr_va)),
                ) = (
                    chain_values.get("kobj_set_ptr"),
                    chain_values.get("ksubworld_set_ptr"),
                ) {
                    let obj_va = u64::from(*obj_set_va);
                    let sw_va = u64::from(*sw_arr_va);
                    if is_valid_userspace_addr(obj_va) && is_valid_userspace_addr(sw_va) {
                        let scanned = self
                            .scan_ground_objs_from_kobjset(obj_va, sw_va, snap.map_id.unwrap_or(0))
                            .await;
                        *self.ground_items_cache.lock().unwrap() =
                            (Some(Instant::now()), scanned.clone());
                        snap.ground_items = scanned;
                    }
                }
            }
        }

        // Derive ScreenState deterministically from verified screen/player RAM chains
        let disconnected_vis = chain_values
            .get("screen_disconnected_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let login_vis = chain_values
            .get("screen_login_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let server_vis = chain_values
            .get("screen_sel_server_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let role_vis = chain_values
            .get("screen_sel_role_visible")
            .and_then(PointerValue::as_bool)
            .unwrap_or(false);
        let has_ingame_player = snap.level.map(|lv| lv > 0).unwrap_or(false)
            || snap.map_id.map(|m| m > 0).unwrap_or(false)
            || snap.hp_max.map(|h| h > 0).unwrap_or(false);

        snap.screen = if !integrity_ok {
            if self.started_at.elapsed() >= self.unknown_after {
                ScreenState::Unknown {
                    signature: format!("pid:{}:base:0x{:x}", self.pid, self.lib_base_va),
                }
            } else {
                ScreenState::Splash
            }
        } else if disconnected_vis {
            ScreenState::DisconnectedModal
        } else if has_ingame_player {
            ScreenState::InGame
        } else if role_vis {
            ScreenState::SelectRole
        } else if server_vis {
            ScreenState::SelectServer
        } else if login_vis {
            ScreenState::Login
        } else {
            ScreenState::Splash
        };

        if snap.screen == ScreenState::InGame && snap.integrity_ok {
            let active_set: HashSet<u32> = snap
                .active_missions
                .iter()
                .map(|m| m.mission_id)
                .chain(snap.pending_mission_progress.iter().copied())
                .collect();
            snap.completed_mission_ids = self
                .mission_tracker
                .lock()
                .unwrap()
                .observe_in_game(&active_set);
        }

        if let Some(roots) = roots {
            if snap.screen == ScreenState::InGame {
                let mut history = self.quest_history.lock().await;
                let identity = (roots.player, snap.self_npc_id, snap.role_name.clone());
                if history.identity.as_ref() != Some(&identity) {
                    *history = QuestHistoryCache {
                        identity: Some(identity), session: uuid::Uuid::new_v4().to_string(),
                        ..Default::default()
                    };
                }
                if history.read_at.is_none_or(|at| at.elapsed() >= Duration::from_secs(1)) {
                    let result = crate::readers::quest_history::read(
                        &reader, &history.session, snap.captured_at_ms).await;
                    history.read_at = Some(Instant::now());
                    match result {
                        Ok(observations) => {
                            history.observations = observations;
                            history.captured_at_ms = Some(snap.captured_at_ms);
                            history.error = None;
                        }
                        Err(error) => {
                            history.observations.clear();
                            history.captured_at_ms = None;
                            history.error = Some(error);
                        }
                    }
                }
                snap.quest_progress_observations = history.observations.clone();
                snap.quest_history_read_at_ms = history.captured_at_ms;
                snap.quest_history_read_error = history.error.clone();
            } else {
                *self.quest_history.lock().await = QuestHistoryCache::default();
            }
            if !roots.unchanged(&reader).await {
                *self.roots_cache.lock().unwrap() = None;
                *self.chain_cache.lock().unwrap() = None;
                return Err("IntegrityError: core roots changed during snapshot".into());
            }
            if snap.screen == ScreenState::InGame {
                let map = reader.read(roots.self_npc+0x0C,4).await
                    .and_then(|b| (b.len()==4).then(|| u32::from_le_bytes([b[0],b[1],b[2],b[3]])));
                if map != snap.map_id {
                    return Err("MapTransition: map identity changed during snapshot; reread required".into());
                }
            }
        } else if snap.screen == ScreenState::InGame {
            return Err("IntegrityError: invalid core roots/capacity in game".into());
        }
        snap.read_latency_ms = t0.elapsed().as_millis() as u64;
        snap.sumon = Some(atfarm_task_engine::goals::sumon::workflow::telemetry(&snap));
        snap.main_quest = atfarm_task_engine::goals::main_quest::execution::observe(&snap);
        self.objective_tracker.lock().unwrap().observe(&mut snap);
        snap.navigation = atfarm_task_engine::missions::kht2::common::world_navigator::navigation_telemetry(&snap);
        Ok(snap)
    }
}

/// Deterministic snapshot replay provider for offline unit/integration tests (`U15`, `U16`, `U18`).
pub struct MockReplayStateProvider {
    queue: Mutex<VecDeque<Result<WorldSnapshot, String>>>,
    sticky_last: Mutex<Option<Result<WorldSnapshot, String>>>,
    delay: Duration,
}

impl MockReplayStateProvider {
    pub fn new(steps: Vec<Result<WorldSnapshot, String>>) -> Self {
        Self {
            queue: Mutex::new(steps.into()),
            sticky_last: Mutex::new(None),
            delay: Duration::ZERO,
        }
    }

    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn from_screens(pid: u32, lib_base_va: u64, screens: Vec<ScreenState>) -> Self {
        let steps = screens
            .into_iter()
            .map(|screen| {
                let mut snap = WorldSnapshot::empty(pid, lib_base_va, true, current_epoch_ms());
                snap.integrity_ok = true;
                snap.read_latency_ms = 12;
                snap.screen = screen.clone();
                if screen == ScreenState::InGame {
                    snap.role_name = Some("VoDang01".to_string());
                    snap.level = Some(12);
                    snap.hp = Some(480);
                    snap.hp_max = Some(500);
                    snap.mp = Some(240);
                    snap.mp_max = Some(300);
                    snap.map_id = Some(101);
                }
                Ok(snap)
            })
            .collect();
        Self::new(steps)
    }
}

#[async_trait]
impl GameStateProvider for MockReplayStateProvider {
    async fn read_snapshot(&self) -> Result<WorldSnapshot, String> {
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        let next = {
            let mut q = self.queue.lock().unwrap();
            q.pop_front()
        };
        if let Some(item) = next {
            *self.sticky_last.lock().unwrap() = Some(item.clone());
            item
        } else {
            self.sticky_last
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| Err("MockReplayStateProvider hết dữ liệu".to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn unmapped_pk_values_are_unknown_not_invented_peace() {
        assert_eq!(verified_pk_mode(0), Some(atfarm_contracts::PkMode::LuyenCong));
        assert_eq!(verified_pk_mode(1), Some(atfarm_contracts::PkMode::Fight));
        assert_eq!(verified_pk_mode(2), Some(atfarm_contracts::PkMode::Slaughter));
        for raw in [3, 4, 255, u32::MAX] { assert_eq!(verified_pk_mode(raw), None); }
    }

    struct InMemoryProcessClient {
        mem: HashMap<u64, Vec<u8>>,
    }

    impl InMemoryProcessClient {
        fn new() -> Self {
            Self {
                mem: HashMap::new(),
            }
        }

        fn write_bytes(&mut self, addr: u64, bytes: &[u8]) {
            for (i, &b) in bytes.iter().enumerate() {
                self.mem.insert(addr + i as u64, vec![b]);
            }
        }
    }

    #[async_trait]
    impl ProcessMemoryClient for InMemoryProcessClient {
        async fn pidof(&self, _serial: &str, _package: &str) -> Result<Option<u32>, String> {
            Ok(Some(1000))
        }
        async fn start_activity(
            &self,
            _serial: &str,
            _package: &str,
            _activity: &str,
        ) -> Result<(), String> {
            Ok(())
        }
        async fn read_proc_maps(&self, _serial: &str, _pid: u32) -> Result<String, String> {
            Ok(String::new())
        }
        async fn sha256_file_cached(
            &self,
            _device_id: &str,
            _serial: &str,
            _lib_path: &str,
        ) -> Result<String, String> {
            Ok("0".repeat(64))
        }
        async fn read_memory_batch(
            &self,
            _serial: &str,
            _pid: u32,
            requests: &[(u64, usize)],
        ) -> Result<Vec<Option<Vec<u8>>>, MemoryReadError> {
            let mut out = Vec::with_capacity(requests.len());
            for &(addr, len) in requests {
                let mut buf = Vec::with_capacity(len);
                let mut ok = true;
                for i in 0..len {
                    if let Some(b) = self.mem.get(&(addr + i as u64)).and_then(|v| v.first()) {
                        buf.push(*b);
                    } else {
                        ok = false;
                        break;
                    }
                }
                out.push(if ok { Some(buf) } else { None });
            }
            Ok(out)
        }
    }

    #[tokio::test]
    async fn u29_resolve_pointer_chain_32bit_fail_closed_and_multilevel() {
        let base_va: u64 = 0xC000_0000;
        let mut client = InMemoryProcessClient::new();

        // Multi-level pointer chain: [base + 0x1000] -> 0xB100_0000 -> [+0x20] -> 0xB200_0000 -> [+0x14] = u32(10)
        client.write_bytes(base_va + 0x1000, &0xB100_0000u32.to_le_bytes());
        client.write_bytes(0xB100_0020, &0xB200_0000u32.to_le_bytes());
        client.write_bytes(0xB200_0014, &10u32.to_le_bytes());
        client.write_bytes(0xB200_0040, b"VoDangNewbie\0\0\0\0");

        // Null pointer mid-chain: [base + 0x2000] -> 0x0000_0000
        client.write_bytes(base_va + 0x2000, &0u32.to_le_bytes());

        // Out-of-bounds low pointer (< USER_SPACE_MIN): [base + 0x3000] -> 0x0000_0040
        client.write_bytes(base_va + 0x3000, &0x40u32.to_le_bytes());

        // 1. Valid multi-level u32 chain
        let valid_spec = PointerChainSpec::new(
            0x1000,
            vec![0x20, 0x14],
            PointerValueType::U32,
            true,
            Some("test".to_string()),
        );
        let lv = resolve_pointer_chain(&client, "emu", 1000, base_va, &valid_spec)
            .await
            .unwrap();
        assert_eq!(lv, Some(PointerValue::U32(10)));

        // 2. Valid UTF-8 zstr chain
        let name_spec = PointerChainSpec::new(
            0x1000,
            vec![0x20, 0x40],
            PointerValueType::Utf8Zstr64,
            true,
            None,
        );
        let mut padded = [0u8; 64];
        padded[..12].copy_from_slice(b"VoDangNewbie");
        client.write_bytes(0xB200_0040, &padded);
        let name = resolve_pointer_chain(&client, "emu", 1000, base_va, &name_spec)
            .await
            .unwrap();
        assert_eq!(name, Some(PointerValue::Text("VoDangNewbie".to_string())));

        // 3. Unverified chain MUST fail-closed with Ok(None)
        let unverified =
            PointerChainSpec::new(0x1000, vec![0x20, 0x14], PointerValueType::U32, false, None);
        assert_eq!(
            resolve_pointer_chain(&client, "emu", 1000, base_va, &unverified)
                .await
                .unwrap(),
            None
        );

        // 4. Null pointer mid-chain MUST return Ok(None) without panic
        let null_chain =
            PointerChainSpec::new(0x2000, vec![0x10], PointerValueType::U32, true, None);
        assert_eq!(
            resolve_pointer_chain(&client, "emu", 1000, base_va, &null_chain)
                .await
                .unwrap(),
            None
        );

        // 5. Out-of-bounds pointer MUST return Ok(None)
        let oob_chain =
            PointerChainSpec::new(0x3000, vec![0x04], PointerValueType::U32, true, None);
        assert_eq!(
            resolve_pointer_chain(&client, "emu", 1000, base_va, &oob_chain)
                .await
                .unwrap(),
            None
        );

        // 6. Batched resolution returns both valid chains and omits invalid/unverified ones
        let mut chains = BTreeMap::new();
        chains.insert("player_level".to_string(), valid_spec);
        chains.insert("player_name".to_string(), name_spec);
        chains.insert("unverified".to_string(), unverified);
        chains.insert("null_mid".to_string(), null_chain);
        let resolved = resolve_pointer_chains_batched(&client, "emu", 1000, base_va, &chains)
            .await
            .unwrap();
        assert_eq!(resolved.get("player_level"), Some(&PointerValue::U32(10)));
        assert_eq!(
            resolved.get("player_name"),
            Some(&PointerValue::Text("VoDangNewbie".to_string()))
        );
        assert!(!resolved.contains_key("unverified"));
        assert!(!resolved.contains_key("null_mid"));
    }

    #[tokio::test]
    async fn u184_msgsel_vector_reads_short_and_long_strings_and_rejects_bad_stride() {
        use crate::readers::{dialog::read_identity, RamReader};
        let address=0x100000u64;
        let vector=0x200000u32;
        let mut client=InMemoryProcessClient::new();
        let mut tail=vec![0;0x78];
        tail[0x28..0x2C].copy_from_slice(&vector.to_le_bytes());
        tail[0x2C..0x30].copy_from_slice(&(vector+24).to_le_bytes());
        tail[0x30..0x34].copy_from_slice(&(vector+24).to_le_bytes());
        client.write_bytes(address+0x33D0,&tail);
        let mut rows=vec![0;24];
        rows[0]=6;rows[1..4].copy_from_slice(b"Yes");
        rows[12]=1;rows[16..20].copy_from_slice(&12u32.to_le_bytes());
        rows[20..24].copy_from_slice(&0x300000u32.to_le_bytes());
        client.write_bytes(vector as u64,&rows);
        client.write_bytes(0x300000,b"Teleport now");
        let reader=RamReader::new(&client,"fixture",1,0x400000);
        let id=read_identity(&reader,address).await.unwrap();
        assert_eq!(id.option_hex,["596573","54656c65706f7274206e6f77"]);
        tail[0x2C..0x30].copy_from_slice(&(vector+23).to_le_bytes());
        client.write_bytes(address+0x33D0,&tail);
        let reader=RamReader::new(&client,"fixture",1,0x400000);
        assert!(read_identity(&reader,address).await.is_none());
    }

    #[tokio::test]
    async fn u65_msgsel_stale_count_and_options_are_not_a_live_dialog() {
        let msgsel_self_va = 0xB100_0000;
        let mut client = InMemoryProcessClient::new();
        let mut hdr = vec![0u8; 408];
        hdr[4..8].copy_from_slice(&3u32.to_le_bytes());
        let question_offset = 0x079C - 0x0708;
        let question = b"Chon phe van tieu";
        hdr[question_offset..question_offset + question.len()].copy_from_slice(question);
        client.write_bytes(msgsel_self_va + 0x0708, &hdr);

        let mut options = vec![0u8; 8 * 0x1BC];
        for (idx, text) in [
            "Phe bao ve tieu (chien dau 1)",
            "Phe cuop tieu (chien dau 2)",
            "Phe cuop tieu (chien dau 3)",
        ]
        .iter()
        .enumerate()
        {
            let offset = idx * 0x1BC;
            options[offset..offset + text.len()].copy_from_slice(text.as_bytes());
        }
        client.write_bytes(msgsel_self_va + 0x2088, &options);

        let provider = LiveMemoryStateProvider::new(
            "ld-1",
            "emulator-5556",
            "com.tepaylink.kiemhieptinh2mobile",
            1000,
            0xC000_0000,
            true,
            TelemetryManifest::default(),
            Arc::new(client),
        );
        let mut map = BTreeMap::new();
        map.insert(
            "dialog_msgsel_visible".to_string(),
            PointerValue::Bool(false),
        );

        assert!(
            !provider
                .read_msgsel_single_span(msgsel_self_va, &mut map)
                .await
        );
        assert!(!LiveMemoryStateProvider::msgsel_open_signal(&map));
        assert_eq!(LiveMemoryStateProvider::msgsel_dialog_ready(&map), None);
        assert_eq!(
            map.get("dialog_msgsel_opt2")
                .and_then(PointerValue::as_text),
            None,
            "B8: closed/unreadable lifecycle must not expose stale option content"
        );
    }

    #[test]
    fn u65_death_modal_accepts_hp_one_only_with_verified_death_style() {
        assert_eq!(
            LiveMemoryStateProvider::derive_death_state(Some(1), Some(1153), true, false),
            (true, true)
        );
        assert_eq!(
            LiveMemoryStateProvider::derive_death_state(Some(1), Some(1153), false, false),
            (false, false)
        );
        assert_eq!(
            LiveMemoryStateProvider::derive_death_state(Some(1), Some(0), true, false),
            (false, false)
        );
        assert_eq!(
            LiveMemoryStateProvider::derive_death_state(Some(0), Some(1153), true, true),
            (false, false)
        );
    }

    #[test]
    fn u65_msgsel_verified_visibility_keeps_dialog_live() {
        let mut map = BTreeMap::new();
        map.insert(
            "dialog_msgsel_visible".to_string(),
            PointerValue::Bool(true),
        );
        map.insert("dialog_msgsel_count".to_string(), PointerValue::U32(2));
        map.insert(
            "dialog_msgsel_opt0".to_string(),
            PointerValue::Text("A".to_string()),
        );
        map.insert(
            "dialog_msgsel_opt1".to_string(),
            PointerValue::Text("B".to_string()),
        );
        assert!(LiveMemoryStateProvider::msgsel_open_signal(&map));
        assert_eq!(LiveMemoryStateProvider::msgsel_dialog_ready(&map), Some(2));
    }

    #[test]
    fn u64_runtime_target_prefers_active_mission_catalog_over_stale_sumon_event() {
        assert_eq!(
            mission_target_monster_name(1827, Some(205), Some(6)).as_deref(),
            Some("Thỏ xám")
        );
        assert_eq!(
            mission_target_monster_name(1666, Some(202), Some(6)).as_deref(),
            Some("Thiết Giáp Trùng")
        );
        // SPEC_18 regression: Sư Môn #1713 (Độc Giáp Trùng trên Thúy Yên 404, spawn=null)
        // tuyệt đối không được rơi về KTask[2951]=6 (Thiết Giáp Trùng trên Map 202)!
        assert_eq!(
            mission_target_monster_name(1713, Some(404), Some(6)).as_deref(),
            Some("Độc Giáp Trùng")
        );
        assert_eq!(
            mission_target_monster_name(999_999, Some(202), Some(6)).as_deref(),
            Some("Thiết Giáp Trùng")
        );
        assert_eq!(mission_target_monster_name(999_999, Some(202), None), None);
    }

    #[test]
    fn u126_runtime_primary_target_prefers_sumon_over_life_skill_and_mount_bit() {
        let missions = vec![
            ActiveMission {
                mission_id: 756,
                step_id: Some(25),
                progress_current: 0,
                progress_target: 1,
                hyperlink_payload: None,
            },
            ActiveMission {
                mission_id: 1607,
                step_id: Some(25),
                progress_current: 18,
                progress_target: 30,
                hyperlink_payload: None,
            },
            ActiveMission {
                mission_id: 741,
                step_id: Some(25),
                progress_current: 0,
                progress_target: 1,
                hyperlink_payload: None,
            },
        ];
        let picked = select_primary_target_monster_name(&missions, Some(327), Some(6))
            .expect("Must resolve active Sư Môn #1607 target");
        assert!(
            picked.to_lowercase().contains("thiếu nữ ô mông bộ"),
            "Must prefer active Sư Môn #1607 over life-skill #756 (Lý Phong Thu), got {picked:?}"
        );
        // Bit 1 (0x0002) of KNpc+0x6F6C = is_mounted
        assert_ne!(0x0002u32 & 0x0002, 0);
        assert_eq!(0x2800u32 & 0x0002, 0);
    }

    #[test]
    fn u88_tcvn3_decode_ma_hau_and_lv13_to_lv98_exp_threshold() {
        // Verified live raw hex bytes of "Mã Hầu" from LDPlayer-1 Nga My (303) NpcPool: 4db72048c775
        assert_eq!(
            decode_tcvn3_to_utf8(&[0x4D, 0xB7, 0x20, 0x48, 0xC7, 0x75]),
            "Mã Hầu"
        );
        // Full Vietnamese diacritic coverage (ã, ầ, ẫ, ẩ, ậ, ừ, ữ, ử, ự, ỳ, ỷ, ỹ, ý, ỵ)
        assert_eq!(
            decode_tcvn3_to_utf8(&[
                0xB7, 0xC7, 0xC8, 0xC9, 0xCB, 0xF5, 0xF6, 0xF7, 0xF9, 0xFA, 0xFB, 0xFC, 0xFD, 0xFE
            ]),
            "ãầẩẫậừửữựỳỷỹýỵ"
        );
        // Verified settings_c.pak:0x2f3096c6 EXP thresholds for Lv 13 -> Lv 14 (4000) and up to Lv 98
        assert_eq!(kht2_level_up_exp_threshold(12), Some(3_000));
        assert_eq!(kht2_level_up_exp_threshold(13), Some(4_000));
        assert_eq!(kht2_level_up_exp_threshold(14), Some(5_000));
        assert_eq!(kht2_level_up_exp_threshold(15), Some(6_000));
        assert_eq!(kht2_level_up_exp_threshold(50), Some(1_000_000));
        assert_eq!(kht2_level_up_exp_threshold(98), Some(2_000_000_000));
        assert_eq!(kht2_level_up_exp_threshold(99), None);
    }

    #[test]
    fn u106_runtime_tcvn3_decode_muoi_doc_exact_diacritics() {
        // TCVN3 bytes for "Muỗi độc": M(0x4D) u(0x75) ỗ(0xE7) i(0x69) ' '(0x20) đ(0xAE) ộ(0xE9) c(0x63)
        let raw_muoi_doc = [0x4D, 0x75, 0xE7, 0x69, 0x20, 0xAE, 0xE9, 0x63];
        assert_eq!(decode_tcvn3_to_utf8(&raw_muoi_doc), "Muỗi độc");
        // Uppercase "Muỗi Độc": Đ(0xA7)
        let raw_muoi_doc_cap = [0x4D, 0x75, 0xE7, 0x69, 0x20, 0xA7, 0xE9, 0x63];
        assert_eq!(decode_tcvn3_to_utf8(&raw_muoi_doc_cap), "Muỗi Độc");
        // With inline JX2 green color tag 0x02 0x00 0xFF 0x00 ... 0x03
        let raw_colored = [0x02, 0x00, 0xFF, 0x00, 0x4D, 0x75, 0xE7, 0x69, 0x20, 0xAE, 0xE9, 0x63, 0x03];
        assert_eq!(decode_tcvn3_to_utf8(&raw_colored), "Muỗi độc");
    }
}
