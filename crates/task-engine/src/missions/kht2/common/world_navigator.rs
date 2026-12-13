//! ============================================================================
//! MODULE NHIỆM VỤ : Bộ định tuyến & dịch chuyển liên bản đồ (`world_navigator`)
//! FILE            : crates/task-engine/src/missions/kht2/common/world_navigator.rs
//! MỐC CẤP ĐỘ      : Mọi cấp độ (Lv 1 .. Lv 73+)
//! MISSION IDS     : Dùng chung (Chính tuyến, Sư Môn, Nhiệm vụ phụ, Thủ khố, Chủ Tiệm)
//! RAM ANCHORS     : player_map_id, player_pos_x/y (`x_map = mps/256`, `y_map = mps/512`),
//!                   player_is_moving, active_dialog_id, KUiMsgSel, KItemList
//! ĐIỀU KIỆN VÀO   : Cần di chuyển tới NPC trên cùng bản đồ hoặc bản đồ khác
//! ĐIỀU KIỆN XONG  : Tới gần NPC (`dist <= 5`) và mở đối thoại qua `NativeInteractNearest` (`0x49`)
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-09] B5: A* cell 32 MPS, đích biên và occupancy; giữ tọa độ PAK
//!     chính xác tới dispatch, bỏ joystick sweep tại cổng và vá tọa độ theo map.
//!   - [2026-12-04] SPEC_06: Trích xuất trực tiếp từ `settings_c.pak` (`0x02af0242`, `0x9d01f884`),
//!     khớp lựa chọn Xa Phu / Sứ giả môn phái bằng UTF-8 (`0` click mù).
//!   - [2026-12-04] SPEC_09: Cổng `trap_portal` luôn dùng `NativeWalkTo`; joystick nudge không kích
//!     hoạt được trigger đổi bản đồ khi nhân vật đã đứng trong bán kính 6 ô của cổng.
//!   - [2026-12-13] Event gate never selects a PK faction; shared schedule blocks entry.
//!
//! ============================================================================

use crate::missions::kht2::common::npc_quiz_solver::normalize_quiz_text;
use crate::missions::kht2::common::universal_quest_resolver::is_capital_city_safe_map;
use crate::plugins::StepPlan;
use atfarm_contracts::{
    BagItemSnapshot, InstanceUtilityConfig, QuestAction, WorldSnapshot, DIALOG_ID_INFO_CONFIRM,
    DIALOG_ID_MSGSEL_BASE, DIALOG_ID_TALK_ADVANCE,
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// Ngưỡng cấp bắt đầu bị thu phí Xa phu (`Lv < 15` miễn phí, `Lv >= 15` tốn `300 đồng` / 3 bạc — `SPEC_18`).
pub const PAID_XAPHU_MIN_LEVEL: u32 = 15;
pub const PAID_XAPHU_COST_DONG: u32 = 300;
const XAPHU_CITY_CLICK_STALL_MS: u64 = 1_500;

#[derive(Deserialize)]
struct TravelCosts { schema_version: u32, xaphu: XaphuFare }
#[derive(Deserialize)]
struct XaphuFare { paid_min_level: u32, cost_cash: u32, currency: String }
fn xaphu_fare() -> &'static XaphuFare {
    static COSTS: OnceLock<TravelCosts> = OnceLock::new();
    &COSTS.get_or_init(|| {
        let data: TravelCosts = serde_json::from_str(include_str!("../../../../../../profiles/kht2/data/TRAVEL_COST_CATALOG.json")).expect("travel cost catalog");
        assert_eq!(data.schema_version, 1);
        assert_eq!(data.xaphu.currency, "cash_dong");
        assert!(data.xaphu.cost_cash > 0 && data.xaphu.paid_min_level > 0);
        data
    }).xaphu
}

/// Kiểm tra nhân vật có đủ tiền đi Xa phu hay không (`SPEC_18`):
/// - `level < 15` (tân thủ): luôn miễn phí (`true`).
/// - `level >= 15`: cần `gold >= 300 đồng` (`3 bạc`).
pub fn can_afford_xaphu(player_level: Option<u32>, player_gold: Option<u32>) -> bool {
    let fare = xaphu_fare();
    match player_level {
        Some(level) if level > 0 && level < fare.paid_min_level => true,
        Some(0) => false,
        Some(_) => player_gold.is_some_and(|g| g <= i32::MAX as u32 && g >= fare.cost_cash),
        None => false,
    }
}

/// `gold` is the legacy GetCash alias at P+0x1F8, never GoldCoin/premium.
pub fn cash_balance(snapshot: &WorldSnapshot) -> Option<u32> {
    match snapshot.cash {
        Some(cash) => u32::try_from(cash).ok(),
        None => snapshot.gold.filter(|&cash| cash <= i32::MAX as u32),
    }
}

pub fn travel_warning(snapshot: &WorldSnapshot, destination: u32) -> Option<atfarm_contracts::sumon::WorkflowWarning> {
    let from = snapshot.map_id?;
    if from == destination { return None; }
    let catalog = WorldCatalogs::global();
    let excluded = active_excluded_edges(snapshot.pid, snapshot.captured_at_ms);
    let affordable = catalog.find_shortest_path_for_snapshot(snapshot, destination, true, &excluded);
    let preferred = catalog.find_budgeted_path(from, destination, snapshot.level, snapshot.sect_id,
        true, &excluded, snapshot.pos_x.zip(snapshot.pos_y), Some(16));
    // No paid route candidate means this is a topology/capability gap, not a cash diagnosis.
    let preferred = preferred?;
    if affordable.as_ref().is_some_and(|(cost, _)| *cost <= preferred.0) { return None; }
    let blocking = affordable.is_none();
    Some(atfarm_contracts::sumon::WorkflowWarning {
        code:if cash_balance(snapshot).is_some() { "INSUFFICIENT_SILVER" } else { "QUEST_STATE_UNKNOWN" }.into(),
        blocking,
        reason:if blocking { "Chưa có ngân sách cho toàn tuyến và không có tuyến thay thế khả dụng." }
            else { "Ngân sách chưa đủ cho tuyến Xa phu; chuyển sang tuyến thay thế." }.into(),
        remedy:if blocking { "Bổ sung tiền mặt hoặc cấu hình phương thức dịch chuyển đã xác minh." }
            else { "Tiếp tục theo dõi tuyến chạy bộ/cổng; không tiêu vàng thay bạc." }.into(),
    })
}

/// Nhận diện hộp thoại Xa phu thu phí (`3 bạc` / `(3 bạc)` xuất hiện trong câu hỏi hoặc lựa chọn).
pub fn is_xaphu_paid_dialog(snapshot: &WorldSnapshot) -> bool {
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("3 bạc") || text.contains("(3 bạc)") {
        return true;
    }
    snapshot.dialog_options.iter().any(|opt| {
        let norm = normalize_quiz_text(opt);
        norm.contains("3 bạc") || norm.contains("(3 bạc)")
    })
}

/// Nhận diện thông báo không đủ tiền / ngân lượng khi đối thoại với Xa phu.
pub fn is_xaphu_insufficient_gold_dialog(snapshot: &WorldSnapshot) -> bool {
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.is_empty() {
        return false;
    }
    text.contains("không đủ ngân lượng")
        || text.contains("ngân lượng không đủ")
        || text.contains("không đủ tiền")
        || text.contains("không đủ bạc")
        || text.contains("không đủ đồng")
}

#[derive(Debug, Default)]
struct XaphuBudgetLockState {
    /// Các PID bị khóa cạnh `xaphu` tốn phí cho tới khi số dư tăng `>= 300 đồng`.
    locked_pids: std::collections::HashSet<u32>,
    /// Theo dõi lần bấm chọn thành gần nhất trên Xa phu `(map_id, clicked_at_ms)` để phát hiện
    /// treo sau `1.5s` không đổi bản đồ.
    last_city_click: HashMap<u32, (u32, u64)>,
}

fn xaphu_budget_lock_state() -> &'static Mutex<XaphuBudgetLockState> {
    static STATE: OnceLock<Mutex<XaphuBudgetLockState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(XaphuBudgetLockState::default()))
}

pub fn reset_xaphu_budget_lock_for_test() {
    if let Ok(mut st) = xaphu_budget_lock_state().lock() {
        *st = XaphuBudgetLockState::default();
    }
}

/// Khóa cờ chặn toàn bộ cạnh `xaphu` tốn phí của `pid` cho tới khi `gold >= 300 đồng` (`SPEC_18`).
pub fn lock_paid_xaphu_until_affordable(pid: u32) {
    if let Ok(mut st) = xaphu_budget_lock_state().lock() {
        st.locked_pids.insert(pid);
        st.last_city_click.remove(&pid);
    }
}

/// Kiểm tra `pid` có đang bị khóa cạnh `xaphu` tốn phí không; tự động mở khóa ngay khi `gold >= 300 đồng`.
pub fn is_paid_xaphu_locked(pid: u32, player_gold: Option<u32>) -> bool {
    let Ok(mut st) = xaphu_budget_lock_state().lock() else {
        return false;
    };
    if player_gold.is_some_and(|g| g >= PAID_XAPHU_COST_DONG) {
        st.locked_pids.remove(&pid);
        return false;
    }
    st.locked_pids.contains(&pid)
}

/// Ghi nhận thao tác vừa chọn 1 thành trên hộp thoại Xa phu tại `map_id`.
pub fn record_xaphu_city_click(pid: u32, map_id: u32, now_ms: u64) {
    if let Ok(mut st) = xaphu_budget_lock_state().lock() {
        st.last_city_click.entry(pid).or_insert((map_id, now_ms));
    }
}

/// Xóa theo dõi bấm thành trên Xa phu khi đã đổi bản đồ hoặc thoát thoại thành công.
pub fn clear_xaphu_city_click(pid: u32) {
    if let Ok(mut st) = xaphu_budget_lock_state().lock() {
        st.last_city_click.remove(&pid);
    }
}

/// Kiểm tra nếu vừa chọn 1 thành trên Xa phu nhưng sau `>= 1.5s` vẫn chưa đổi bản đồ -> khóa ngay cạnh `xaphu` tốn phí.
pub fn check_xaphu_city_click_stalled(pid: u32, cur_map: u32, now_ms: u64) -> bool {
    let Ok(mut st) = xaphu_budget_lock_state().lock() else {
        return false;
    };
    if let Some(&(clicked_map, clicked_ms)) = st.last_city_click.get(&pid) {
        if clicked_map != cur_map {
            st.last_city_click.remove(&pid);
            return false;
        }
        if now_ms.saturating_sub(clicked_ms) >= XAPHU_CITY_CLICK_STALL_MS {
            st.locked_pids.insert(pid);
            st.last_city_click.remove(&pid);
            return true;
        }
    }
    false
}

/// Trả về `true` nếu cạnh `xaphu` là tuyến thu phí (Xa phu liên thành / Thuyền phu),
/// và `false` nếu là tuyến miễn phí (ví dụ đệ tử gác núi của chính môn phái như `Mạc Thu Phong` 312 -> 350).
pub fn is_paid_xaphu_edge(edge: &MapRouteEdge, own_sect_map: Option<u32>) -> bool {
    if edge.route_type != "xaphu" {
        return false;
    }
    let is_own_sect_free_exit = own_sect_map == Some(edge.source_map_id)
        && is_capital_city_safe_map(edge.target_map_id)
        && !edge.npcs.is_empty()
        && edge.npcs.iter().all(|n| {
            let norm = normalize_quiz_text(&n.npc_name);
            !norm.is_empty() && !norm.contains("xa phu") && !norm.contains("thuyền phu")
        });
    !is_own_sect_free_exit
}

/// Tìm `Thần Hành bảo điển` sẵn có trong hành trang (`place == 2`, `SPEC_22`).
/// Lưu ý: không khớp nhầm `Thần hành bí phổ` (`genre=0, detail=200, particular=39`, bí kíp bị động không mở thoại dịch chuyển).
pub fn find_than_hanh_book(snapshot: &WorldSnapshot) -> Option<&BagItemSnapshot> {
    snapshot.bag_items.iter().find(|it| {
        if it.place != 2 {
            return false;
        }
        let norm =
            crate::missions::kht2::common::spawn_memory::normalize_spawn_key_name(&it.name);
        norm.contains("than hanh bao dien")
    })
}

/// Ánh xạ tên môn phái hoặc thành thị trong menu `Thần hành bí phổ` sang `map_id` chuẩn (`SPEC_22`).
pub fn resolve_than_hanh_option_map_id(opt: &str) -> Option<u32> {
    if let Some(city) = resolve_xaphu_option_map_id(opt) {
        return Some(city);
    }
    let norm = normalize_quiz_text(opt);
    if norm.contains("thiếu lâm") {
        Some(204)
    } else if norm.contains("võ đang") {
        Some(312)
    } else if norm.contains("nga my") || norm.contains("nga mi") {
        Some(303)
    } else if norm.contains("cái bang") {
        Some(209)
    } else if norm.contains("đường môn") {
        Some(305)
    } else if norm.contains("dương gia") || norm.contains("dương môn") || norm.contains("thiên ba") {
        Some(219)
    } else if norm.contains("ngũ độc") {
        Some(407)
    } else if norm.contains("côn lôn") {
        Some(509)
    } else if norm.contains("thúy yên") {
        Some(404)
    } else if norm.contains("minh giáo") {
        Some(152)
    } else {
        None
    }
}

/// Nhận diện hộp thoại `Thần hành bí phổ` / `Thần hành bảo điển` (cấp 1 và menu con chọn môn phái/thành thị/NPC).
pub fn is_than_hanh_dialog(snapshot: &WorldSnapshot) -> bool {
    let Some(did) = snapshot.active_dialog_id else {
        return false;
    };
    if !(DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
        return false;
    }
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("thần hành bảo điển") || text.contains("thần hành bí phổ") {
        return true;
    }
    if snapshot.dialog_options.iter().any(|o| {
        let n = normalize_quiz_text(o);
        n.contains("ta muốn đi khu vực môn phái")
            || n.contains("ta muốn đi chỗ npc thành thị")
            || n.contains("tạm thời chưa sử dụng")
    }) {
        return true;
    }
    // SPEC_24: Tuyệt đối không nhận nhầm hộp thoại Chưởng môn / Sư Môn (vd 6 nút Tử Hạc chân nhân có
    // "Giới thiệu về Võ Đang" + "Võ công của Võ Đang") là hộp thoại Thần hành bí phổ!
    if snapshot.dialog_options.iter().any(|o| {
        let n = normalize_quiz_text(o);
        n.contains("nhiệm vụ sư môn")
            || n.contains("khu vực tu luyện")
            || n.contains("xuất sư")
            || n.contains("vấn an")
            || n.contains("giới thiệu về")
            || n.contains("võ công của")
    }) {
        return false;
    }
    // Menu con chọn môn phái của Thần hành bí phổ (>= 2 môn phái PHÂN BIỆT trong danh sách, không phải Xa phu)
    let distinct_sect_maps: std::collections::HashSet<u32> = snapshot
        .dialog_options
        .iter()
        .filter_map(|o| {
            resolve_than_hanh_option_map_id(o).filter(|&mid| !is_capital_city_safe_map(mid))
        })
        .collect();
    if distinct_sect_maps.len() >= 2 && !is_faction_envoy_dialog(snapshot) {
        return true;
    }
    // Menu con chọn NPC thành thị sau khi chọn thành trong Thần hành bí phổ
    let city_npc_hits = snapshot
        .dialog_options
        .iter()
        .filter(|o| {
            let n = normalize_quiz_text(o);
            n.contains("xa phu")
                || n.contains("thủ khố")
                || n.contains("chủ dược điếm")
                || n.contains("chủ tiệm")
                || n.contains("sứ giả môn phái")
        })
        .count();
    city_npc_hits >= 2
}

#[derive(Debug, Default)]
struct ThanHanhBookState {
    in_flight: HashMap<u32, (u32, u64)>,
    backoff_until: HashMap<u32, u64>,
}

fn than_hanh_state() -> &'static Mutex<ThanHanhBookState> {
    static STATE: OnceLock<Mutex<ThanHanhBookState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(ThanHanhBookState::default()))
}

fn set_than_hanh_backoff(pid: u32, now_ms: u64) {
    if let Ok(mut st) = than_hanh_state().lock() {
        st.in_flight.remove(&pid);
        st.backoff_until.insert(pid, now_ms.saturating_add(60_000));
    }
}

fn check_and_record_than_hanh_attempt(pid: u32, cur_map: u32, now_ms: u64) -> Option<bool> {
    let mut st = than_hanh_state().lock().ok()?;
    if st.backoff_until.get(&pid).is_some_and(|&until| now_ms < until) {
        return None;
    }
    if let Some(&(orig_map, sent_ms)) = st.in_flight.get(&pid) {
        if orig_map != cur_map {
            st.in_flight.remove(&pid);
            return None;
        }
        let elapsed = now_ms.saturating_sub(sent_ms);
        if elapsed < 2_500 {
            return Some(false);
        }
        // Quá 2.5s mà hộp thoại Thần hành không mở (ví dụ đang hồi chiêu) -> backoff 60s
        st.in_flight.remove(&pid);
        st.backoff_until.insert(pid, now_ms.saturating_add(60_000));
        return None;
    }
    st.in_flight.insert(pid, (cur_map, now_ms));
    Some(true)
}

/// Tìm điểm đến dịch chuyển tốt nhất qua `Thần hành bí phổ` `(hub_map, is_sect_hub, remaining_cost)` tới `target_map_id`.
fn best_than_hanh_hub(
    catalogs: &WorldCatalogs,
    target_map_id: u32,
    level: Option<u32>,
    sect_id: Option<u32>,
) -> Option<(u32, bool, u32)> {
    const SECT_HUBS: &[u32] = &[204, 312, 303, 209, 305, 219, 407, 509, 404, 152];
    const CITY_HUBS: &[u32] = &[100, 150, 200, 300, 350, 400, 500];
    let mut best: Option<(u32, bool, u32)> = None;
    for &hub in SECT_HUBS {
        let cost = if hub == target_map_id {
            0
        } else if let Some((c, _)) =
            catalogs.find_shortest_path_with_budget(hub, target_map_id, level, sect_id, false)
        {
            c
        } else {
            continue;
        };
        if best.map(|(_, _, bc)| cost < bc).unwrap_or(true) {
            best = Some((hub, true, cost));
        }
    }
    for &hub in CITY_HUBS {
        let cost = if hub == target_map_id {
            0
        } else if let Some((c, _)) =
            catalogs.find_shortest_path_with_budget(hub, target_map_id, level, sect_id, false)
        {
            c
        } else {
            continue;
        };
        if best.map(|(_, _, bc)| cost < bc).unwrap_or(true) {
            best = Some((hub, false, cost));
        }
    }
    best
}

/// Xử lý tự động chọn điểm đến UTF-8 trong hộp thoại `Thần hành bí phổ` (`0` click mù, `SPEC_22`).
pub fn plan_than_hanh_dialog_step(
    snapshot: &WorldSnapshot,
    target_map_id: u32,
) -> Option<StepPlan> {
    if !is_than_hanh_dialog(snapshot) {
        return None;
    }
    let did = snapshot.active_dialog_id?;
    let cur_map = snapshot.map_id.unwrap_or(0);
    let catalogs = WorldCatalogs::global();
    let best_hub = best_than_hanh_hub(catalogs, target_map_id, snapshot.level, snapshot.sect_id);
    let cur_cost = catalogs
        .find_shortest_path_with_budget(
            cur_map,
            target_map_id,
            snapshot.level,
            snapshot.sect_id,
            false,
        )
        .map(|(c, _)| c)
        .unwrap_or(u32::MAX);

    // 1. Nếu có lựa chọn khớp trực tiếp `target_map_id` -> chọn ngay!
    if let Some(idx) = snapshot
        .dialog_options
        .iter()
        .position(|o| resolve_than_hanh_option_map_id(o) == Some(target_map_id))
    {
        return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
            dialog_id: did,
            option_index: idx as u8,
        }));
    }

    // 2. Nếu đang ở danh sách chọn môn phái hoặc thành thị -> chọn hub có chi phí tới đích thấp nhất
    let mut best_opt: Option<(u32, u8)> = None;
    for (idx, opt) in snapshot.dialog_options.iter().enumerate() {
        let Some(opt_map) = resolve_than_hanh_option_map_id(opt) else {
            continue;
        };
        if opt_map == cur_map {
            continue;
        }
        let c = if opt_map == target_map_id {
            0
        } else if let Some((cost, _)) = catalogs.find_shortest_path_with_budget(
            opt_map,
            target_map_id,
            snapshot.level,
            snapshot.sect_id,
            false,
        ) {
            cost
        } else {
            continue;
        };
        if c < cur_cost && best_opt.map(|(bc, _)| c < bc).unwrap_or(true) {
            best_opt = Some((c, idx as u8));
        }
    }
    if let Some((_, opt_idx)) = best_opt {
        return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
            dialog_id: did,
            option_index: opt_idx,
        }));
    }

    // 3. Nếu đang ở menu cấp 1 của Thần hành bí phổ -> vào đúng nhánh Môn phái hoặc Thành thị
    let prefer_sect = best_hub.map(|(_, is_sect, _)| is_sect).unwrap_or(false);
    if prefer_sect {
        if let Some(idx) = snapshot
            .dialog_options
            .iter()
            .position(|o| normalize_quiz_text(o).contains("khu vực môn phái"))
        {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: idx as u8,
            }));
        }
    }
    if let Some(idx) = snapshot
        .dialog_options
        .iter()
        .position(|o| normalize_quiz_text(o).contains("chỗ npc thành thị"))
    {
        return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
            dialog_id: did,
            option_index: idx as u8,
        }));
    }

    // 4. Menu con chọn NPC thành thị (Xa phu / Thủ khố / Chủ Dược điếm) -> chọn NPC dịch chuyển vào thành
    for npc_kw in ["xa phu", "thủ khố", "chủ dược điếm", "chủ tiệm"] {
        if let Some(idx) = snapshot
            .dialog_options
            .iter()
            .position(|o| normalize_quiz_text(o).contains(npc_kw))
        {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: idx as u8,
            }));
        }
    }

    // 5. Lật trang kế tiếp nếu danh sách môn phái/thành thị chia 2 trang
    for next_kw in ["trang sau", "trang kế", "tiếp theo"] {
        if let Some(idx) = snapshot
            .dialog_options
            .iter()
            .position(|o| normalize_quiz_text(o).contains(next_kw))
        {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: idx as u8,
            }));
        }
    }

    // 6. Không khớp -> đóng sạch và backoff 60s
    set_than_hanh_backoff(snapshot.pid, snapshot.captured_at_ms);
    for dismiss in [
        "tạm thời chưa sử dụng",
        "kết thúc đối thoại",
        "rời khỏi",
        "không cần",
        "đóng",
    ] {
        if let Some(idx) = snapshot
            .dialog_options
            .iter()
            .position(|o| normalize_quiz_text(o).contains(dismiss))
        {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: idx as u8,
            }));
        }
    }
    None
}

/// Tìm `Thổ Địa Phù` / `Hồi Thành Phù` sẵn có trong hành trang (`place == 2`).
/// Lưu ý `SPEC_16`: tuyệt đối không khớp nhầm `Giám định phù` (`genre=2, detail=5, particular=1`).
pub fn find_return_charm(snapshot: &WorldSnapshot) -> Option<&BagItemSnapshot> {
    snapshot.bag_items.iter().find(|it| {
        if it.place != 2 {
            return false;
        }
        let norm = normalize_quiz_text(&it.name);
        norm.contains("thổ địa phù") || norm.contains("hồi thành phù")
    })
}

/// Kiểm tra bản đồ hiện tại có hợp lệ để dùng `Thổ Địa Phù` / `Hồi Thành Phù` rời nhanh về thành hay không (`SPEC_16`):
/// Hợp lệ trên mọi bản đồ dã ngoại VÀ mọi bản đồ môn phái khác bản đồ đích (vd `Nga My 303 -> Võ Đang 312`).
pub fn is_return_charm_eligible(cur_map: u32, target_map: u32) -> bool {
    cur_map != 0 && cur_map != target_map && !is_capital_city_safe_map(cur_map)
}

/// Ánh xạ `sect_id` sang `map_id` bản đồ môn phái.
pub fn sect_id_to_map_id(sect_id: u32) -> Option<u32> {
    match sect_id {
        1 => Some(204),
        2 => Some(312),
        3 => Some(303),
        4 => Some(209),
        5 => Some(305),
        6 => Some(219),
        7 => Some(407),
        8 => Some(509),
        9 => Some(404),
        10 => Some(152),
        _ => None,
    }
}

const EMBEDDED_XAPHU_ROUTES: &str =
    include_str!("../../../../../../profiles/kht2/kb/xaphu_routes.json");
const EMBEDDED_STORAGE_NPCS: &str =
    include_str!("../../../../../../profiles/kht2/kb/storage_npcs.json");
const EMBEDDED_SHOP_NPCS: &str = include_str!("../../../../../../profiles/kht2/kb/shop_npcs.json");
const EMBEDDED_MINIMAP_NPCS: &str =
    include_str!("../../../../../../profiles/kht2/kb/minimap_npcs.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcLocationEntry {
    pub map_id: u32,
    #[serde(default)]
    pub map_name: String,
    pub npc_name: String,
    #[serde(default)]
    pub x_map: i32,
    #[serde(default)]
    pub y_map: i32,
    #[serde(default)]
    pub x_mps: i32,
    #[serde(default)]
    pub y_mps: i32,
    #[serde(default)]
    pub shop_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct NpcCatalogFile {
    #[serde(default)]
    npcs: Vec<NpcLocationEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteNpcCoord {
    pub npc_name: String,
    pub x_map: i32,
    pub y_map: i32,
    pub x_mps: i32,
    pub y_mps: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapRouteEdge {
    pub source_map_id: u32,
    #[serde(default)]
    pub source_map_name: String,
    pub target_map_id: u32,
    #[serde(default)]
    pub target_map_name: String,
    pub route_type: String,
    #[serde(default)]
    pub npcs: Vec<RouteNpcCoord>,
    #[serde(default)]
    pub sel_indices: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RouteCatalogFile {
    #[serde(default)]
    routes: Vec<MapRouteEdge>,
}

#[derive(Debug, Clone)]
pub struct WorldCatalogs {
    pub routes: Vec<MapRouteEdge>,
    pub storages: Vec<NpcLocationEntry>,
    pub shops: Vec<NpcLocationEntry>,
    pub minimap_npcs: Vec<NpcLocationEntry>,
    adj: HashMap<u32, Vec<usize>>,
}

static CATALOGS_CACHE: OnceLock<WorldCatalogs> = OnceLock::new();

fn load_json_or_embedded<T: for<'de> Deserialize<'de>>(rel_path: &str, embedded: &str) -> T {
    let up_path = format!("../../{rel_path}");
    for candidate in [rel_path, up_path.as_str()] {
        if let Ok(raw) = std::fs::read_to_string(Path::new(candidate)) {
            if let Ok(parsed) = serde_json::from_str::<T>(&raw) {
                return parsed;
            }
        }
    }
    serde_json::from_str::<T>(embedded).expect("KB catalog JSON phải hợp lệ")
}

impl WorldCatalogs {
    /// Nạp và cache toàn bộ dữ liệu dịch chuyển Xa Phu, Thủ khố, Chủ Tiệm và NPC bản đồ con.
    pub fn global() -> &'static WorldCatalogs {
        CATALOGS_CACHE.get_or_init(|| {
            let routes_file: RouteCatalogFile =
                load_json_or_embedded("profiles/kht2/kb/xaphu_routes.json", EMBEDDED_XAPHU_ROUTES);
            let storages_file: NpcCatalogFile =
                load_json_or_embedded("profiles/kht2/kb/storage_npcs.json", EMBEDDED_STORAGE_NPCS);
            let shops_file: NpcCatalogFile =
                load_json_or_embedded("profiles/kht2/kb/shop_npcs.json", EMBEDDED_SHOP_NPCS);
            let minimap_file: NpcCatalogFile =
                load_json_or_embedded("profiles/kht2/kb/minimap_npcs.json", EMBEDDED_MINIMAP_NPCS);

            let mut adj: HashMap<u32, Vec<usize>> = HashMap::new();
            for (idx, r) in routes_file.routes.iter().enumerate() {
                adj.entry(r.source_map_id).or_default().push(idx);
            }
            WorldCatalogs {
                routes: routes_file.routes,
                storages: storages_file.npcs,
                shops: shops_file.npcs,
                minimap_npcs: minimap_file.npcs,
                adj,
            }
        })
    }

    /// Tìm tọa độ NPC trên `map_id` theo tên (chuẩn hóa không phân biệt hoa thường / bỏ thẻ màu).
    pub fn find_npc_on_map(&self, map_id: u32, npc_name: &str) -> Option<&NpcLocationEntry> {
        let base_query = npc_name.split('(').next().unwrap_or(npc_name).trim();
        let norm_full = normalize_quiz_text(npc_name);
        let norm_base = normalize_quiz_text(base_query);
        if norm_base.is_empty() {
            return None;
        }
        self.minimap_npcs
            .iter()
            .filter(|n| n.map_id == map_id)
            .find(|n| {
                let nn = normalize_quiz_text(&n.npc_name);
                nn == norm_full || nn == norm_base || nn.contains(&norm_base)
            })
    }

    fn edge_cost(route_type: &str) -> u32 {
        match route_type {
            "xaphu" | "faction_envoy" => 2,
            "trap_portal" => 6,
            _ => 8,
        }
    }

    /// Tìm đường đi ngắn nhất từ `from_map` -> `to_map`, trả về `(tổng chi phí, cạnh kế tiếp)`.
    pub fn find_shortest_path(&self, from_map: u32, to_map: u32) -> Option<(u32, &MapRouteEdge)> {
        self.find_shortest_path_for_player(from_map, to_map, None, None)
    }

    /// Tìm chặng đầu tiên ngắn nhất (Dijkstra) có xét Xa phu tân thủ (`Lv < 15`) và Môn phái:
    /// - Khi `level < 15`, Xa phu 3 thành khởi đầu (`100/200/300`) chỉ đi giữa `{100, 200, 300}`.
    /// - Khi đã biết `sect_id`, `Sứ giả môn phái` (`faction_envoy`) chỉ đưa về bản đồ môn phái của chính nhân vật.
    pub fn find_shortest_path_for_player(
        &self,
        from_map: u32,
        to_map: u32,
        player_level: Option<u32>,
        player_sect_id: Option<u32>,
    ) -> Option<(u32, &MapRouteEdge)> {
        self.find_shortest_path_with_budget(from_map, to_map, player_level, player_sect_id, true)
    }

    /// Tìm chặng đầu tiên ngắn nhất (Dijkstra) có xét ngân sách Xa phu (`SPEC_14`):
    /// - Khi `!allow_paid_xaphu` và `player_level >= 16`: loại toàn bộ cạnh `xaphu` trả phí,
    ///   chỉ định tuyến qua `faction_envoy` miễn phí + `trap_portal` chạy bộ ngắn nhất!
    pub fn find_shortest_path_with_budget(
        &self,
        from_map: u32,
        to_map: u32,
        player_level: Option<u32>,
        player_sect_id: Option<u32>,
        allow_paid_xaphu: bool,
    ) -> Option<(u32, &MapRouteEdge)> {
        self.find_shortest_path_with_exclusions(
            from_map,
            to_map,
            player_level,
            player_sect_id,
            allow_paid_xaphu,
            &[],
            None,
        )
    }

    /// Tìm chặng đầu tiên ngắn nhất (Dijkstra) có xét danh sách cạnh tạm cấm (`SPEC_16 Route-Edge Fallback`)
    /// và khoảng cách thực tế từ `(cur_x, cur_y)` tới điểm xuất cạnh trên bản đồ săn quái/môn phái.
    #[allow(clippy::too_many_arguments)]
    pub fn find_shortest_path_with_exclusions(
        &self,
        from_map: u32,
        to_map: u32,
        player_level: Option<u32>,
        player_sect_id: Option<u32>,
        allow_paid_xaphu: bool,
        excluded_edges: &[(u32, u32, String)],
        cur_pos: Option<(i32, i32)>,
    ) -> Option<(u32, &MapRouteEdge)> {
        self.find_budgeted_path(from_map, to_map, player_level, player_sect_id,
            allow_paid_xaphu, excluded_edges, cur_pos, None)
    }

    pub fn find_shortest_path_for_snapshot(
        &self, snapshot: &WorldSnapshot, to_map: u32, allow_paid_xaphu: bool,
        excluded_edges: &[(u32, u32, String)],
    ) -> Option<(u32, &MapRouteEdge)> {
        let blocked = crate::data_kb::events::blocked_maps(snapshot);
        let mut excluded = excluded_edges.to_vec();
        excluded.extend(self.routes.iter().filter(|edge| blocked.contains(&edge.target_map_id))
            .map(|edge| (edge.source_map_id, edge.target_map_id, edge.route_type.clone())));
        let max_paid = cash_balance(snapshot).map_or(0, |cash| cash / xaphu_fare().cost_cash).min(16);
        self.find_budgeted_path(snapshot.map_id?, to_map, snapshot.level, snapshot.sect_id,
            allow_paid_xaphu && can_afford_xaphu(snapshot.level, cash_balance(snapshot)),
            &excluded, snapshot.pos_x.zip(snapshot.pos_y), Some(max_paid))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_budgeted_path(
        &self, from_map: u32, to_map: u32, player_level: Option<u32>,
        player_sect_id: Option<u32>, allow_paid_xaphu: bool,
        excluded_edges: &[(u32, u32, String)], cur_pos: Option<(i32, i32)>,
        max_paid_hops: Option<u32>,
    ) -> Option<(u32, &MapRouteEdge)> {
        if from_map == to_map {
            return None;
        }
        let newbie_xaphu_only = player_level.is_some_and(|lv| lv > 0 && lv < PAID_XAPHU_MIN_LEVEL);
        let skip_paid_xaphu = !allow_paid_xaphu;
        let own_sect_map = player_sect_id.and_then(sect_id_to_map_id);
        let mut dist: HashMap<(u32, u32), u32> = HashMap::new();
        let mut first_edge: HashMap<(u32, u32), usize> = HashMap::new();
        let mut heap: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();

        dist.insert((from_map, 0), 0);
        heap.push(Reverse((0, from_map, 0)));

        while let Some(Reverse((cost, cur, paid_hops))) = heap.pop() {
            if cur == to_map {
                let edge_idx = *first_edge.get(&(cur, paid_hops))?;
                return Some((cost, &self.routes[edge_idx]));
            }
            if cost > *dist.get(&(cur, paid_hops)).unwrap_or(&u32::MAX) {
                continue;
            }
            let Some(edges) = self.adj.get(&cur) else {
                continue;
            };
            for &edge_idx in edges {
                let edge = &self.routes[edge_idx];
                if excluded_edges.iter().any(|(src, dst, rt)| {
                    *src == edge.source_map_id && *dst == edge.target_map_id && rt == &edge.route_type
                }) {
                    continue;
                }
                if skip_paid_xaphu && is_paid_xaphu_edge(edge, own_sect_map) {
                    continue;
                }
                let next_paid = paid_hops + u32::from(max_paid_hops.is_some()
                    && !newbie_xaphu_only && is_paid_xaphu_edge(edge, own_sect_map));
                if max_paid_hops.is_some_and(|limit| next_paid > limit) { continue; }
                // The native envoy binder only authorizes return to the player's school.
                if max_paid_hops.is_some() && edge.route_type == "faction_envoy"
                    && own_sect_map != Some(edge.target_map_id) { continue; }
                if newbie_xaphu_only
                    && edge.route_type == "xaphu"
                    && !matches!(edge.target_map_id, 100 | 200 | 300)
                {
                    continue;
                }
                let is_cross_sect_envoy = edge.route_type == "faction_envoy"
                    && own_sect_map.is_some_and(|sm| edge.target_map_id != sm);
                if edge.route_type == "faction_envoy" {
                    // Không vòng qua Sứ giả môn phái khi đích là thành thị (bảo toàn đường bộ thuần 350 -> 200)
                    // và không vòng qua môn phái của chính mình khi đích không phải bản đồ môn phái đó
                    // (chặn ping-pong 350 <-> 312).
                    if is_capital_city_safe_map(to_map) && edge.target_map_id != to_map {
                        continue;
                    }
                    if own_sect_map == Some(edge.target_map_id) && edge.target_map_id != to_map {
                        continue;
                    }
                }
                let direct_hunting_exit = self.adj.get(&edge.target_map_id).is_some_and(|edges|
                    edges.iter().any(|&index| self.routes[index].target_map_id == to_map
                        && self.routes[index].route_type == "trap_portal"));
                let mut hop_cost = if is_cross_sect_envoy && edge.target_map_id != to_map && !direct_hunting_exit {
                    // Dịch chuyển miễn phí sang môn phái khác (vd `Sứ giả môn phái -> Đường Môn 305 -> Ô Mông Bộ 327`)
                    // giúp nhân vật cấp thấp không đủ 3 bạc tránh băng qua bản đồ quái chủ động Lv 40-50.
                    18
                } else {
                    Self::edge_cost(&edge.route_type)
                };
                // SPEC_22 Safe-Transit Guard:
                // 1) Nhân vật cấp thấp (`Lv < 35`) tránh quá cảnh qua bản đồ quái chủ động cấp cao (`401 Điểm Thương sơn`)
                //    khi đích không phải bản đồ 401.
                // 2) Cổng `400 Đại Lý -> 306 Giang Tân Thôn` bị chặn kích hoạt trên máy chủ hiện tại -> ưu tiên tuyến bộ khác.
                if edge.target_map_id == 401
                    && to_map != 401
                    && player_level.is_some_and(|lv| lv > 0 && lv < 35)
                {
                    hop_cost = hop_cost.saturating_add(80);
                }
                if edge.source_map_id == 400
                    && edge.target_map_id == 306
                    && edge.route_type == "trap_portal"
                {
                    hop_cost = hop_cost.saturating_add(80);
                }
                // Trên bản đồ môn phái có bãi quái (vd Nga My 303, Võ Đang 312...), cộng thêm chi phí đi bộ
                // thực tế tới NPC/cổng xuất cạnh để ưu tiên lối thoát gần & thông thoáng ngay sát bãi quái
                // (vd trap_portal Nga My 303 ở 235/207 thay vì leo núi 46 ô lên Nghi Hòa 199/201).
                if cur == from_map
                    && crate::missions::kht2::common::universal_quest_resolver::is_sect_hunting_map(
                        from_map,
                    )
                {
                    if let Some((px, py)) = cur_pos {
                        if let Some(min_walk) = edge
                            .npcs
                            .iter()
                            .map(|n| (n.x_map - px).abs() + (n.y_map - py).abs())
                            .min()
                        {
                            hop_cost = hop_cost.saturating_add((min_walk as u32) / 3);
                        }
                    }
                }
                let next_cost = cost.saturating_add(hop_cost);
                let next_key = (edge.target_map_id, next_paid);
                if next_cost < *dist.get(&next_key).unwrap_or(&u32::MAX) {
                    dist.insert(next_key, next_cost);
                    let root_edge = if cur == from_map {
                        edge_idx
                    } else {
                        *first_edge.get(&(cur, paid_hops)).unwrap_or(&edge_idx)
                    };
                    first_edge.insert(next_key, root_edge);
                    heap.push(Reverse((next_cost, edge.target_map_id, next_paid)));
                }
            }
        }
        None
    }

    /// Trả về chuỗi đầy đủ các chặng `(target_map_id, target_map_name, route_type)` trên lộ trình ngắn nhất.
    pub fn describe_shortest_route(
        &self,
        from_map: u32,
        to_map: u32,
        player_level: Option<u32>,
        player_sect_id: Option<u32>,
        allow_paid_xaphu: bool,
    ) -> Vec<(u32, String, String)> {
        let mut hops = Vec::new();
        let mut cur = from_map;
        let mut visited = std::collections::HashSet::new();
        visited.insert(cur);
        for _ in 0..16 {
            if cur == to_map {
                break;
            }
            let Some((_, edge)) = self.find_shortest_path_with_budget(
                cur,
                to_map,
                player_level,
                player_sect_id,
                allow_paid_xaphu,
            ) else {
                break;
            };
            hops.push((
                edge.target_map_id,
                edge.target_map_name.clone(),
                edge.route_type.clone(),
            ));
            if !visited.insert(edge.target_map_id) {
                break;
            }
            cur = edge.target_map_id;
        }
        hops
    }

    /// Tìm Thủ khố gần nhất hoặc theo map chỉ định.
    pub fn select_storage_npc(
        &self,
        cur_map: u32,
        cur_x: i32,
        cur_y: i32,
        mode: &str,
        target_map_id: Option<u32>,
    ) -> Option<&NpcLocationEntry> {
        let mut candidates: Vec<&NpcLocationEntry> = if mode == "specific_map_storage" {
            if let Some(mid) = target_map_id {
                self.storages.iter().filter(|n| n.map_id == mid).collect()
            } else {
                Vec::new()
            }
        } else {
            self.storages.iter().collect()
        };
        if candidates.is_empty() && mode == "specific_map_storage" {
            return None;
        }
        if candidates.is_empty() {
            candidates = self.storages.iter().collect();
        }
        self.pick_nearest_npc(&candidates, cur_map, cur_x, cur_y)
    }

    /// Tìm Chủ Tiệm / Shop NPC phù hợp chế độ bán đồ hoặc mua thuốc (`Chủ Dược điếm`).
    pub fn select_shop_npc(
        &self,
        cur_map: u32,
        cur_x: i32,
        cur_y: i32,
        mode: &str,
        target_map_id: Option<u32>,
        target_npc_name: Option<&str>,
    ) -> Option<&NpcLocationEntry> {
        if mode == "nearest_medicine_shop" || mode == "specific_map_shop" {
            let mut meds: Vec<&NpcLocationEntry> = self
                .shops
                .iter()
                .filter(|n| {
                    n.shop_type.as_deref() == Some("medicine")
                        && n.map_id < 1000
                        && normalize_quiz_text(&n.npc_name).contains("chủ dược điếm")
                })
                .collect();
            if mode == "specific_map_shop" {
                if let Some(mid) = target_map_id {
                    let on_map: Vec<&NpcLocationEntry> =
                        meds.iter().copied().filter(|n| n.map_id == mid).collect();
                    if !on_map.is_empty() {
                        meds = on_map;
                    }
                }
            }
            if meds.is_empty() {
                meds = self
                    .shops
                    .iter()
                    .filter(|n| n.shop_type.as_deref() == Some("medicine") && n.map_id < 1000)
                    .collect();
            }
            return self.pick_nearest_npc(&meds, cur_map, cur_x, cur_y);
        }

        // SPEC_21: 9 chế độ ưu tiên địa điểm bán (`Ưu tiên gần vị trí`, `Ưu tiên Thành thị`, 7 đại thành)
        const CAPITAL_CITY_MAPS: &[u32] = &[100, 150, 200, 300, 350, 400, 500];
        let fixed_city_map = match mode {
            "tuyen_chau" => Some(100u32),
            "duong_chau" => Some(150u32),
            "bien_kinh" => Some(200u32),
            "thanh_do" => Some(300u32),
            "tuong_duong" => Some(350u32),
            "dai_ly" => Some(400u32),
            "phuong_tuong" => Some(500u32),
            _ => None,
        };
        if let Some(city_map) = fixed_city_map {
            let on_city: Vec<&NpcLocationEntry> = self
                .shops
                .iter()
                .filter(|n| n.map_id == city_map)
                .collect();
            if !on_city.is_empty() {
                return self.pick_nearest_npc(&on_city, cur_map, cur_x, cur_y);
            }
        }
        if mode == "nearest_city" {
            let city_shops: Vec<&NpcLocationEntry> = self
                .shops
                .iter()
                .filter(|n| CAPITAL_CITY_MAPS.contains(&n.map_id))
                .collect();
            if !city_shops.is_empty() {
                return self.pick_nearest_npc(&city_shops, cur_map, cur_x, cur_y);
            }
        }

        let filter_type = match mode {
            "nearest_weapon_shop" => Some("weapon"),
            "nearest_armor_shop" => Some("armor"),
            "nearest_grocery_shop" => Some("grocery"),
            _ => None,
        };
        let candidates: Vec<&NpcLocationEntry> = if mode == "specific_map_npc" {
            let norm_name = target_npc_name.map(normalize_quiz_text).unwrap_or_default();
            self.shops
                .iter()
                .filter(|n| target_map_id.map(|m| n.map_id == m).unwrap_or(true))
                .filter(|n| {
                    norm_name.is_empty() || normalize_quiz_text(&n.npc_name).contains(&norm_name)
                })
                .collect()
        } else if let Some(st) = filter_type {
            self.shops
                .iter()
                .filter(|n| n.shop_type.as_deref() == Some(st) && n.map_id < 1000)
                .collect()
        } else {
            self.shops.iter().filter(|n| n.map_id < 1000).collect()
        };
        self.pick_nearest_npc(&candidates, cur_map, cur_x, cur_y)
    }

    fn pick_nearest_npc<'a>(
        &self,
        candidates: &[&'a NpcLocationEntry],
        cur_map: u32,
        cur_x: i32,
        cur_y: i32,
    ) -> Option<&'a NpcLocationEntry> {
        candidates.iter().copied().min_by_key(|n| {
            if n.map_id == cur_map {
                let dx = (n.x_map - cur_x).unsigned_abs();
                let dy = (n.y_map - cur_y).unsigned_abs();
                (0u32, dx * dx + dy * dy)
            } else if let Some((cost, _)) = self.find_shortest_path(cur_map, n.map_id) {
                (100u32 + cost, 0u32)
            } else {
                (10_000u32, n.map_id)
            }
        })
    }
}

/// Kết quả định tuyến 1 bước tới NPC mục tiêu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavOutcome {
    /// Đã tới ngay NPC trên đúng bản đồ và hộp thoại (`KUiMsgSel`/`KUiInformation`/`KUiStoreBox`) đang mở.
    ArrivedDialogOpen(u32),
    /// Đang thực thi 1 bước di chuyển hoặc tương tác (`NudgeMove` / `NativeInteractNearest` / `SelectDialogOption` / `WaitObserving`).
    Plan(StepPlan),
    /// Không tìm thấy lộ trình hoặc tọa độ tới đích.
    NoRoute(String),
}

/// Tính góc chuẩn (độ `0..360`) và thời gian kéo joystick để đi từ `(cur_x, cur_y)` tới `(tx, ty)` trong không gian `x_map / y_map`.
pub fn compute_walk_action(cur_x: i32, cur_y: i32, tx: i32, ty: i32) -> QuestAction {
    let dx = f64::from(tx - cur_x);
    // Trong hệ tọa độ 2D JX2, y giảm dần về phía Bắc (lên trên màn hình -> cy - dy).
    let dy = f64::from(cur_y - ty);
    let dist = dx.hypot(dy);
    let mut deg = dy.atan2(dx).to_degrees();
    if deg < 0.0 {
        deg += 360.0;
    }
    let angle_deg = (deg.round() as i32).rem_euclid(360) as u16;
    let duration_ms = ((dist * 35.0).round() as u64).clamp(280, 900);
    QuestAction::NudgeMove {
        angle_deg,
        duration_ms,
    }
}

/// Thời gian lưu điểm tọa độ bị từ chối đường đi (`Không thể đến được vị trí này`) trong bộ nhớ chống spam (`SPEC_22`).
pub const UNWALKABLE_POINT_TTL_MS: u64 = 90_000;
/// Ngưỡng thời gian đứng yên `!is_moving` sau khi gửi `NativeWalkTo` để kết luận điểm bị chặn (`SPEC_22`: `1.0–1.5s`).
pub const UNWALKABLE_STALL_DETECT_MS: u64 = 1_200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LastWalkCommand {
    map_id: u32,
    sent_x: i32,
    sent_y: i32,
    origin_x: i32,
    origin_y: i32,
    sent_at_ms: u64,
}

/// Bộ theo dõi kẹt vật cản nội bản đồ (`SPEC_08` / `SPEC_09`) + `UnwalkableTargetRecovery` (`SPEC_22`):
/// - Khi `NativeWalkTo(tx, ty)` không làm nhân vật bắt đầu di chuyển (`!is_moving` và vị trí không đổi `>= 2` ô sau `1.2s`),
///   lập tức khóa `(map_id, tx, ty)` trong `unwalkable_point_cache` (TTL `90s`), không bao giờ spam lặp cùng tọa độ.
/// - Tự sinh điểm tiếp cận xoắn ốc quanh `(tx, ty)` bán kính `2 -> 4 -> 6` ô ưu tiên hướng về phía nhân vật / mặt đường.
/// - Xen kẽ `NudgeMove` (`+90° / -90° / 180° / ±135°`, `700ms`) khi nhân vật đang ghì sát vách đá trước khi gọi `NativeWalkTo`.
#[derive(Debug, Default)]
pub struct AntiStuckWalker {
    last_target: Option<(u32, i32, i32)>,
    anchor_pos: Option<(i32, i32, u64)>,
    escape_phase: usize,
    active_detour: Option<(i32, i32, u64)>,
    detour_anchor: Option<(i32, i32, u64)>,
    unwalkable_point_cache: HashMap<(u32, i32, i32), u64>,
    last_walk_cmd: Option<LastWalkCommand>,
    unwalkable_streak: u32,
    last_diagnostic: Option<String>,
}

#[derive(Debug, Default)]
struct MovementStallWatchdog {
    key: Option<(u32, u32, String)>,
    last_pos: Option<(i32, i32)>,
    last_progress_ms: Option<u64>,
    last_is_moving: Option<bool>,
}

impl MovementStallWatchdog {
    fn observe(
        &mut self,
        current_map_id: u32,
        current_pos: (i32, i32),
        target_map_id: u32,
        target_npc_name: &str,
        is_moving: bool,
        now_ms: u64,
    ) -> bool {
        let key = (current_map_id, target_map_id, target_npc_name.to_string());
        let map_just_changed = self
            .key
            .as_ref()
            .is_some_and(|(prev_map, _, _)| *prev_map != current_map_id);
        let session_changed = self.key.as_ref() != Some(&key)
            || self.last_pos != Some(current_pos)
            || self.last_is_moving != Some(is_moving);
        if session_changed {
            self.key = Some(key);
            self.last_pos = Some(current_pos);
            self.last_progress_ms = Some(now_ms);
            self.last_is_moving = Some(is_moving);
            // Sau khi vừa vượt cổng sang bản đồ mới, `is_moving` dư từ portal không được chặn
            // phát lệnh `NativeWalkTo` đầu tiên trên bản đồ mới (tránh đứng chờ 5.5s ở cửa map!).
            return map_just_changed && is_moving;
        }

        if !is_moving {
            return false;
        }

        now_ms.saturating_sub(self.last_progress_ms.unwrap_or(now_ms)) > 2_000
    }
}

fn movement_is_stalled(
    snapshot: &WorldSnapshot,
    current_map_id: u32,
    current_pos: (i32, i32),
    target_map_id: u32,
    target_npc_name: &str,
) -> bool {
    static GLOBAL_MOVMENT_WATCHDOG: OnceLock<Mutex<HashMap<NavigationKey, MovementStallWatchdog>>> = OnceLock::new();
    GLOBAL_MOVMENT_WATCHDOG
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap()
        .entry(snapshot.session_identity()).or_default()
        .observe(
            current_map_id,
            current_pos,
            target_map_id,
            target_npc_name,
            snapshot.is_moving,
            snapshot.captured_at_ms,
        )
}

impl AntiStuckWalker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn plan_step(
        &mut self,
        map_id: u32,
        cur_x: i32,
        cur_y: i32,
        tx: i32,
        ty: i32,
        now_ms: u64,
    ) -> QuestAction {
        let base_nudge = compute_walk_action(cur_x, cur_y, tx, ty);
        let base_angle = match base_nudge {
            QuestAction::NudgeMove { angle_deg, .. } => angle_deg,
            _ => 0,
        };
        let target = (map_id, tx, ty);
        if self.last_target != Some(target) {
            self.last_target = Some(target);
            self.anchor_pos = Some((cur_x, cur_y, now_ms));
            self.escape_phase = 0;
        } else if let Some((ax, ay, anchor_ts)) = self.anchor_pos {
            let moved = (cur_x - ax).abs() + (cur_y - ay).abs();
            if moved >= 2 {
                self.anchor_pos = Some((cur_x, cur_y, now_ms));
                self.escape_phase = 0;
            } else if now_ms.saturating_sub(anchor_ts) > 2_000 {
                const ROTATIONS: [i32; 3] = [90, -90, 135];
                let delta = ROTATIONS[self.escape_phase % ROTATIONS.len()];
                self.escape_phase = self.escape_phase.wrapping_add(1);
                self.anchor_pos = Some((cur_x, cur_y, now_ms));
                let escaped_angle = (i32::from(base_angle) + delta).rem_euclid(360) as u16;
                return QuestAction::NudgeMove {
                    angle_deg: escaped_angle,
                    duration_ms: 950,
                };
            }
        } else {
            self.anchor_pos = Some((cur_x, cur_y, now_ms));
        }

        let dist = f64::from(tx - cur_x).hypot(f64::from(ty - cur_y));
        if dist <= 6.0 {
            base_nudge
        } else {
            QuestAction::NativeWalkTo {
                x_map: tx,
                y_map: ty,
            }
        }
    }
    fn compute_detour_waypoint(cur_x: i32, cur_y: i32, tx: i32, ty: i32, phase: usize) -> (i32, i32) {
        let vx = f64::from(tx - cur_x);
        let vy = f64::from(ty - cur_y);
        let norm = vx.hypot(vy).max(1.0);
        let ux = vx / norm;
        let uy = vy / norm;
        let (dx, dy) = match phase % 6 {
            // 0° (bước thẳng 7 ô về phía đích bằng joystick — thoát ngay trường hợp A* từ chối ô đích xa/mép cổng)
            0 => (ux * 7.0, uy * 7.0),
            // -90° (CCW) — 8 ô vừa tầm phố nội thành tránh rơi lên mái nhà
            1 => (uy * 8.0, -ux * 8.0),
            // +90° (CW)
            2 => (-uy * 8.0, ux * 8.0),
            // -135° (back-left diagonal)
            3 => ((-ux + uy) * 7.0, (-uy - ux) * 7.0),
            // +135° (back-right diagonal)
            4 => ((-ux - uy) * 7.0, (-uy + ux) * 7.0),
            // 180° (step back from wall/corner)
            _ => (-ux * 7.0, -uy * 7.0),
        };
        (
            (cur_x + dx.round() as i32).max(1),
            (cur_y + dy.round() as i32).max(1),
        )
    }

    /// Kiểm tra tọa độ `(map_id, x, y)` có đang bị khóa trong `unwalkable_point_cache` (TTL `90s`) không.
    pub fn is_point_unwalkable(&self, map_id: u32, x: i32, y: i32, now_ms: u64) -> bool {
        self.unwalkable_point_cache
            .get(&(map_id, x, y))
            .is_some_and(|&until| now_ms < until)
    }

    /// Đánh dấu tọa độ `(map_id, x, y)` là không đi được trong `90s` (`UNWALKABLE_POINT_TTL_MS`).
    pub fn mark_unwalkable(&mut self, map_id: u32, x: i32, y: i32, now_ms: u64) {
        self.unwalkable_point_cache
            .insert((map_id, x, y), now_ms.saturating_add(UNWALKABLE_POINT_TTL_MS));
    }

    /// Lấy và xóa thông điệp chẩn đoán gần nhất để `engine_hook.rs` ghi log lên `DeviceLogHub`.
    pub fn take_diagnostic(&mut self) -> Option<String> {
        self.last_diagnostic.take()
    }

    /// Sinh danh sách tọa độ tiếp cận dự phòng dạng xoắn ốc quanh `(tx, ty)` ở bán kính `2 -> 4 -> 6` ô,
    /// ưu tiên các điểm lệch về phía nhân vật `(cur_x, cur_y)` (mặt đường đã đi được).
    pub fn spiral_fallback_candidates(
        cur_x: i32,
        cur_y: i32,
        tx: i32,
        ty: i32,
    ) -> Vec<(i32, i32)> {
        let mut result = Vec::with_capacity(24);
        for radius in [2i32, 4, 6] {
            let mut ring = vec![
                (tx + radius, ty),
                (tx - radius, ty),
                (tx, ty + radius),
                (tx, ty - radius),
                (tx + radius, ty + radius),
                (tx + radius, ty - radius),
                (tx - radius, ty + radius),
                (tx - radius, ty - radius),
            ];
            ring.retain(|&(x, y)| x > 0 && y > 0 && (x != cur_x || y != cur_y));
            ring.sort_by_key(|&(x, y)| (x - cur_x).abs() + (y - cur_y).abs());
            result.extend(ring);
        }
        result
    }

    fn cliff_escape_nudge(&mut self, cur_x: i32, cur_y: i32, tx: i32, ty: i32) -> QuestAction {
        const CLIFF_ANGLES: [i32; 5] = [90, -90, 180, 135, -135];
        let base_angle = match compute_walk_action(cur_x, cur_y, tx, ty) {
            QuestAction::NudgeMove { angle_deg, .. } => i32::from(angle_deg),
            _ => 0,
        };
        let delta = CLIFF_ANGLES[self.escape_phase % CLIFF_ANGLES.len()];
        self.escape_phase = self.escape_phase.wrapping_add(1);
        QuestAction::NudgeMove {
            angle_deg: (base_angle + delta).rem_euclid(360) as u16,
            duration_ms: 700,
        }
    }

    fn pick_clean_target(
        &self,
        map_id: u32,
        cur_x: i32,
        cur_y: i32,
        tx: i32,
        ty: i32,
        now_ms: u64,
    ) -> Option<(i32, i32)> {
        if !self.is_point_unwalkable(map_id, tx, ty, now_ms) {
            return Some((tx, ty));
        }
        // SPEC_22 Long-Range Stepping Stones: khi đích cách > 12 ô và bị A* từ chối (vd vách núi chắn ngang),
        // ưu tiên bước đệm 12 ô về hướng đích (`0°, ±35°, ±70°`) để nhân vật tiếp tục đi vòng mượt thay vì đứng im!
        let dist = (tx - cur_x).abs() + (ty - cur_y).abs();
        if dist > 12 {
            let vx = f64::from(tx - cur_x);
            let vy = f64::from(ty - cur_y);
            let base_rad = vy.atan2(vx);
            for deg in [0.0f64, 35.0, -35.0, 70.0, -70.0] {
                let rad = base_rad + deg.to_radians();
                let sx = (cur_x + (rad.cos() * 12.0).round() as i32).max(1);
                let sy = (cur_y + (rad.sin() * 12.0).round() as i32).max(1);
                if (sx - cur_x).abs() + (sy - cur_y).abs() >= 3
                    && !self.is_point_unwalkable(map_id, sx, sy, now_ms)
                {
                    return Some((sx, sy));
                }
            }
        }
        Self::spiral_fallback_candidates(cur_x, cur_y, tx, ty)
            .into_iter()
            .find(|&(cx, cy)| {
                (cx - cur_x).abs() + (cy - cur_y).abs() >= 2
                    && !self.is_point_unwalkable(map_id, cx, cy, now_ms)
            })
    }

    /// Điều hướng native (`NativeWalkTo`) tích hợp **`UnwalkableTargetRecovery`** (`SPEC_22`):
    /// 1. Phát hiện tức thì `NativeWalkTo` bị game từ chối (`!is_moving` và dịch chuyển `< 2` ô sau `1.2s`),
    ///    khóa tọa độ lỗi vào `unwalkable_point_cache` (TTL `90s`), không spam lại cùng tọa độ.
    /// 2. Khi nhân vật đang ghì sát vách đá -> phát `NudgeMove` (`+90° / -90° / 180°`, `700ms`) thoát vách đá.
    /// 3. Tự chuyển sang điểm tiếp cận xoắn ốc bán kính `2 -> 4 -> 6` ô hướng về phía nhân vật.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_native_step_with_recovery(
        &mut self,
        map_id: u32,
        cur_x: i32,
        cur_y: i32,
        tx: i32,
        ty: i32,
        is_moving: bool,
        now_ms: u64,
    ) -> StepPlan {
        self.unwalkable_point_cache
            .retain(|_, &mut until| now_ms < until);

        if let Some(last_cmd) = self.last_walk_cmd {
            let same_requested_target = self.last_target == Some((map_id, tx, ty))
                || (last_cmd.sent_x == tx && last_cmd.sent_y == ty);
            if last_cmd.map_id != map_id || !same_requested_target {
                self.last_walk_cmd = None;
                self.unwalkable_streak = 0;
            } else {
                let moved_since_cmd =
                    (cur_x - last_cmd.origin_x).abs() + (cur_y - last_cmd.origin_y).abs();
                if moved_since_cmd >= 2 {
                    self.last_walk_cmd = None;
                    self.unwalkable_streak = 0;
                } else if !is_moving {
                    let elapsed = now_ms.saturating_sub(last_cmd.sent_at_ms);
                    if elapsed >= UNWALKABLE_STALL_DETECT_MS {
                        self.mark_unwalkable(map_id, last_cmd.sent_x, last_cmd.sent_y, now_ms);
                        self.unwalkable_streak = self.unwalkable_streak.saturating_add(1);
                        self.last_walk_cmd = None;
                        if self
                            .active_detour
                            .is_some_and(|(dx, dy, _)| dx == last_cmd.sent_x && dy == last_cmd.sent_y)
                        {
                            self.active_detour = None;
                            self.detour_anchor = None;
                        }
                        self.anchor_pos = Some((cur_x, cur_y, now_ms));
                        self.last_diagnostic = Some(format!(
                            "[UnwalkableRecovery] Tọa độ ({},{}) trên Map {} bị chặn — khóa 90s & tự lách hướng (lần {}).",
                            last_cmd.sent_x, last_cmd.sent_y, map_id, self.unwalkable_streak
                        ));
                        // Khi ghì sát vách đá (lần kẹt lẻ: 1, 3, 5...) -> nhích joystick thoát vách đá 700ms trước!
                        if self.unwalkable_streak % 2 == 1 {
                            return StepPlan::Execute(
                                self.cliff_escape_nudge(cur_x, cur_y, tx, ty),
                            );
                        }
                    } else if now_ms > last_cmd.sent_at_ms
                        && ((last_cmd.sent_x == tx && last_cmd.sent_y == ty)
                            || self.active_detour.is_some_and(|(dx, dy, _)| {
                                dx == last_cmd.sent_x && dy == last_cmd.sent_y
                            }))
                    {
                        return StepPlan::WaitObserving {
                            reason: format!(
                                "Chờ game bắt đầu di chuyển tới ({},{}) trên Map {map_id}",
                                last_cmd.sent_x, last_cmd.sent_y
                            ),
                            wait_ms: 150,
                        };
                    }
                }
            }
        }

        let Some((clean_tx, clean_ty)) =
            self.pick_clean_target(map_id, cur_x, cur_y, tx, ty, now_ms)
        else {
            self.anchor_pos = Some((cur_x, cur_y, now_ms));
            return StepPlan::Execute(self.cliff_escape_nudge(cur_x, cur_y, tx, ty));
        };

        let target = (map_id, tx, ty);
        if self.last_target != Some(target) {
            self.last_target = Some(target);
            self.anchor_pos = Some((cur_x, cur_y, now_ms));
            self.escape_phase = 0;
            self.active_detour = None;
            self.detour_anchor = None;
        }

        if let Some((dx, dy, started_ms)) = self.active_detour {
            let dist_detour = (cur_x - dx).abs() + (cur_y - dy).abs();
            if dist_detour <= 3
                || now_ms.saturating_sub(started_ms) >= 2_400
                || self.is_point_unwalkable(map_id, dx, dy, now_ms)
            {
                self.active_detour = None;
                self.detour_anchor = None;
                self.anchor_pos = Some((cur_x, cur_y, now_ms));
            } else {
                let mut detour_stalled = false;
                if let Some((dax, day, dts)) = self.detour_anchor {
                    let dmoved = (cur_x - dax).abs() + (cur_y - day).abs();
                    if dmoved >= 2 {
                        self.detour_anchor = Some((cur_x, cur_y, now_ms));
                    } else if now_ms.saturating_sub(dts) > 1_200 {
                        detour_stalled = true;
                    }
                } else {
                    self.detour_anchor = Some((cur_x, cur_y, now_ms));
                }
                if detour_stalled {
                    self.mark_unwalkable(map_id, dx, dy, now_ms);
                    let phase = self.escape_phase;
                    let (ndx, ndy) =
                        Self::compute_detour_waypoint(cur_x, cur_y, clean_tx, clean_ty, phase);
                    self.escape_phase = self.escape_phase.wrapping_add(1);
                    self.anchor_pos = Some((cur_x, cur_y, now_ms));
                    if phase % 2 == 1 || self.is_point_unwalkable(map_id, ndx, ndy, now_ms) {
                        self.active_detour = None;
                        self.detour_anchor = None;
                        let base_angle = match compute_walk_action(cur_x, cur_y, ndx, ndy) {
                            QuestAction::NudgeMove { angle_deg, .. } => angle_deg,
                            _ => 0,
                        };
                        return StepPlan::Execute(QuestAction::NudgeMove {
                            angle_deg: base_angle,
                            duration_ms: 700,
                        });
                    }
                    self.active_detour = Some((ndx, ndy, now_ms));
                    self.detour_anchor = Some((cur_x, cur_y, now_ms));
                    self.last_walk_cmd = Some(LastWalkCommand {
                        map_id,
                        sent_x: ndx,
                        sent_y: ndy,
                        origin_x: cur_x,
                        origin_y: cur_y,
                        sent_at_ms: now_ms,
                    });
                    return StepPlan::Execute(QuestAction::NativeWalkTo {
                        x_map: ndx,
                        y_map: ndy,
                    });
                }
                self.last_walk_cmd = Some(LastWalkCommand {
                    map_id,
                    sent_x: dx,
                    sent_y: dy,
                    origin_x: cur_x,
                    origin_y: cur_y,
                    sent_at_ms: now_ms,
                });
                return StepPlan::Execute(QuestAction::NativeWalkTo {
                    x_map: dx,
                    y_map: dy,
                });
            }
        }

        if let Some((ax, ay, anchor_ts)) = self.anchor_pos {
            let moved = (cur_x - ax).abs() + (cur_y - ay).abs();
            if moved >= 2 {
                let prev_dist = sq_dist(ax, ay, clean_tx, clean_ty);
                let cur_dist = sq_dist(cur_x, cur_y, clean_tx, clean_ty);
                self.anchor_pos = Some((cur_x, cur_y, now_ms));
                if cur_dist + 4 < prev_dist {
                    self.escape_phase = 0;
                }
            } else if now_ms.saturating_sub(anchor_ts) > 1_500 {
                let phase = self.escape_phase;
                let (ndx, ndy) =
                    Self::compute_detour_waypoint(cur_x, cur_y, clean_tx, clean_ty, phase);
                self.escape_phase = self.escape_phase.wrapping_add(1);
                self.anchor_pos = Some((cur_x, cur_y, now_ms));
                if phase.is_multiple_of(2) || self.is_point_unwalkable(map_id, ndx, ndy, now_ms) {
                    self.active_detour = None;
                    self.detour_anchor = None;
                    let base_angle = match compute_walk_action(cur_x, cur_y, ndx, ndy) {
                        QuestAction::NudgeMove { angle_deg, .. } => angle_deg,
                        _ => 0,
                    };
                    return StepPlan::Execute(QuestAction::NudgeMove {
                        angle_deg: base_angle,
                        duration_ms: 700,
                    });
                }
                self.active_detour = Some((ndx, ndy, now_ms));
                self.detour_anchor = Some((cur_x, cur_y, now_ms));
                self.last_walk_cmd = Some(LastWalkCommand {
                    map_id,
                    sent_x: ndx,
                    sent_y: ndy,
                    origin_x: cur_x,
                    origin_y: cur_y,
                    sent_at_ms: now_ms,
                });
                return StepPlan::Execute(QuestAction::NativeWalkTo {
                    x_map: ndx,
                    y_map: ndy,
                });
            }
        } else {
            self.anchor_pos = Some((cur_x, cur_y, now_ms));
        }

        self.last_walk_cmd = Some(LastWalkCommand {
            map_id,
            sent_x: clean_tx,
            sent_y: clean_ty,
            origin_x: cur_x,
            origin_y: cur_y,
            sent_at_ms: now_ms,
        });
        StepPlan::Execute(QuestAction::NativeWalkTo {
            x_map: clean_tx,
            y_map: clean_ty,
        })
    }

    /// Điều hướng native (`NativeWalkTo`) kèm điểm vòng né vật cản 12 ô giữ trạng thái + `UnwalkableTargetRecovery`.
    pub fn plan_native_step(
        &mut self,
        map_id: u32,
        cur_x: i32,
        cur_y: i32,
        tx: i32,
        ty: i32,
        now_ms: u64,
    ) -> QuestAction {
        match self.plan_native_step_with_recovery(map_id, cur_x, cur_y, tx, ty, false, now_ms) {
            StepPlan::Execute(action) => action,
            _ => {
                if let Some((cx, cy)) = self.pick_clean_target(map_id, cur_x, cur_y, tx, ty, now_ms)
                {
                    QuestAction::NativeWalkTo {
                        x_map: cx,
                        y_map: cy,
                    }
                } else {
                    self.cliff_escape_nudge(cur_x, cur_y, tx, ty)
                }
            }
        }
    }
}

fn global_walkers() -> &'static Mutex<HashMap<u32, AntiStuckWalker>> {
    static GLOBAL_WALKERS: OnceLock<Mutex<HashMap<u32, AntiStuckWalker>>> = OnceLock::new();
    GLOBAL_WALKERS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_anti_stuck_walker_for_test() {
    if let Ok(mut map) = global_walkers().lock() {
        map.clear();
    }
}

fn record_nav_diagnostic_event(pid: u32, message: String) {
    if let Ok(mut map) = global_walkers().lock() {
        map.entry(pid).or_default().last_diagnostic = Some(message);
    }
}

/// Lấy sự kiện chẩn đoán định tuyến (`UnwalkableTargetRecovery` / đổi cạnh Dijkstra) gần nhất cho `pid`.
pub fn take_nav_diagnostic_event(pid: u32) -> Option<String> {
    global_walkers()
        .lock()
        .ok()
        .and_then(|mut map| map.get_mut(&pid).and_then(AntiStuckWalker::take_diagnostic))
}

/// Kiểm tra tọa độ `(x, y)` trên `map_id` có nằm quá gần bất kỳ cổng chuyển map `trap_portal` nào
/// trong bán kính `min_dist_tiles` hay không (`SPEC_23`: đệm an toàn `>= 8` ô khi xoay bãi săn).
pub fn is_near_exit_portal(map_id: u32, x: i32, y: i32, min_dist_tiles: i32) -> bool {
    let catalogs = WorldCatalogs::global();
    let Some(edges) = catalogs.adj.get(&map_id) else {
        return false;
    };
    edges.iter().any(|&idx| {
        let edge = &catalogs.routes[idx];
        edge.route_type == "trap_portal"
            && edge
                .npcs
                .iter()
                .any(|n| (n.x_map - x).abs() + (n.y_map - y).abs() < min_dist_tiles)
    })
}

/// Fine-grid navigation owns recovery; legacy map-specific detours cannot replace its endpoint.
pub fn plan_walk_step(snapshot: &WorldSnapshot, tx: i32, ty: i32) -> StepPlan {
    let Some(target) = (atfarm_contracts::MapCellCoord { x_map:tx,y_map:ty }).mps() else {
        return StepPlan::EscalateUnknown { reason_code:"NAV_COORDINATE_OVERFLOW".into(), detail:"Tọa độ đích không hợp lệ".into() };
    };
    plan_walk_mps(snapshot,target)
}

pub fn next_walk_action(snapshot: &WorldSnapshot, tx: i32, ty: i32) -> QuestAction {
    match plan_walk_step(snapshot,tx,ty) {
        StepPlan::Execute(action) => action,
        _ => QuestAction::ObserveOnly { wait_ms:120 },
    }
}

fn walk_action(point: atfarm_contracts::MpsCoord) -> QuestAction {
    if point.x % 256 == 0 && point.y % 512 == 0 {
        QuestAction::NativeWalkTo { x_map:point.x/256,y_map:point.y/512 }
    } else {
        QuestAction::NativeWalkToMps { x_mps:point.x,y_mps:point.y }
    }
}

#[derive(Debug)]
struct NavigationSession {
    map: u32,
    target: atfarm_contracts::MpsCoord,
    position: atfarm_contracts::MpsCoord,
    progress_at: u64,
    memory: crate::core::terrain::TerrainRouteMemory,
    last_waypoint: Option<atfarm_contracts::MpsCoord>,
    last_dispatch: Option<(atfarm_contracts::MpsCoord, u64)>,
    stats: atfarm_contracts::game_state::NavigationTelemetry,
    engine_leg: Option<EngineLeg>,
}
#[derive(Debug)]
struct EngineLeg {
    started_at: u64,
    retries: u8,
}
type NavigationKey = (String,u32,u64);
fn navigation_sessions() -> &'static Mutex<HashMap<NavigationKey,NavigationSession>> {
    static SESSIONS: OnceLock<Mutex<HashMap<NavigationKey,NavigationSession>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_terrain_navigation_session(device_id: &str) {
    navigation_sessions().lock().unwrap().retain(|(device,_,_),_| device != device_id);
    portal_crossings().lock().unwrap().retain(|(device,_,_),_| device != device_id);
    reset_mount_travel_state(device_id);
}

const MOUNT_VERIFY_WAIT_MS: u64 = 900;
const MOUNT_RETRY_COOLDOWN_MS: u64 = 3_500;
const MOUNT_FORBIDDEN_MAP_BACKOFF_MS: u64 = 30_000;
/// On outdoor/combat maps, a failed mount is often monster hit-stun rather than an indoor ban.
/// Walk on foot toward the safe city / portal, then retry mounting after 10s (or immediately on map change).
const MOUNT_COMBAT_INTERRUPT_BACKOFF_MS: u64 = 10_000;

#[derive(Debug, Default, Clone)]
struct MountTravelState {
    map_id: u32,
    last_attempt_ms: u64,
    consecutive_failures: u8,
    blocked_until_ms: u64,
}

fn mount_travel_store() -> &'static Mutex<HashMap<String, MountTravelState>> {
    static STORE: OnceLock<Mutex<HashMap<String, MountTravelState>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_mount_travel_state(device_id: &str) {
    if let Ok(mut map) = mount_travel_store().lock() {
        map.remove(device_id);
    }
}

/// Read-only RAM check matching `0x00890868`: `KItemList::GetEquipment(0x0A)` (`place == 1`, `y == 10` or `detail == 105`).
pub fn has_horse_equipped(snapshot: &WorldSnapshot) -> bool {
    snapshot
        .bag_items
        .iter()
        .any(|it| it.place == 1 && (it.y == 10 || it.detail == 105))
}

/// Mounts the equipped horse natively (`OperationRequest(0x06, 1, 0)`) before long travel.
/// Respects cooldown and backs off 30s on maps where riding is forbidden (e.g. indoor maps).
pub fn plan_mount_before_move(snapshot: &WorldSnapshot) -> Option<StepPlan> {
    let cur_map = snapshot.map_id?;
    if !has_horse_equipped(snapshot)
        || snapshot.in_combat
        || snapshot.is_meditating
        || snapshot.is_dead
        || snapshot.active_dialog_id.is_some()
        || snapshot.ui_shop_open
        || snapshot.ui_storebox_open
    {
        return None;
    }
    let mut store = mount_travel_store().lock().ok()?;
    let st = store.entry(snapshot.device_id.clone()).or_default();
    if st.map_id != cur_map {
        *st = MountTravelState { map_id: cur_map, ..Default::default() };
    }
    if snapshot.is_mounted {
        st.consecutive_failures = 0;
        st.blocked_until_ms = 0;
        st.last_attempt_ms = 0;
        return None;
    }
    let now_ms = snapshot.captured_at_ms;
    if now_ms < st.blocked_until_ms {
        return None;
    }
    if st.last_attempt_ms > 0 {
        let elapsed = now_ms.saturating_sub(st.last_attempt_ms);
        if elapsed < MOUNT_VERIFY_WAIT_MS {
            return Some(StepPlan::WaitObserving {
                reason: "Đang chờ xác nhận lên ngựa trước khi di chuyển (is_mounted == true)".into(),
                wait_ms: 150,
            });
        }
        if elapsed < MOUNT_RETRY_COOLDOWN_MS {
            return None;
        }
    }
    if st.consecutive_failures >= 2 {
        let backoff = if is_capital_city_safe_map(cur_map) {
            MOUNT_FORBIDDEN_MAP_BACKOFF_MS
        } else {
            MOUNT_COMBAT_INTERRUPT_BACKOFF_MS
        };
        st.blocked_until_ms = now_ms.saturating_add(backoff);
        st.consecutive_failures = 0;
        return None;
    }
    st.last_attempt_ms = now_ms;
    st.consecutive_failures = st.consecutive_failures.saturating_add(1);
    Some(StepPlan::Execute(QuestAction::ToggleHorse))
}

pub fn navigation_stall_reason(snapshot: &WorldSnapshot) -> Option<String> {
    if snapshot.combat_ram.as_ref().is_some_and(|ram|
        ram.coherent && ram.doing == Some(7)) {
        // A native attack ACK supersedes the previous walk. Its old timer must
        // not condemn the next chase after the character finishes attacking.
        navigation_sessions().lock().ok()?.remove(&snapshot.session_identity());
        return None;
    }
    if snapshot.active_dialog_id.is_some() || snapshot.is_meditating { return None; }
    let sessions = navigation_sessions().lock().ok()?;
    let session = sessions.get(&snapshot.session_identity())?;
    if session.engine_leg.is_some() { return None; }
    if snapshot.map_id != Some(session.map) || snapshot.position_mps != Some(session.position)
        || snapshot.captured_at_ms.saturating_sub(session.progress_at) < 4_800 { return None; }
    Some(format!("Terrain navigation không có tiến triển RAM trong 4.8s: Map {}, MPS ({},{}), đích ({},{})",
        session.map,session.position.x,session.position.y,session.target.x,session.target.y))
}

pub fn plan_walk_mps(snapshot: &WorldSnapshot, target: atfarm_contracts::MpsCoord) -> StepPlan {
    let engine_active = navigation_sessions().lock().unwrap()
        .get(&snapshot.session_identity()).is_some_and(|s|
            Some(s.map) == snapshot.map_id && s.target == target && s.engine_leg.is_some());
    if engine_active || snapshot.position_mps.is_some_and(|from|
        (i64::from(from.x)-i64::from(target.x)).abs()
            .max((i64::from(from.y)-i64::from(target.y)).abs())
            > i64::from(crate::core::terrain::WALK_LOOKAHEAD_MPS))
    {
        return plan_engine_walk_mps(snapshot, target);
    }
    if snapshot.is_moving {
        let mut sessions = navigation_sessions().lock().unwrap();
        if let Some(session) = sessions.get_mut(&snapshot.session_identity())
            .filter(|session| Some(session.map) == snapshot.map_id && session.target == target)
        {
            if let Some(position) = snapshot.position_mps.filter(|p| *p != session.position) {
                session.position = position;
                session.progress_at = snapshot.captured_at_ms;
            }
            if session.last_dispatch.is_some_and(|(point, at)|
                snapshot.captured_at_ms >= at
                    && snapshot.captured_at_ms.saturating_sub(session.progress_at) < 2_000
                    && snapshot.position_mps.is_some_and(|from|
                        (i64::from(from.x)-i64::from(point.x)).abs().max(
                            (i64::from(from.y)-i64::from(point.y)).abs()) > 12
                        && snapshot.terrain.as_ref().is_some_and(|terrain|
                            Some(terrain.map_id) == snapshot.map_id
                                && crate::core::terrain::is_navigation_dispatch_clear(terrain,from,point))))
            {
                session.stats.duplicate_walks_suppressed += 1;
                return StepPlan::WaitObserving { reason:"Chờ waypoint đang di chuyển có ACK RAM".into(), wait_ms:120 };
            }
        }
    }
    let destination = checked_terrain_mps_destination(snapshot,target);
    if let Some(detail) = navigation_stall_reason(snapshot) {
        return StepPlan::EscalateUnknown { reason_code:"NAV_TERRAIN_NO_PROGRESS".into(),detail };
    }
    match destination {
        Some(point) => StepPlan::Execute(walk_action(point)),
        None => StepPlan::WaitObserving { reason:"Terrain A*: chưa có đoạn đi và occupancy khả đạt đã xác minh".into(),wait_ms:120 },
    }
}

/// CommonHandler.GameMoveTo root.64 delegates the route to the client.
/// RAM movement renews progress, never the total deadline or dispatch lease.
pub fn plan_engine_walk_mps(snapshot: &WorldSnapshot, target: atfarm_contracts::MpsCoord) -> StepPlan {
    let map = snapshot.map_id.unwrap_or(0);
    if let Err(detail) = crate::game_api::nav::validate_engine_destination(snapshot, map, target) {
        return StepPlan::EscalateUnknown { reason_code: "NAV_DESTINATION_UNVERIFIED".into(), detail };
    }
    let from = snapshot.position_mps.expect("validated position");
    let now = snapshot.captured_at_ms;
    let mut sessions = navigation_sessions().lock().unwrap();
    let session = sessions.entry(snapshot.session_identity()).or_insert_with(|| NavigationSession {
        map, target, position: from, progress_at: now, memory: Default::default(),
        last_waypoint: None, last_dispatch: None, stats: Default::default(), engine_leg: None,
    });
    if session.map != map || session.target != target || session.engine_leg.is_none() {
        *session = NavigationSession {
            map, target, position: from, progress_at: now, memory: Default::default(),
            last_waypoint: None, last_dispatch: None, stats: Default::default(),
            engine_leg: Some(EngineLeg { started_at: now, retries: 0 }),
        };
    }
    let leg = session.engine_leg.as_mut().expect("engine leg initialized");
    if now < leg.started_at || now.saturating_sub(leg.started_at) >= 120_000 {
        return StepPlan::EscalateUnknown { reason_code: "NAVIGATION_TIMEOUT".into(),
            detail: "Client pathfinder did not acknowledge arrival within 120 seconds".into() };
    }
    if from != session.position {
        session.position = from;
        session.progress_at = now;
    }
    let endpoint = crate::game_api::nav::engine_endpoint(target);
    if (i64::from(from.x)-i64::from(endpoint.x)).abs()
        .max((i64::from(from.y)-i64::from(endpoint.y)).abs()) <= 48
    {
        return StepPlan::Completed;
    }
    if session.last_dispatch.is_some() {
        if now.saturating_sub(session.progress_at) < 4_800 {
            session.stats.duplicate_walks_suppressed += 1;
            return StepPlan::WaitObserving {
                reason: "Client pathfinder đang giữ đích; chờ tiến triển RAM".into(), wait_ms: 150 };
        }
        if leg.retries >= 2 {
            return StepPlan::EscalateUnknown { reason_code: "NAVIGATION_STUCK".into(),
                detail: "Client pathfinder stopped progressing after two bounded retries".into() };
        }
        leg.retries += 1;
        session.progress_at = now;
    }
    session.stats.path_plans += 1;
    StepPlan::Execute(QuestAction::NativeNavigateToMps {
        map_id: map, x_mps: target.x, y_mps: target.y,
    })
}

#[derive(Clone)]
struct PortalCrossing {
    map:u32,
    target_map:u32,
    portal:atfarm_contracts::MpsCoord,
    approach:atfarm_contracts::MpsCoord,
    waypoint:Option<atfarm_contracts::MpsCoord>,
    attempted:Vec<atfarm_contracts::MpsCoord>,
    reached_at:Option<u64>,
    started_at:Option<u64>,
    entry:Option<atfarm_contracts::MpsCoord>,
}

fn portal_crossings() -> &'static Mutex<HashMap<NavigationKey,PortalCrossing>> {
    static CROSSINGS:OnceLock<Mutex<HashMap<NavigationKey,PortalCrossing>>> = OnceLock::new();
    CROSSINGS.get_or_init(||Mutex::new(HashMap::new()))
}

pub(crate) fn plan_portal_walk_mps(snapshot:&WorldSnapshot, portal:atfarm_contracts::MpsCoord, target_map:u32) -> StepPlan {
    if crate::data_kb::events::blocked_maps(snapshot).contains(&target_map) {
        return StepPlan::WaitObserving {
            reason: "BLOCKED_BY_EVENT: Không vào bản đồ sự kiện khi chưa có clearance".into(),
            wait_ms: 200,
        };
    }
    if snapshot.map_id == Some(target_map) {
        reset_terrain_navigation_session(&snapshot.device_id);
        return StepPlan::Completed;
    }
    let (Some(from),Some(map),Some(terrain)) = (snapshot.position_mps,snapshot.map_id,snapshot.terrain.as_ref()) else {
        return StepPlan::EscalateUnknown {reason_code:"PORTAL_TERRAIN_UNKNOWN".into(),detail:"Portal crossing lacks RAM position/terrain".into()};
    };
    let mut crossings = portal_crossings().lock().unwrap();
    let cross = crossings.entry(snapshot.session_identity()).or_insert_with(||PortalCrossing {
        map,target_map,portal,approach:from,waypoint:None,attempted:Vec::new(),reached_at:None,started_at:None,entry:None,
    });
    if cross.map!=map || cross.portal!=portal || cross.target_map!=target_map {
        *cross = PortalCrossing {map,target_map,portal,approach:from,waypoint:None,attempted:Vec::new(),reached_at:None,started_at:None,entry:None};
    }
    let distance = |a:atfarm_contracts::MpsCoord,b:atfarm_contracts::MpsCoord|
        (i64::from(a.x)-i64::from(b.x)).abs().max((i64::from(a.y)-i64::from(b.y)).abs());
    if cross.started_at.is_some_and(|at|snapshot.captured_at_ms.saturating_sub(at)>=4_800) {
        return StepPlan::EscalateUnknown {reason_code:"PORTAL_TRANSITION_UNCONFIRMED".into(),
            detail:"Bounded crossing/re-entry completed without expected RAM map_id".into()};
    }
    if let Some(point) = cross.waypoint {
        if distance(from,point)>12 {return plan_walk_mps(snapshot,point);}
        let reached = *cross.reached_at.get_or_insert(snapshot.captured_at_ms);
        if snapshot.captured_at_ms.saturating_sub(reached)<400 {
            return StepPlan::WaitObserving {reason:"CrossPortal: chờ map_id xác nhận sau bước xuyên cổng".into(),wait_ms:100};
        }
        cross.reached_at=None;
        cross.waypoint=None;
    }
    if cross.attempted.is_empty() && distance(from,portal)>32 {
        cross.approach=from;
        return plan_walk_mps(snapshot,portal);
    }
    cross.started_at.get_or_insert(snapshot.captured_at_ms);
    cross.entry.get_or_insert(from);
    if cross.attempted.len()>=4 {
        return StepPlan::EscalateUnknown {reason_code:"PORTAL_TRANSITION_UNCONFIRMED".into(),
            detail:"Two guarded crossing/re-entry rounds without expected RAM map_id".into()};
    }
    // After a forward crossing without ACK, retreat to the observed approach
    // side before crossing again. Each movement keeps the same terrain guard.
    let next = if cross.attempted.len()%2 == 1 {
        cross.entry.filter(|point|crate::core::terrain::is_navigation_segment_clear(terrain,from,*point))
    } else {
        crate::core::terrain::portal_crossing_waypoint(terrain,from,portal,cross.approach,&cross.attempted)
    };
    let Some(point) = next else {
        return StepPlan::EscalateUnknown {reason_code:"PORTAL_TERRAIN_BLOCKED".into(),
            detail:"No verified fine-cell crossing endpoint".into()};
    };
    cross.attempted.push(point);
    cross.waypoint=Some(point);
    plan_walk_mps(snapshot,point)
}

pub fn checked_terrain_mps_destination(
    snapshot: &WorldSnapshot, target: atfarm_contracts::MpsCoord,
) -> Option<atfarm_contracts::MpsCoord> {
    let from = snapshot.position_mps?;
    let map = snapshot.map_id?;
    let mut sessions = navigation_sessions().lock().ok()?;
    let session = sessions.entry(snapshot.session_identity()).or_insert_with(|| NavigationSession {
        map,target,position:from,progress_at:snapshot.captured_at_ms,memory:Default::default(),last_waypoint:None,
        last_dispatch:None,stats:Default::default(),engine_leg:None,
    });
    if session.map != map {
        *session = NavigationSession { map,target,position:from,progress_at:snapshot.captured_at_ms,memory:Default::default(),last_waypoint:None,
            last_dispatch:None,stats:Default::default(),engine_leg:None };
    }
    if session.position != from {
        session.position = from;
        session.progress_at = snapshot.captured_at_ms;
        session.memory.clear_rejections();
    } else if snapshot.captured_at_ms.saturating_sub(session.progress_at) >= 1_500 {
        if let Some(point) = session.last_waypoint { session.memory.reject_waypoint(point); }
        session.last_waypoint = None;
    }
    if session.target != target {
        session.last_waypoint = None;
        session.last_dispatch = None;
    }
    session.target = target;
    session.memory.observe(from);
    let terrain = snapshot.terrain.as_ref().filter(|t| t.map_id == map)?;
    if let Some(point) = session.last_waypoint.filter(|point| {
        let distance = (i64::from(point.x)-i64::from(from.x)).abs()
            .max((i64::from(point.y)-i64::from(from.y)).abs());
        distance > 12 && distance <= i64::from(crate::core::terrain::WALK_LOOKAHEAD_MPS)
            && crate::core::terrain::is_navigation_dispatch_clear(terrain,from,*point)
    }) {
        session.stats.waypoint_cache_hits += 1;
        return Some(point);
    }
    session.stats.path_plans += 1;
    let path = crate::core::terrain::find_path(terrain,from,target,&session.memory)?;
    session.last_waypoint = Some(path.waypoint);
    Some(path.waypoint)
}

pub fn navigation_telemetry(snapshot: &WorldSnapshot) -> Option<atfarm_contracts::game_state::NavigationTelemetry> {
    navigation_sessions().lock().ok()?.get(&snapshot.session_identity()).map(|s|s.stats.clone())
}

pub fn observe_walk_dispatch(snapshot: &WorldSnapshot, action: &QuestAction) {
    let point = match action {
        QuestAction::NativeWalkTo {x_map,y_map} => atfarm_contracts::MapCellCoord{x_map:*x_map,y_map:*y_map}.mps(),
        QuestAction::NativeWalkToMps{x_mps,y_mps} => Some(atfarm_contracts::MpsCoord{x:*x_mps,y:*y_mps}),
        QuestAction::NativeNavigateToMps{x_mps,y_mps,..} => Some(atfarm_contracts::MpsCoord{x:*x_mps,y:*y_mps}),
        _ => None,
    };
    if let Some(point) = point {
        if let Some(s) = navigation_sessions().lock().unwrap().get_mut(&snapshot.session_identity()) {
            s.last_dispatch = Some((point,snapshot.captured_at_ms));
        }
    }
}

/// Final preparation is idempotent for an already checked exact waypoint.
pub fn prepare_terrain_walk(snapshot: &WorldSnapshot, action: QuestAction) -> QuestAction {
    if matches!(action, QuestAction::NativeNavigateToMps { .. }) { return action; }
    let target = match action {
        QuestAction::NativeWalkTo { x_map,y_map } => (atfarm_contracts::MapCellCoord { x_map,y_map }).mps(),
        QuestAction::NativeWalkToMps { x_mps,y_mps } => Some(atfarm_contracts::MpsCoord { x:x_mps,y:y_mps }),
        QuestAction::NudgeMove { angle_deg,.. } => snapshot.position_mps.and_then(|from| {
            let rad = f64::from(angle_deg).to_radians();
            Some(atfarm_contracts::MpsCoord {
                x:from.x.checked_add((rad.cos()*128.0).round() as i32)?,
                y:from.y.checked_sub((rad.sin()*256.0).round() as i32)?,
            })
        }),
        _ => {
            if !matches!(action,QuestAction::ObserveOnly { .. }
                | QuestAction::NativeInviteTeam { .. } | QuestAction::NativeCreateTeam
                | QuestAction::NativeLeaveTeam) {
                navigation_sessions().lock().unwrap().remove(&snapshot.session_identity());
            }
            return action;
        },
    };
    let Some(target) = target else { return QuestAction::ObserveOnly { wait_ms:120 }; };
    if snapshot.position_mps.is_some_and(|from|
        (i64::from(from.x)-i64::from(target.x)).abs()
            .max((i64::from(from.y)-i64::from(target.y)).abs())
            > i64::from(crate::core::terrain::WALK_LOOKAHEAD_MPS))
    {
        return match plan_engine_walk_mps(snapshot, target) {
            StepPlan::Execute(action) => action,
            _ => QuestAction::ObserveOnly { wait_ms: 150 },
        };
    }
    if snapshot.terrain.as_ref().is_some_and(|terrain| Some(terrain.map_id) == snapshot.map_id
        && snapshot.position_mps.is_some_and(|from| {
            let dx = (i64::from(from.x)-i64::from(target.x)).abs();
            let dy = (i64::from(from.y)-i64::from(target.y)).abs();
            dx.max(dy) <= i64::from(crate::core::terrain::WALK_LOOKAHEAD_MPS)
                && crate::core::terrain::is_navigation_dispatch_clear(terrain,from,target)
        })) {
        return if matches!(action,QuestAction::NudgeMove { .. }) { walk_action(target) } else { action };
    }
    checked_terrain_mps_destination(snapshot,target).map(walk_action)
        .unwrap_or(QuestAction::ObserveOnly { wait_ms:120 })
}

fn sq_dist(x1: i32, y1: i32, x2: i32, y2: i32) -> i64 {
    let dx = i64::from(x1 - x2);
    let dy = i64::from(y1 - y2);
    dx * dx + dy * dy
}

pub fn reset_portal_sweeper_for_test(pid: u32) {
    navigation_sessions().lock().unwrap().retain(|(_,p,_),_| *p != pid);
}

const RETURN_CHARM_VERIFY_MS: u64 = 2_500;
const RETURN_CHARM_BACKOFF_MS: u64 = 120_000;
const ROUTE_EDGE_STUCK_MS: u64 = 4_500;
const ROUTE_EDGE_BLACKLIST_MS: u64 = 120_000;

#[derive(Debug, Default)]
struct ReturnCharmState {
    pending: HashMap<(u32, u32), u64>,
    blocked_until: HashMap<(u32, u32), u64>,
}

fn return_charm_state() -> &'static Mutex<ReturnCharmState> {
    static STATE: OnceLock<Mutex<ReturnCharmState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(ReturnCharmState::default()))
}

pub fn reset_return_charm_for_test() {
    if let Ok(mut st) = return_charm_state().lock() {
        *st = ReturnCharmState::default();
    }
}

/// Kiểm tra có được phép kích hoạt `Thổ Địa Phù` trên `(pid, cur_map)` không (`SPEC_16`):
/// Nếu đã thử phù mà sau `2.5s` vẫn chưa đổi bản đồ -> chặn tạm `120s` để chuyển ngay sang Ưu tiên 2.
fn check_and_record_return_charm_attempt(pid: u32, cur_map: u32, now_ms: u64) -> Option<bool> {
    let mut st = return_charm_state().lock().unwrap();
    let key = (pid, cur_map);
    if let Some(&until) = st.blocked_until.get(&key) {
        if now_ms < until {
            return None;
        }
        st.blocked_until.remove(&key);
    }
    if let Some(&started) = st.pending.get(&key) {
        if now_ms.saturating_sub(started) < RETURN_CHARM_VERIFY_MS {
            // Đang chờ game xử lý dịch chuyển phù (<= 2.5s)
            return Some(false);
        }
        // Quá 2.5s vẫn ở nguyên map -> map cấm phù hoặc server từ chối -> chuyển ngay sang Priority 2
        st.pending.remove(&key);
        st.blocked_until
            .insert(key, now_ms.saturating_add(RETURN_CHARM_BACKOFF_MS));
        return None;
    }
    st.pending.insert(key, now_ms);
    Some(true)
}

#[derive(Debug, Clone)]
struct EdgeProgressEntry {
    edge_key: (u32, u32, String),
    best_dist_sq: i64,
    last_closer_ms: u64,
    escape_step: usize,
    escape_rounds: u8,
}

#[derive(Debug, Default)]
struct RouteEdgeFallbackState {
    active: HashMap<u32, EdgeProgressEntry>,
    excluded_until: HashMap<(u32, u32, u32, String), u64>,
}

fn route_edge_fallback() -> &'static Mutex<RouteEdgeFallbackState> {
    static STATE: OnceLock<Mutex<RouteEdgeFallbackState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(RouteEdgeFallbackState::default()))
}

pub fn reset_route_fallback_for_test() {
    if let Ok(mut st) = route_edge_fallback().lock() {
        *st = RouteEdgeFallbackState::default();
    }
}

fn active_excluded_edges(pid: u32, now_ms: u64) -> Vec<(u32, u32, String)> {
    let mut st = route_edge_fallback().lock().unwrap();
    st.excluded_until.retain(|_, until| now_ms < *until);
    st.excluded_until
        .keys()
        .filter(|(p, _, _, _)| *p == pid)
        .map(|(_, s, d, rt)| (*s, *d, rt.clone()))
        .collect()
}

/// Chủ động đưa cạnh xuất bản đồ hiện tại vào blacklist 120s (dùng khi bị kẹt địa hình hoặc SPATIAL_STUCK_L4).
/// Trả về `true` nếu đã blacklist được 1 cạnh và còn lối thoát dự phòng tới `target_map_id`.
pub fn trigger_edge_fallback_on_stuck(snapshot: &WorldSnapshot, target_map_id: u32) -> bool {
    let Some(cur_map) = snapshot.map_id else {
        return false;
    };
    if cur_map == target_map_id {
        return false;
    }
    let now_ms = snapshot.captured_at_ms;
    let allow_paid_xaphu =
        can_afford_xaphu(snapshot.level, cash_balance(snapshot)) && !is_xaphu_insufficient_gold_dialog(snapshot);
    let mut excluded = active_excluded_edges(snapshot.pid, now_ms);
    let active_key = {
        let st = route_edge_fallback().lock().unwrap();
        st.active
            .get(&snapshot.pid)
            .filter(|e| e.edge_key.0 == cur_map)
            .map(|e| e.edge_key.clone())
    };
    let Some(edge_key) = active_key else {
        return false;
    };
    // Không bao giờ blacklist cạnh Sứ giả môn phái (về môn phái miễn phí trong thành) vì sự cố kẹt góc phố
    if edge_key.2 == "faction_envoy" {
        return false;
    }
    if !excluded.contains(&edge_key) {
        excluded.push(edge_key.clone());
    }
    let catalogs = WorldCatalogs::global();
    let alt_exists = catalogs
        .find_shortest_path_for_snapshot(snapshot, target_map_id, allow_paid_xaphu, &excluded)
        .is_some();
    if !alt_exists {
        return false;
    }
    let mut st = route_edge_fallback().lock().unwrap();
    st.excluded_until.insert(
        (snapshot.pid, edge_key.0, edge_key.1, edge_key.2),
        now_ms.saturating_add(ROUTE_EDGE_BLACKLIST_MS),
    );
    st.active.remove(&snapshot.pid);
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EdgeStuckOutcome {
    Progressing,
    RockEscape(QuestAction),
    BlacklistAndReroute,
    UnreachableNoAlternate,
}

fn evaluate_edge_progress(
    pid: u32,
    edge_key: (u32, u32, String),
    cur_pos: (i32, i32),
    hop_pos: (i32, i32),
    now_ms: u64,
    has_alternate_route: bool,
) -> EdgeStuckOutcome {
    let (cur_x, cur_y) = cur_pos;
    let (hx, hy) = hop_pos;
    let d2 = sq_dist(cur_x, cur_y, hx, hy);
    let mut st = route_edge_fallback().lock().unwrap();
    let entry = st.active.entry(pid).or_insert_with(|| EdgeProgressEntry {
        edge_key: edge_key.clone(),
        best_dist_sq: d2,
        last_closer_ms: now_ms,
        escape_step: 0,
        escape_rounds: 0,
    });
    if entry.edge_key != edge_key {
        *entry = EdgeProgressEntry {
            edge_key,
            best_dist_sq: d2,
            last_closer_ms: now_ms,
            escape_step: 0,
            escape_rounds: 0,
        };
        return EdgeStuckOutcome::Progressing;
    }
    // Cải thiện khoảng cách rõ rệt (>= 2 ô gần đích hơn) -> reset đồng hồ kẹt
    if d2 + 4 < entry.best_dist_sq {
        entry.best_dist_sq = d2;
        entry.last_closer_ms = now_ms;
        entry.escape_step = 0;
        entry.escape_rounds = 0;
        return EdgeStuckOutcome::Progressing;
    }
    if now_ms.saturating_sub(entry.last_closer_ms) < ROUTE_EDGE_STUCK_MS {
        return EdgeStuckOutcome::Progressing;
    }
    // Kẹt > 4.5 giây không tiến gần điểm chuyển bản đồ:
    // Sau 2 vòng lách đá mà còn lối thoát thay thế -> blacklist cạnh này 120s và đổi sang cạnh dự phòng ngay!
    // Nếu không có lối thoát thay thế và đã thử 3 vòng lách đá -> báo UnreachableNoAlternate để bàn giao sạch (không treo vô hạn!).
    if entry.escape_rounds >= 2 && has_alternate_route {
        let key_to_ban = entry.edge_key.clone();
        st.excluded_until.insert(
            (pid, key_to_ban.0, key_to_ban.1, key_to_ban.2),
            now_ms.saturating_add(ROUTE_EDGE_BLACKLIST_MS),
        );
        st.active.remove(&pid);
        return EdgeStuckOutcome::BlacklistAndReroute;
    }
    if entry.escape_rounds >= 3 && !has_alternate_route {
        st.active.remove(&pid);
        return EdgeStuckOutcome::UnreachableNoAlternate;
    }
    const ESCAPE_OFFSETS: [i32; 5] = [90, -90, 135, -135, 180];
    let base_angle = match compute_walk_action(cur_x, cur_y, hx, hy) {
        QuestAction::NudgeMove { angle_deg, .. } => i32::from(angle_deg),
        _ => 0,
    };
    let delta = ESCAPE_OFFSETS[entry.escape_step % ESCAPE_OFFSETS.len()];
    let angle_deg = (base_angle + delta).rem_euclid(360) as u16;
    entry.escape_step = entry.escape_step.wrapping_add(1);
    entry.escape_rounds = entry.escape_rounds.saturating_add(1);
    entry.last_closer_ms = now_ms;
    EdgeStuckOutcome::RockEscape(QuestAction::NudgeMove {
        angle_deg,
        duration_ms: 700,
    })
}

fn match_route_dialog_option(snapshot: &WorldSnapshot, edge: &MapRouteEdge) -> Option<u8> {
    if crate::data_kb::route_dialogs::rule(edge.source_map_id, edge.target_map_id).is_some() {
        return crate::game_api::dialog::reviewed_route_option(snapshot, edge);
    }
    if edge.route_type == "faction_envoy" {
        // The same exact rule must authorize the eventual native MsgSel dispatch.
        return crate::game_api::dialog::faction_envoy_option(snapshot, edge);
    }
    let norm_target = normalize_quiz_text(&edge.target_map_name);
    if !norm_target.is_empty() {
        if let Some(pos) = snapshot.dialog_options.iter().position(|opt| {
            let norm_opt = normalize_quiz_text(opt);
            norm_opt.contains(&norm_target)
        }) {
            return Some(pos as u8);
        }
    }
    if edge.route_type == "xaphu" {
        for kw in [
            "phụng mệnh hạ sơn",
            "hạ sơn",
            "xuống núi",
            "rời khỏi sư môn",
            "rời khỏi môn phái",
        ] {
            if let Some(pos) = snapshot
                .dialog_options
                .iter()
                .position(|opt| normalize_quiz_text(opt).contains(kw))
            {
                return Some(pos as u8);
            }
        }
    }
    // Chỉ tra theo `sel_indices` khi hộp thoại đang mở ĐÚNG là menu dịch chuyển tương ứng
    // (Xa phu / Sứ giả môn phái / đệ tử dẫn xuống núi) — tuyệt đối không bấm mù hộp thoại NPC lạ!
    let dialog_matches_route_npc = match edge.route_type.as_str() {
        "xaphu" => is_xaphu_dialog(snapshot) || is_sect_exit_dialog(snapshot),
        "faction_envoy" => is_faction_envoy_dialog(snapshot),
        _ => false,
    };
    if !dialog_matches_route_npc {
        return None;
    }
    let sect_slot = snapshot
        .sect_id
        .map(|s| s as usize)
        .filter(|&i| i < edge.sel_indices.len())
        .unwrap_or(0);
    if let Some(first_chain) = edge.sel_indices.get(sect_slot).or_else(|| edge.sel_indices.first()) {
        let first_num = first_chain
            .split(',')
            .find(|p| !p.trim().is_empty())
            .and_then(|p| p.trim().parse::<usize>().ok());
        if let Some(one_based) = first_num {
            if one_based > 0 && one_based <= snapshot.dialog_options.len() {
                return Some((one_based - 1) as u8);
            }
        }
    }
    None
}

/// Ánh xạ tên thành thị trong menu Xa phu sang `map_id` chuẩn của KHT2 Mobile.
pub fn resolve_xaphu_option_map_id(opt: &str) -> Option<u32> {
    let norm = normalize_quiz_text(opt);
    if norm.contains("tuyền châu") {
        Some(100)
    } else if norm.contains("dương châu") {
        Some(150)
    } else if norm.contains("biện kinh") {
        Some(200)
    } else if norm.contains("thành đô") {
        Some(300)
    } else if norm.contains("tương dương") {
        Some(350)
    } else if norm.contains("đại lý") {
        Some(400)
    } else if norm.contains("phụng tường") {
        Some(500)
    } else {
        None
    }
}

/// Nhận diện hộp thoại Xa phu (dịch chuyển thành thị) để tuyệt đối không đẩy vào `NpcQuizSolver`
/// và không gây kẹt `NAV_UNKNOWN_ROUTE_DIALOG` (SPEC_13).
pub fn is_xaphu_dialog(snapshot: &WorldSnapshot) -> bool {
    let Some(did) = snapshot.active_dialog_id else {
        return false;
    };
    if !(DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
        return false;
    }
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("nhanh chóng đưa ngươi đến thành thị khác")
        || text.contains("đưa ngươi đến thành thị")
        || text.contains("xa phu")
        || text.contains("muốn đi đâu")
    {
        return true;
    }
    let city_hits = snapshot
        .dialog_options
        .iter()
        .filter(|o| resolve_xaphu_option_map_id(o).is_some())
        .count();
    city_hits >= 2
}

/// Nhận diện hộp thoại `Sứ giả môn phái` / `Tiếp dẫn môn phái` dùng cho định tuyến về/sang môn phái (`SPEC_17`).
pub fn is_faction_envoy_dialog(snapshot: &WorldSnapshot) -> bool {
    let Some(did) = snapshot.active_dialog_id else {
        return false;
    };
    if !(DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
        return false;
    }
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("sứ giả môn phái")
        || text.contains("tiếp dẫn môn phái")
        || text.contains("đại môn phái")
        || text.contains("đến môn phái nào")
    {
        return true;
    }
    snapshot.dialog_options.iter().any(|o| {
        let n = normalize_quiz_text(o);
        n.contains("về sư môn") || n.contains("về môn phái") || n.contains("về bổn phái")
    })
}

/// Nhận diện hộp thoại đệ tử gác núi đưa xuống thành (ví dụ `Mạc Thu Phong` Võ Đang -> Tương Dương:
/// `"Sư đệ muốn lẻn ra ngoài chơi?"` / `"Đệ phụng mệnh hạ sơn"`).
pub fn is_sect_exit_dialog(snapshot: &WorldSnapshot) -> bool {
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("mạc thu phong")
        || text.contains("xuống núi")
        || text.contains("hạ sơn")
        || text.contains("lẻn ra ngoài chơi")
        || text.contains("ra ngoài chơi")
    {
        return true;
    }
    snapshot.dialog_options.iter().any(|o| {
        let n = normalize_quiz_text(o);
        n.contains("xuống núi")
            || n.contains("phụng mệnh hạ sơn")
            || n.contains("hạ sơn")
            || n.contains("rời khỏi sư môn")
    })
}

/// Nhận diện hộp thoại Chưởng môn / Sư phụ Sư Môn (ví dụ `Tử Hạc chân nhân: Tìm Bần đạo có việc gì?`)
/// để các plugin khác (`MainQuest` / `SideQuest`) tự đóng sạch thay vì đẩy sang `NpcQuizSolver` (`SPEC_17`).
pub fn is_sumon_master_dialog(snapshot: &WorldSnapshot) -> bool {
    if snapshot.active_dialog_id.is_none() || is_sect_exit_dialog(snapshot) {
        return false;
    }
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("tử hạc chân nhân")
        || text.contains("tìm bần đạo có việc gì")
        || text.contains("độ cống hiến sư môn")
    {
        return true;
    }
    snapshot.dialog_options.iter().any(|o| {
        let n = normalize_quiz_text(o);
        n.contains("cống hiến cho sư môn")
            || n.contains("tra xem độ cống hiến")
            || n.contains("nhiệm vụ sư môn")
    })
}

/// Trả về `true` nếu hộp thoại hiện tại phục vụ định tuyến (`Thần hành bí phổ` / `Xa phu` / `Sứ giả môn phái` / cổng `Vận Tiêu`).
pub fn is_routing_dialog(snapshot: &WorldSnapshot) -> bool {
    is_than_hanh_dialog(snapshot)
        || is_xaphu_dialog(snapshot)
        || is_faction_envoy_dialog(snapshot)
        || is_sect_exit_dialog(snapshot)
        || crate::data_kb::events::is_pk_event_gate(snapshot)
}

/// Tìm lựa chọn thoát hộp thoại an toàn nếu có trong `KUiMsgSel`:
/// - Tầng 1: các nút đóng tường minh (`Kết thúc đối thoại`, `Không đi đâu cả`, `Rời khỏi`, `Cáo từ`...).
/// - Tầng 2 (`SPEC_17`): Trên JX2 Mobile, `KUiMsgSel` là modal không có nút `X` và không đóng bằng ESC/Back/chạm ngoài;
///   khi hộp thoại Chưởng môn (`Tử Hạc chân nhân`) không có nút thoát tường minh, chọn nút truy vấn chỉ-đọc vô hại
///   (`"Ta muốn tra xem độ cống hiến"` / `"Ta muốn tìm hiểu độ cống hiến"`) để chuyển sang 1 trang thoại thông báo
///   `KUiInformation2` rồi chạm đóng sạch trong `< 0.5s` (0 tác dụng phụ, 0 click mù).
pub fn find_safe_dismiss_option(snapshot: &WorldSnapshot) -> Option<u8> {
    if let Some(index) = crate::game_api::dialog::sumon_dismiss_option(snapshot) {
        return Some(index);
    }
    let did = snapshot.active_dialog_id?;
    if !(DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
        return None;
    }
    let visible_count = did
        .saturating_sub(DIALOG_ID_MSGSEL_BASE)
        .max(snapshot.dialog_options.len() as u32)
        .max(1) as usize;
    let visible_opts = &snapshot.dialog_options[..snapshot.dialog_options.len().min(visible_count)];
    for dismiss in [
        "kết thúc đối thoại",
        "không đi đâu cả",
        "không có việc gì",
        "cáo từ",
        "rời khỏi",
        "tạm biệt",
        "không có gì",
        "không cần",
        "để sau",
        "suy nghĩ lại",
        "quay lại",
        "vấn an chân nhân",
        "đã hiểu",
        "ta đã hiểu",
        "biết rồi",
        "đóng",
    ] {
        if let Some(idx) = visible_opts.iter().position(|o| {
            !crate::missions::kht2::common::npc_quiz_solver::is_hard_forbidden_dialog_option(o)
                && normalize_quiz_text(o).contains(dismiss)
        }) {
            return Some(idx as u8);
        }
    }
    // Tầng 2: Lựa chọn truy vấn chỉ-đọc vô hại cho hộp thoại Chưởng môn không có nút thoát (3 nút Tử Hạc chân nhân)
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    if text.contains("tử hạc")
        || text.contains("bần đạo")
        || text.contains("sư môn")
        || text.contains("chưởng môn")
        || text.is_empty()
    {
        for readonly_exit in ["tra xem độ cống hiến", "tìm hiểu độ cống hiến"] {
            if let Some(idx) = visible_opts.iter().position(|o| {
                !crate::missions::kht2::common::npc_quiz_solver::is_hard_forbidden_dialog_option(o)
                    && normalize_quiz_text(o).contains(readonly_exit)
            }) {
                return Some(idx as u8);
            }
        }
    }
    None
}

/// Trả về `true` nếu lựa chọn thoát tại `option_index` là nhánh truy vấn chỉ-đọc sẽ mở 1 trang `KUiInformation2`
/// cần thêm 1 nhịp chạm `talk_advance_area` ngay sau đó để khép hoàn toàn trong 1 tick (`SPEC_17`).
pub fn dismiss_option_opens_info_page(snapshot: &WorldSnapshot, option_index: u8) -> bool {
    snapshot
        .dialog_options
        .get(usize::from(option_index))
        .map(|o| {
            let n = normalize_quiz_text(o);
            n.contains("tra xem độ cống hiến") || n.contains("tìm hiểu độ cống hiến")
        })
        .unwrap_or(false)
}

/// Kiểm tra hộp thoại đang mở có thuộc một NPC KHÁC rõ ràng so với `target_npc_name` hay không (`SPEC_17`).
/// Ví dụ: đang cần gặp `Triệu Diên Niên(Tống)` nhưng `dialog_text` mở đầu bằng `"Tử Hạc chân nhân: ..."` -> `true`.
pub fn dialog_is_foreign_to_npc(snapshot: &WorldSnapshot, target_npc_name: &str) -> bool {
    let Some(ref raw_text) = snapshot.dialog_text else {
        return false;
    };
    let Some((raw_speaker, _)) = raw_text.split_once(':') else {
        return false;
    };
    let speaker = normalize_quiz_text(raw_speaker);
    if speaker.is_empty() || speaker.len() > 48 {
        return false;
    }
    let base_target = target_npc_name
        .split('(')
        .next()
        .unwrap_or(target_npc_name)
        .trim();
    let norm_target = normalize_quiz_text(base_target);
    if norm_target.is_empty() {
        return false;
    }
    !(speaker == norm_target || speaker.contains(&norm_target) || norm_target.contains(&speaker))
}

/// Xử lý thoát / chuyển tiếp an toàn khi hộp thoại Xa phu đang mở (`SPEC_13`):
/// 1. Nếu `target_map_id` có mặt trực tiếp trong menu -> chọn ngay.
/// 2. Nếu có dòng thoát (`Không đi đâu cả` / `Rời khỏi` / `Cáo từ`) và đích không cần Xa phu -> bấm thoát.
/// 3. Nếu cần tới `target_map_id` khác bản đồ hiện tại -> chọn thành trung chuyển có đường ngắn nhất tới đích.
/// 4. Nếu đã ở đúng bản đồ đích hoặc không có mục đích phù hợp -> bấm dòng thoát hoặc nhích 1 bước `NativeWalkTo` để đóng menu.
pub fn plan_xaphu_dialog_escape(
    snapshot: &WorldSnapshot,
    target_map_id: Option<u32>,
) -> Option<StepPlan> {
    if !is_xaphu_dialog(snapshot) {
        return None;
    }
    let did = snapshot.active_dialog_id?;
    let cur_map = snapshot.map_id.unwrap_or(0);
    let catalogs = WorldCatalogs::global();

    let paid_dialog_broke =
        is_xaphu_paid_dialog(snapshot) && snapshot.gold.is_some_and(|g| g < PAID_XAPHU_COST_DONG);
    let click_stalled =
        check_xaphu_city_click_stalled(snapshot.pid, cur_map, snapshot.captured_at_ms);
    if paid_dialog_broke || is_xaphu_insufficient_gold_dialog(snapshot) || click_stalled {
        lock_paid_xaphu_until_affordable(snapshot.pid);
    }

    // 1. Khớp trực tiếp thành đích trong menu Xa phu (chỉ chọn nếu đủ ngân sách Xa phu!)
    let allow_paid_xaphu = can_afford_xaphu(snapshot.level, cash_balance(snapshot))
        && !paid_dialog_broke
        && !is_xaphu_insufficient_gold_dialog(snapshot)
        && !is_paid_xaphu_locked(snapshot.pid, snapshot.gold);
    if allow_paid_xaphu {
        if let Some(tmap) = target_map_id.filter(|&m| m != cur_map) {
            if let Some(idx) = snapshot
                .dialog_options
                .iter()
                .position(|o| resolve_xaphu_option_map_id(o) == Some(tmap))
            {
                record_xaphu_city_click(snapshot.pid, cur_map, snapshot.captured_at_ms);
                return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                    dialog_id: did,
                    option_index: idx as u8,
                }));
            }
        }
    }

    let find_dismiss = || -> Option<u8> {
        for dismiss in [
            "không đi đâu cả",
            "kết thúc đối thoại",
            "cáo từ",
            "rời khỏi",
            "không cần",
            "đóng",
        ] {
            if let Some(idx) = snapshot
                .dialog_options
                .iter()
                .position(|o| normalize_quiz_text(o).contains(dismiss))
            {
                return Some(idx as u8);
            }
        }
        None
    };

    // 2. Nếu đã ở đúng map, chưa cần dịch chuyển, hoặc không đủ tiền đi Xa phu -> đóng hộp thoại sạch
    if target_map_id.is_none() || target_map_id == Some(cur_map) || !allow_paid_xaphu {
        clear_xaphu_city_click(snapshot.pid);
        if let Some(idx) = find_dismiss() {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: idx,
            }));
        }
        // Nếu khung 6 nút Xa phu (6 thành) che nút thứ 7 ("Không đi đâu cả") phía dưới thanh cuộn
        // mà bản đọc cũ chưa chứa chuỗi nút 7 -> cuộn đáy và bấm slot 6!
        if snapshot.dialog_options.len() >= 6 {
            return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: 6,
            }));
        }
        if let (Some(cx), Some(cy)) = (snapshot.pos_x, snapshot.pos_y) {
            return Some(StepPlan::Execute(QuestAction::NativeWalkTo {
                x_map: cx + 1,
                y_map: cy,
            }));
        }
        return None;
    }

    // 3. Nếu đang cần đi `tmap` khác `cur_map`:
    //    Ưu tiên bấm dòng thoát nếu map hiện tại có tuyến không phải Xa phu (ví dụ Sứ giả môn phái / Portal)
    //    nhưng nếu menu không có dòng thoát (như KUiMsgSel 3 dòng ở Tương Dương), chọn thành trung chuyển
    //    có tổng chi phí tới `tmap` thấp nhất (miễn phí cho Lv <= 15)!
    let tmap = target_map_id?;
    if let Some(idx) = find_dismiss() {
        return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
            dialog_id: did,
            option_index: idx,
        }));
    }

    let mut best_transit: Option<(u32, u8)> = None;
    for (idx, opt) in snapshot.dialog_options.iter().enumerate() {
        let Some(opt_map) = resolve_xaphu_option_map_id(opt) else {
            continue;
        };
        if opt_map == cur_map {
            continue;
        }
        let remaining_paid = if snapshot.level.is_some_and(|level| level > 0 && level < xaphu_fare().paid_min_level) {
            16
        } else {
            cash_balance(snapshot)?.checked_sub(xaphu_fare().cost_cash)? / xaphu_fare().cost_cash
        }.min(16);
        if let Some((cost, _)) = catalogs.find_budgeted_path(
            opt_map, tmap, snapshot.level, snapshot.sect_id, true, &[], None, Some(remaining_paid),
        ) {
            if best_transit.map(|(best_c, _)| cost < best_c).unwrap_or(true) {
                best_transit = Some((cost, idx as u8));
            }
        }
    }
    if let Some((_, opt_idx)) = best_transit {
        return Some(StepPlan::Execute(QuestAction::SelectDialogOption {
            dialog_id: did,
            option_index: opt_idx,
        }));
    }

    if let (Some(cx), Some(cy)) = (snapshot.pos_x, snapshot.pos_y) {
        return Some(StepPlan::Execute(QuestAction::NativeWalkTo {
            x_map: cx + 1,
            y_map: cy,
        }));
    }
    None
}

/// Điều hướng khép kín từ vị trí hiện tại trong RAM tới `(target_map_id, target_npc_name)`.
pub fn navigate_to_npc(
    snapshot: &WorldSnapshot,
    target_map_id: u32,
    target_npc_name: &str,
    fallback_coords: Option<(i32, i32)>,
) -> NavOutcome {
    navigate_to_npc_with_util(snapshot, target_map_id, target_npc_name, fallback_coords, None)
}

/// Điều hướng khép kín có xét tiện ích (`use_return_charm` — Ưu tiên 1 dùng Thổ Địa Phù / Hồi Thành Phù)
/// và ngân sách Xa phu (`Lv > 15 && gold < 300 đồng` tự động chạy bộ qua `trap_portal` ngắn nhất, `SPEC_14`).
pub fn navigate_to_npc_with_util(
    snapshot: &WorldSnapshot,
    target_map_id: u32,
    target_npc_name: &str,
    fallback_coords: Option<(i32, i32)>,
    util: Option<&InstanceUtilityConfig>,
) -> NavOutcome {
    if crate::data_kb::events::is_pk_event_gate(snapshot) {
        return NavOutcome::Plan(StepPlan::EscalateUnknown {
            reason_code: "BLOCKED_BY_EVENT".into(),
            detail: "Vận Tiêu yêu cầu chọn phe PK; không chọn bất kỳ dòng nào".into(),
        });
    }
    if crate::data_kb::events::blocked_maps(snapshot).contains(&target_map_id) {
        return NavOutcome::Plan(StepPlan::WaitObserving {
            reason: "BLOCKED_BY_EVENT: Chưa xác minh bản đồ nhiệm vụ an toàn".into(),
            wait_ms: 200,
        });
    }
    let Some(cur_map) = snapshot.map_id else {
        return NavOutcome::NoRoute("Chưa đọc được map_id từ RAM".to_string());
    };
    let (Some(cur_x), Some(cur_y)) = (snapshot.pos_x, snapshot.pos_y) else {
        return NavOutcome::NoRoute("Chưa đọc được tọa độ pos_x/pos_y từ RAM".to_string());
    };
    if snapshot.active_dialog_id.is_none()
        && snapshot.is_moving
        && !movement_is_stalled(
            snapshot,
            cur_map,
            (cur_x, cur_y),
            target_map_id,
            target_npc_name,
        )
    {
        let engine_target = navigation_sessions().lock().unwrap()
            .get(&snapshot.session_identity())
            .filter(|s| s.map == cur_map && s.engine_leg.is_some())
            .map(|s| s.target);
        if let Some(target) = engine_target {
            match plan_engine_walk_mps(snapshot, target) {
                StepPlan::Completed => {}
                plan => return NavOutcome::Plan(plan),
            }
        }
        let far_on_same_map = cur_map == target_map_id
            && fallback_coords
                .or_else(|| {
                    WorldCatalogs::global()
                        .find_npc_on_map(target_map_id, target_npc_name)
                        .map(|n| (n.x_map, n.y_map))
                })
                .is_some_and(|(tx, ty)| sq_dist(cur_x, cur_y, tx, ty) >= 36);
        if cur_map != target_map_id || far_on_same_map {
            if let Some(mount_plan) = plan_mount_before_move(snapshot) {
                return NavOutcome::Plan(mount_plan);
            }
        }
        return NavOutcome::Plan(StepPlan::WaitObserving {
            reason: format!("Đang di chuyển tới {target_npc_name} (Map {target_map_id})"),
            wait_ms: 150,
        });
    }

    let catalogs = WorldCatalogs::global();

    // 1. Đã ở đúng bản đồ đích
    if cur_map == target_map_id {
        if is_xaphu_dialog(snapshot) {
            if let Some(escape_plan) = plan_xaphu_dialog_escape(snapshot, Some(target_map_id)) {
                return NavOutcome::Plan(escape_plan);
            }
        }
        if let Some(did) = snapshot.active_dialog_id {
            if dialog_is_foreign_to_npc(snapshot, target_npc_name) {
                return NavOutcome::Plan(StepPlan::CloseDialog {
                    dialog_id: did,
                    reason: format!(
                        "Đóng hộp thoại lạ không thuộc '{target_npc_name}' trên Map {cur_map}"
                    ),
                });
            }
            if find_live_dialog_npc(snapshot, target_npc_name).is_some()
                && !acknowledge_exact_npc_dialog(snapshot, target_npc_name)
            {
                return NavOutcome::Plan(StepPlan::EscalateUnknown {
                    reason_code: "NAV_EXACT_NPC_DIALOG_UNVERIFIED".into(),
                    detail: format!("Chưa xác minh MsgSel thuộc '{target_npc_name}'; không xóa giới hạn thử lại"),
                });
            }
            return NavOutcome::ArrivedDialogOpen(did);
        }
        if snapshot.ui_storebox_open {
            return NavOutcome::ArrivedDialogOpen(0);
        }
        if find_live_dialog_npc(snapshot, target_npc_name).is_none() {
            if let Some((x, y)) = fallback_coords.filter(|&(x, y)| sq_dist(cur_x, cur_y, x, y) <= 4) {
                if let Some(plan) = ambiguous_npc_interaction(snapshot, catalogs, cur_map, target_npc_name, x, y) {
                    return NavOutcome::Plan(plan);
                }
            }
        }
        let coords = find_live_dialog_npc(snapshot, target_npc_name)
            .map(|npc| (npc.pos_x, npc.pos_y)).or_else(|| catalogs
            .find_npc_on_map(target_map_id, target_npc_name)
            .map(|n| (n.x_map, n.y_map)))
            .or(fallback_coords);
        let Some((tx, ty)) = coords else {
            return NavOutcome::NoRoute(format!(
                "Không có tọa độ cho NPC '{target_npc_name}' tại Map {target_map_id}"
            ));
        };
        if find_live_dialog_npc(snapshot, target_npc_name).is_some() || sq_dist(cur_x, cur_y, tx, ty) <= 4 {
            if let Some(plan) = ambiguous_npc_interaction(snapshot, catalogs, cur_map, target_npc_name, tx, ty) {
                return NavOutcome::Plan(plan);
            }
            return NavOutcome::Plan(StepPlan::EscalateUnknown {
                reason_code: "NAV_EXACT_NPC_IDENTITY_MISSING".into(),
                detail: "Không có NPC Kind 6/dwID đã đọc; không dùng nearest/canvas fallback".into(),
            });
        }
        if sq_dist(cur_x, cur_y, tx, ty) >= 36 {
            if let Some(mount_plan) = plan_mount_before_move(snapshot) {
                return NavOutcome::Plan(mount_plan);
            }
        }
        return NavOutcome::Plan(plan_walk_step(snapshot, tx, ty));
    }

    // 2. Khác bản đồ -> kiểm tra ngân sách Xa phu & Ưu tiên 1 (Thổ Địa Phù / Hồi Thành Phù)
    let paid_dialog_broke = is_xaphu_dialog(snapshot)
        && is_xaphu_paid_dialog(snapshot)
        && snapshot.gold.is_some_and(|g| g < PAID_XAPHU_COST_DONG);
    let click_stalled = is_xaphu_dialog(snapshot)
        && check_xaphu_city_click_stalled(snapshot.pid, cur_map, snapshot.captured_at_ms);
    if is_xaphu_insufficient_gold_dialog(snapshot) || paid_dialog_broke || click_stalled {
        lock_paid_xaphu_until_affordable(snapshot.pid);
    }
    if snapshot.active_dialog_id.is_none() {
        clear_xaphu_city_click(snapshot.pid);
    }
    let allow_paid_xaphu = can_afford_xaphu(snapshot.level, cash_balance(snapshot))
        && !paid_dialog_broke
        && !is_xaphu_insufficient_gold_dialog(snapshot)
        && !is_paid_xaphu_locked(snapshot.pid, snapshot.gold);
    let own_sect_map = snapshot.sect_id.and_then(sect_id_to_map_id);
    let returning_to_city_or_sect =
        is_capital_city_safe_map(target_map_id) || own_sect_map == Some(target_map_id);
    let excluded_edges = active_excluded_edges(snapshot.pid, snapshot.captured_at_ms);
    let route_result = catalogs.find_shortest_path_for_snapshot(
        snapshot, target_map_id, allow_paid_xaphu, &excluded_edges);

    if snapshot.active_dialog_id.is_none()
        && !snapshot.ui_shop_open
        && !snapshot.ui_storebox_open
        && is_return_charm_eligible(cur_map, target_map_id)
        && returning_to_city_or_sect
        && util.map(|u| u.use_return_charm).unwrap_or(false)
    {
        if let Some(charm) = find_return_charm(snapshot) {
            match check_and_record_return_charm_attempt(
                snapshot.pid,
                cur_map,
                snapshot.captured_at_ms,
            ) {
                Some(true) => {
                    return NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeUseItem {
                        n_idx: charm.n_idx,
                    }));
                }
                Some(false) => {
                    return NavOutcome::Plan(StepPlan::WaitObserving {
                        reason: format!("Đang kích hoạt '{}' rời Map {cur_map}", charm.name),
                        wait_ms: 150,
                    });
                }
                None => {}
            }
        }
    }

    let Some((primary_cost, mut edge)) = route_result else {
        // Thử dùng Thổ Địa Phù nếu không có đường bộ nối ra khỏi map hiện tại
        if let Some(charm) = find_return_charm(snapshot) {
            if check_and_record_return_charm_attempt(
                snapshot.pid,
                cur_map,
                snapshot.captured_at_ms,
            ) == Some(true)
            {
                return NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeUseItem {
                    n_idx: charm.n_idx,
                }));
            }
        }
        return NavOutcome::NoRoute(format!(
            "Không tìm thấy tuyến Xa Phu/Portal từ Map {cur_map} -> Map {target_map_id}"
        ));
    };

    // SPEC_22: Nếu có `Thần hành bí phổ` trong túi và được bật (`use_than_hanh_bao_dien`)
    // khi tuyến đi bộ hiện tại rất xa (`primary_cost >= 24`, >= 4 cổng) -> dùng `Thần hành bí phổ`
    // dịch chuyển miễn phí thẳng tới môn phái/thành thị sát đích (vd `Đường Môn 305 -> Ô Mông Bộ 327`)!
    if snapshot.active_dialog_id.is_none()
        && !snapshot.ui_shop_open
        && !snapshot.ui_storebox_open
        && primary_cost >= 24
        && util.map(|u| u.use_than_hanh_bao_dien).unwrap_or(false)
    {
        if let (Some(book), Some((hub_map, _, hub_cost))) = (
            find_than_hanh_book(snapshot),
            best_than_hanh_hub(catalogs, target_map_id, snapshot.level, snapshot.sect_id),
        ) {
            if hub_map != cur_map && hub_cost.saturating_add(18) <= primary_cost {
                match check_and_record_than_hanh_attempt(
                    snapshot.pid,
                    cur_map,
                    snapshot.captured_at_ms,
                ) {
                    Some(true) => {
                        record_nav_diagnostic_event(
                            snapshot.pid,
                            format!(
                                "[Thần Hành] Dùng '{}' dịch chuyển miễn phí Map {} -> hub Map {} (đích Map {}, giảm chi phí {} -> {}).",
                                book.name, cur_map, hub_map, target_map_id, primary_cost, hub_cost
                            ),
                        );
                        return NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeUseItem {
                            n_idx: book.n_idx,
                        }));
                    }
                    Some(false) => {
                        return NavOutcome::Plan(StepPlan::WaitObserving {
                            reason: format!("Đang mở '{}' dịch chuyển tới Map {hub_map}", book.name),
                            wait_ms: 150,
                        });
                    }
                    None => {}
                }
            }
        }
    }

    // Nếu hộp thoại Thần Hành / Xa Phu / Sứ giả môn phái đã mở -> chọn đúng điểm đến theo UTF-8
    if let Some(did) = snapshot.active_dialog_id {
        if did == DIALOG_ID_INFO_CONFIRM
            || (DIALOG_ID_TALK_ADVANCE..=DIALOG_ID_TALK_ADVANCE + 90).contains(&did)
        {
            return NavOutcome::Plan(StepPlan::Execute(QuestAction::SelectDialogOption {
                dialog_id: did,
                option_index: 0,
            }));
        }
        if (DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
            if is_than_hanh_dialog(snapshot) {
                if let Some(th_plan) = plan_than_hanh_dialog_step(snapshot, target_map_id) {
                    return NavOutcome::Plan(th_plan);
                }
            }
            // SPEC_18: Nếu hộp thoại Xa phu đang mở nhưng lộ trình hiện tại KHÔNG dùng Xa phu tốn phí
            // (hoặc nhân vật không đủ 3 bạc) -> thoát sạch hộp thoại Xa phu trước, tuyệt đối không chọn thành tốn phí!
            if is_xaphu_dialog(snapshot) && (!allow_paid_xaphu || edge.route_type != "xaphu") {
                if let Some(escape_plan) = plan_xaphu_dialog_escape(snapshot, Some(target_map_id)) {
                    return NavOutcome::Plan(escape_plan);
                }
            }
            if let Some(opt_idx) = match_route_dialog_option(snapshot, edge) {
                for npc in &edge.npcs {
                    acknowledge_exact_npc_dialog(snapshot, &npc.npc_name);
                }
                if is_xaphu_dialog(snapshot) && edge.route_type == "xaphu" {
                    record_xaphu_city_click(snapshot.pid, cur_map, snapshot.captured_at_ms);
                }
                return NavOutcome::Plan(StepPlan::Execute(QuestAction::SelectDialogOption {
                    dialog_id: did,
                    option_index: opt_idx,
                }));
            }
            if is_xaphu_dialog(snapshot) {
                if let Some(escape_plan) = plan_xaphu_dialog_escape(snapshot, Some(target_map_id)) {
                    return NavOutcome::Plan(escape_plan);
                }
            }
            if edge.route_type != "xaphu" {
                if let Some(idx) = find_safe_dismiss_option(snapshot) {
                    return NavOutcome::Plan(StepPlan::Execute(
                        QuestAction::SelectDialogOption {
                            dialog_id: did,
                            option_index: idx,
                        },
                    ));
                }
            }
            // SPEC_17: Hộp thoại NPC lạ không liên quan tới định tuyến (vd Tử Hạc chân nhân còn mở khi bàn giao
            // sang Chính tuyến Lv 15, hoặc bất kỳ hộp thoại có tiền tố tên NPC khác) -> phát CloseDialog ngay tick 1!
            // Bảo toàn Fail-Closed `EscalateUnknown` cho modal cổng/gate lạ không có danh tính NPC (như U62).
            let has_npc_speaker_prefix = snapshot
                .dialog_text
                .as_deref()
                .and_then(|t| t.split_once(':'))
                .is_some_and(|(speaker, _)| !normalize_quiz_text(speaker).is_empty());
            if !is_routing_dialog(snapshot)
                && (is_sumon_master_dialog(snapshot)
                    || has_npc_speaker_prefix
                    || find_safe_dismiss_option(snapshot).is_some())
            {
                return NavOutcome::Plan(StepPlan::CloseDialog {
                    dialog_id: did,
                    reason: format!(
                        "Đóng hộp thoại lạ trước khi di chuyển Map {cur_map} -> Map {target_map_id}"
                    ),
                });
            }
            return NavOutcome::Plan(StepPlan::EscalateUnknown {
                reason_code: format!("NAV_UNKNOWN_ROUTE_DIALOG_{did}"),
                detail: format!(
                    "Hộp thoại dịch chuyển Map {cur_map} -> {} ({}) không khớp danh sách lựa chọn: {:?}",
                    edge.target_map_id, edge.target_map_name, snapshot.dialog_options
                ),
            });
        }
    }

    // Chọn điểm Xa Phu / Sứ giả / Portal gần nhất trên bản đồ hiện tại
    let resolve_hop_coords = |e: &MapRouteEdge| -> Option<(String, i32, i32)> {
        e.npcs
            .iter()
            .min_by_key(|n| sq_dist(cur_x, cur_y, n.x_map, n.y_map))
            .map(|n| find_live_dialog_npc(snapshot, &n.npc_name)
                .map(|npc| (n.npc_name.clone(), npc.pos_x, npc.pos_y))
                .unwrap_or_else(|| (n.npc_name.clone(), n.x_map, n.y_map)))
            .or_else(|| {
                catalogs
                    .minimap_npcs
                    .iter()
                    .filter(|n| n.map_id == cur_map && n.npc_name.to_lowercase().contains("xa phu"))
                    .min_by_key(|n| sq_dist(cur_x, cur_y, n.x_map, n.y_map))
                    .map(|n| (n.npc_name.clone(), n.x_map, n.y_map))
            })
    };

    let Some((_hop_name, mut hx, mut hy)) = resolve_hop_coords(edge) else {
        return NavOutcome::NoRoute(format!(
            "Tuyến Map {cur_map} -> {} thiếu tọa độ NPC trung chuyển",
            edge.target_map_id
        ));
    };

    // SPEC_16 Return-Route Auto-Fallback: khi đi bộ tới Xa phu / Portal bị kẹt địa hình > 8s,
    // ưu tiên lách đá đa hướng (NudgeMove 700ms); nếu 2 vòng vẫn không tiến gần đích -> blacklist cạnh
    // này 120s và lập tức xoay sang lối thoát thay thế của Dijkstra (vd trap_portal Tây Thành Đô)!
    let d2 = sq_dist(cur_x, cur_y, hx, hy);
    let still_approaching_hop = (edge.route_type == "trap_portal" && d2 > 25)
        || (edge.route_type != "trap_portal" && d2 > 4);
    if still_approaching_hop {
        let edge_key = (edge.source_map_id, edge.target_map_id, edge.route_type.clone());
        let mut alt_excluded = excluded_edges.clone();
        if !alt_excluded.contains(&edge_key) {
            alt_excluded.push(edge_key.clone());
        }
        let alt_route = catalogs
            .find_shortest_path_for_snapshot(snapshot, target_map_id, allow_paid_xaphu, &alt_excluded)
            .filter(|(alt_cost, _)| *alt_cost <= primary_cost.saturating_add(18));
        match evaluate_edge_progress(
            snapshot.pid,
            edge_key,
            (cur_x, cur_y),
            (hx, hy),
            snapshot.captured_at_ms,
            alt_route.is_some(),
        ) {
            EdgeStuckOutcome::Progressing => {}
            EdgeStuckOutcome::RockEscape(nudge) => {
                if snapshot.terrain.is_some() {
                    if let QuestAction::NudgeMove { angle_deg, .. } = nudge {
                        let rad = f64::from(angle_deg).to_radians();
                        let det_x = (cur_x + (rad.cos() * 4.0).round() as i32).max(1);
                        let det_y = (cur_y + (rad.sin() * 4.0).round() as i32).max(1);
                        return NavOutcome::Plan(plan_walk_step(snapshot, det_x, det_y));
                    }
                }
                return NavOutcome::Plan(StepPlan::Execute(nudge));
            }
            EdgeStuckOutcome::BlacklistAndReroute => {
                if let Some((_, next_edge)) = alt_route {
                    if let Some((_, nhx, nhy)) = resolve_hop_coords(next_edge) {
                        record_nav_diagnostic_event(
                            snapshot.pid,
                            format!(
                                "[UnwalkableRecovery] Khóa cạnh kẹt Map {} -> {} (120s), chuyển sang tuyến dự phòng -> Map {} ({}).",
                                cur_map, edge.target_map_id, next_edge.target_map_id, next_edge.route_type
                            ),
                        );
                        edge = next_edge;
                        hx = nhx;
                        hy = nhy;
                    }
                }
            }
            EdgeStuckOutcome::UnreachableNoAlternate => {
                if is_return_charm_eligible(cur_map, target_map_id) {
                    if let Some(charm) = find_return_charm(snapshot) {
                        if check_and_record_return_charm_attempt(
                            snapshot.pid,
                            cur_map,
                            snapshot.captured_at_ms,
                        ) == Some(true)
                        {
                            record_nav_diagnostic_event(
                                snapshot.pid,
                                format!(
                                    "[UnwalkableRecovery] Cạnh Map {} -> {} bị chặn vách đá — dùng '{}' thoát map.",
                                    cur_map, edge.target_map_id, charm.name
                                ),
                            );
                            return NavOutcome::Plan(StepPlan::Execute(
                                QuestAction::NativeUseItem { n_idx: charm.n_idx },
                            ));
                        }
                    }
                }
                record_nav_diagnostic_event(
                    snapshot.pid,
                    format!(
                        "[UnwalkableRecovery] Cạnh chạy bộ Map {} -> {} bị chặn địa hình, không có tuyến dự phòng.",
                        cur_map, edge.target_map_id
                    ),
                );
                return NavOutcome::NoRoute(format!(
                    "Cạnh chạy bộ Map {cur_map} -> {} bị chặn địa hình, không có đường thay thế",
                    edge.target_map_id
                ));
            }
        }
    }

    if edge.route_type == "trap_portal" {
        // Preserve the exact PAK MPS trigger, including fractional displayed map
        // units. The same A* planner is used both far away and beside the portal.
        let Some(portal) = edge.npcs.iter().min_by_key(|n| sq_dist(cur_x,cur_y,n.x_map,n.y_map)) else {
            return NavOutcome::NoRoute("Cổng thiếu tọa độ MPS đã xác minh".into());
        };
        if sq_dist(cur_x, cur_y, portal.x_map, portal.y_map) >= 36 {
            if let Some(mount_plan) = plan_mount_before_move(snapshot) {
                return NavOutcome::Plan(mount_plan);
            }
        }
        return NavOutcome::Plan(crate::game_api::nav::cross_portal(snapshot,atfarm_contracts::MpsCoord { x:portal.x_mps,y:portal.y_mps },edge.target_map_id));
    }

    if let Some((hop_name, _, _)) = resolve_hop_coords(edge) {
        if find_live_dialog_npc(snapshot, &hop_name).is_some() {
            if let Some(plan) = ambiguous_npc_interaction(snapshot, catalogs, cur_map, &hop_name, hx, hy) {
                return NavOutcome::Plan(plan);
            }
        }
    }
    if d2 <= 1 {
        if let Some((hop_name, _, _)) = resolve_hop_coords(edge) {
            if let Some(plan) = ambiguous_npc_interaction(snapshot, catalogs, cur_map, &hop_name, hx, hy) {
                return NavOutcome::Plan(plan);
            }
        }
        NavOutcome::Plan(StepPlan::EscalateUnknown {
                reason_code: "NAV_EXACT_NPC_IDENTITY_MISSING".into(),
                detail: "Không có NPC Kind 6/dwID đã đọc; không dùng nearest/canvas fallback".into(),
            })
    } else {
        if d2 >= 36 {
            if let Some(mount_plan) = plan_mount_before_move(snapshot) {
                return NavOutcome::Plan(mount_plan);
            }
        }
        NavOutcome::Plan(plan_walk_step(snapshot, hx, hy))
    }
}

/// Static catalog collisions cannot establish which NPC INTERACT_NEAREST will open.
/// A live identity probe is required before dispatching at an ambiguous coordinate.
fn ambiguous_npc_interaction(
    snapshot: &WorldSnapshot, catalogs: &WorldCatalogs, map: u32, target: &str, x: i32, y: i32,
) -> Option<StepPlan> {
    let target_name = normalize_quiz_text(target);
    if let Some(npc) = find_live_dialog_npc(snapshot, target) {
        if snapshot.ui_shop_open {
            return Some(StepPlan::Execute(QuestAction::TriggerQuestHyperlink { mission_id: 0, payload: "close_shop".into() }));
        }
        if !within_npc_talk_range(snapshot, npc) {
            let Some(point) = npc_approach_destination(snapshot, npc) else {
                return Some(StepPlan::WaitObserving { reason: format!("Chưa có ô áp sát thông thoáng cho '{}'", npc.name), wait_ms: 150 });
            };
            return Some(plan_walk_step(snapshot, point.x_map, point.y_map));
        }
        let mut retries = exact_npc_retries().lock().unwrap();
        let entry = retries.entry((snapshot.session_identity(), npc.dw_id)).or_insert((0, 0));
        if entry.0 > 0 && snapshot.captured_at_ms.saturating_sub(entry.1) < 1_200 {
            return Some(StepPlan::WaitObserving { reason: "Chờ MsgSel sau tương tác dwID đích danh".into(), wait_ms: 120 });
        }
        if entry.0 >= 3 {
            return Some(StepPlan::EscalateUnknown { reason_code: "NAV_EXACT_NPC_RESPONSE_MISSING".into(),
                detail: format!("Đã tương tác '{}' 3 lần nhưng chưa nhận MsgSel phù hợp; không coi selection/context là ACK", npc.name) });
        }
        entry.0 += 1;
        entry.1 = snapshot.captured_at_ms;
        return Some(StepPlan::Execute(QuestAction::NativeInteractNpc { npc_index: npc.npc_index,
            npc_id: npc.dw_id, template_key: npc.template_key }));
    }
    let conflict = catalogs.shops.iter().find(|shop| {
        shop.map_id == map && shop.x_map == x && shop.y_map == y
            && normalize_quiz_text(&shop.npc_name) != target_name
    })?;
    Some(StepPlan::EscalateUnknown {
        reason_code: "NAV_AMBIGUOUS_NPC".into(),
        detail: format!(
            "KB có '{}' và '{}' cùng ô Map {map} ({x},{y}); dừng INTERACT_NEAREST, cần xác minh ID/vị trí NPC thực.",
            target, conflict.npc_name
        ),
    })
}

type ExactNpcRetryKey = ((String, u32, u64), u32);
fn exact_npc_retries() -> &'static Mutex<HashMap<ExactNpcRetryKey, (u8, u64)>> {
    static RETRIES: OnceLock<Mutex<HashMap<ExactNpcRetryKey, (u8, u64)>>> = OnceLock::new();
    RETRIES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_exact_npc_retry_session(device_id: &str) {
    exact_npc_retries().lock().unwrap().retain(|((device, _, _), _), _| device != device_id);
}

pub fn reset_exact_npc_retry(snapshot: &WorldSnapshot, npc_id: u32) {
    exact_npc_retries().lock().unwrap().remove(&(snapshot.session_identity(),npc_id));
}

fn acknowledge_exact_npc_dialog(snapshot: &WorldSnapshot, target: &str) -> bool {
    use super::universal_quest_resolver::fold_vietnamese_ascii;
    let Some(npc) = find_live_dialog_npc(snapshot, target) else { return false; };
    let Some(did) = snapshot.active_dialog_id else { return false; };
    if snapshot.ui_shop_open || !(DIALOG_ID_MSGSEL_BASE..=DIALOG_ID_MSGSEL_BASE + 99).contains(&did) {
        return false;
    }
    let target = fold_vietnamese_ascii(target.split('(').next().unwrap_or(target).trim());
    let matching_speaker = snapshot.dialog_text.as_deref()
        .and_then(|text| text.split_once(':'))
        .is_some_and(|(speaker, _)| fold_vietnamese_ascii(speaker.trim()) == target);
    let matching_envoy = matches!(target.as_str(), "su gia mon phai" | "tiep dan mon phai")
        && is_faction_envoy_dialog(snapshot)
        && snapshot.dialog_options.iter().any(|option| {
            resolve_than_hanh_option_map_id(option).is_some_and(|map| !is_capital_city_safe_map(map))
                || ["ve su mon", "ve mon phai", "ve bon phai"].iter()
                    .any(|phrase| fold_vietnamese_ascii(option).contains(phrase))
        });
    let is_envoy = matches!(target.as_str(), "su gia mon phai" | "tiep dan mon phai");
    if (is_envoy && !matching_envoy) || (!is_envoy && !matching_speaker) { return false; }
    exact_npc_retries().lock().unwrap().remove(&(snapshot.session_identity(), npc.dw_id));
    true
}

fn find_live_dialog_npc<'a>(snapshot: &'a WorldSnapshot, target: &str) -> Option<&'a atfarm_contracts::DialogNpcSnapshot> {
    use super::universal_quest_resolver::fold_vietnamese_ascii;
    let target = fold_vietnamese_ascii(target.split('(').next()?.trim());
    snapshot.nearby_npcs.iter().filter(|npc| Some(npc.map_id) == snapshot.map_id
        && npc.runtime_kind == Some(atfarm_contracts::DIALOG_NPC_RUNTIME_KIND))
        .find(|npc| fold_vietnamese_ascii(&npc.name) == target)
}

fn within_npc_talk_range(snapshot: &WorldSnapshot, npc: &atfarm_contracts::DialogNpcSnapshot) -> bool {
    // DoTalk's client distance cap is 0x3ff. Selection alone is never an ACK.
    // B7: keep the conservative local service envelope, with the same 12 MPS
    // arrival tolerance as CrossPortal. Quantization must not strand a player
    // 5 MPS from the chosen approach point across a displayed-cell boundary.
    let Some(from) = snapshot.position_mps else {
        let (Some(x), Some(y)) = (snapshot.pos_x, snapshot.pos_y) else { return false; };
        return sq_dist(x, y, npc.pos_x, npc.pos_y) <= 1;
    };
    let in_service_envelope = [-12,0,12].into_iter().any(|ox|
        [-12,0,12].into_iter().any(|oy| {
            let cell=atfarm_contracts::MpsCoord {
                x:from.x.saturating_add(ox),y:from.y.saturating_add(oy),
            }.map_cell();
            sq_dist(cell.x_map,cell.y_map,npc.pos_x,npc.pos_y)<=4
        }));
    if !in_service_envelope { return false; }
    let dx = i64::from(from.x) - i64::from(npc.mps.x);
    let dy = i64::from(from.y) - i64::from(npc.mps.y);
    dx*dx + dy*dy <= 1023*1023
}

pub fn npc_approach_destination(
    snapshot: &WorldSnapshot, npc: &atfarm_contracts::DialogNpcSnapshot,
) -> Option<atfarm_contracts::MapCellCoord> {
    use atfarm_contracts::{CellWalkability, MapCellCoord};
    use crate::core::terrain::{is_segment_clear_terrain, is_walkable_cell};
    let terrain = snapshot.terrain.as_ref()?;
    if snapshot.map_id != Some(terrain.map_id) || npc.map_id != terrain.map_id { return None; }
    let from = snapshot.position_mps?;
    let mut candidates = Vec::new();
    for dx in -2i32..=2 {
        for dy in -2i32..=2 {
            let distance = dx*dx+dy*dy;
            if !(1..=4).contains(&distance) { continue; }
            let point = MapCellCoord { x_map:npc.pos_x.checked_add(dx)?, y_map:npc.pos_y.checked_add(dy)? };
            let mps = point.mps()?;
            let nx = i64::from(mps.x) - i64::from(npc.mps.x);
            let ny = i64::from(mps.y) - i64::from(npc.mps.y);
            if nx*nx+ny*ny > 1023*1023 || is_walkable_cell(terrain,mps) != CellWalkability::Clear { continue; }
            let fx = i64::from(mps.x)-i64::from(from.x);
            let fy = i64::from(mps.y)-i64::from(from.y);
            candidates.push((!is_segment_clear_terrain(terrain,from,mps), fx*fx+fy*fy, distance, point));
        }
    }
    candidates.into_iter().min_by_key(|(blocked, distance, npc_distance, point)|
        (*blocked,*distance,*npc_distance,point.x_map,point.y_map)).map(|(_,_,_,point)| point)
}

/// RAM terrain clearance only; never combat LoS or a server movement ACK.
pub fn checked_terrain_destination(snapshot: &WorldSnapshot, tx: i32, ty: i32) -> Option<(i32, i32)> {
    let terrain = snapshot.terrain.as_ref()?;
    if snapshot.map_id != Some(terrain.map_id) { return None; }
    let from = snapshot.position_mps?;
    let target = atfarm_contracts::MapCellCoord { x_map: tx, y_map: ty };
    crate::core::terrain::find_path(terrain,from,target.mps()?,&Default::default())
        .and_then(|path| path.path.into_iter().rev().find_map(|point| {
            let cell = point.map_cell();
            let exact = cell.mps()?;
            (exact != from && crate::core::terrain::is_navigation_segment_clear(terrain,from,exact)).then_some(cell)
        }))
        .map(|point| (point.x_map,point.y_map))
}

#[cfg(test)]
mod tests {
    use super::MovementStallWatchdog;

    #[test]
    fn route_budget_reserves_all_paid_legs_and_never_substitutes_premium_gold() {
        use super::*;
        let edge = |from, to, kind: &str| MapRouteEdge {
            source_map_id:from, target_map_id:to, route_type:kind.into(),
            source_map_name:String::new(), target_map_name:String::new(), npcs:vec![],sel_indices:vec![]
        };
        let catalog = WorldCatalogs { routes:vec![edge(350,100,"xaphu"),edge(100,200,"xaphu"),edge(350,200,"trap_portal")],
            adj:HashMap::from([(350,vec![0,2]),(100,vec![1])]),storages:vec![],shops:vec![],minimap_npcs:vec![] };
        let mut s = crate::test_support::snapshot(301,0x100000,true,1_000);
        s.level=Some(19);s.map_id=Some(350);s.gold_coin=Some(999_999);
        for cash in [0,100,200,300,599] {
            s.cash=Some(cash);
            assert_eq!(catalog.find_shortest_path_for_snapshot(&s,200,true,&[]).unwrap().1.route_type,"trap_portal");
        }
        s.cash=Some(600);
        assert_eq!(catalog.find_shortest_path_for_snapshot(&s,200,true,&[]).unwrap().1.route_type,"xaphu");
        s.cash=None;s.gold=None;
        assert!(!can_afford_xaphu(s.level,cash_balance(&s)));
        assert!(!can_afford_xaphu(None,Some(1000)));
        assert!(!can_afford_xaphu(Some(0),Some(1000)));
        s.level=Some(14);
        assert_eq!(catalog.find_shortest_path_for_snapshot(&s,200,true,&[]).unwrap().1.route_type,"xaphu");
        assert!(catalog.find_shortest_path_for_snapshot(&s,200,false,&[(350,200,"trap_portal".into())]).is_none());
    }

    #[test]
    fn moving_destination_keeps_one_dispatch_beyond_old_lease_then_stalls_boundedly() {
        use atfarm_contracts::{MpsCoord,QuestAction};
        use crate::plugins::StepPlan;
        let mut s=crate::test_support::snapshot(302,0x100000,true,1_000);
        s.map_id=Some(209);s.pos_x=Some(198);s.pos_y=Some(203);
        s=crate::test_support::with_clear_terrain(&s);
        let from=s.position_mps.unwrap();
        let target=MpsCoord{x:from.x+256,y:from.y+256};
        let point=super::checked_terrain_mps_destination(&s,target).unwrap();
        super::observe_walk_dispatch(&s,&QuestAction::NativeWalkToMps{x_mps:point.x,y_mps:point.y});
        s.is_moving=true;
        for tick in 1..=8 {
            s.captured_at_ms=1_000+tick*500;
            s.position_mps=Some(MpsCoord{x:from.x+tick as i32*8,y:from.y+tick as i32*8});
            assert!(matches!(super::plan_walk_mps(&s,target),StepPlan::WaitObserving{..}));
        }
        assert_eq!(super::navigation_telemetry(&s).unwrap().path_plans,1);
        s.captured_at_ms+=5_000;
        assert!(matches!(super::plan_walk_mps(&s,target),StepPlan::EscalateUnknown{..}));
    }

    #[test]
    fn cached_waypoint_and_dispatch_lease_preserve_fresh_segment_guards() {
        use atfarm_contracts::{MpsCoord, QuestAction};
        let mut s = crate::test_support::snapshot(261,0x100000,true,1_000);
        s.map_id=Some(209);s.pos_x=Some(198);s.pos_y=Some(203);
        s=crate::test_support::with_clear_terrain(&s);
        let from=s.position_mps.unwrap();
        let target=MpsCoord{x:from.x+256,y:from.y+256};
        let point=super::checked_terrain_mps_destination(&s,target).unwrap();
        assert_eq!(super::checked_terrain_mps_destination(&s,target),Some(point));
        let stats=super::navigation_telemetry(&s).unwrap();
        assert_eq!(stats.path_plans,1);
        assert_eq!(stats.waypoint_cache_hits,1);
        let action=QuestAction::NativeWalkToMps{x_mps:point.x,y_mps:point.y};
        super::observe_walk_dispatch(&s,&action);
        s.captured_at_ms+=100;s.is_moving=true;
        assert!(matches!(super::plan_walk_mps(&s,target),crate::plugins::StepPlan::WaitObserving {..}));
        assert_eq!(super::navigation_telemetry(&s).unwrap().duplicate_walks_suppressed,1);
        s.terrain.as_mut().unwrap().regions.iter_mut().for_each(|r|r.words.fill(1));
        assert_ne!(super::checked_terrain_mps_destination(&s,target),Some(point),
            "A cached point cannot bypass newly blocked terrain");
        super::reset_terrain_navigation_session(&s.device_id);
        assert!(super::navigation_telemetry(&s).is_none());
    }

    #[test]
    fn u224_native_attack_ack_retires_the_old_walk_watchdog() {
        use atfarm_contracts::{game_state::CombatRamSnapshot, MpsCoord};
        let mut s = crate::test_support::snapshot(224, 0x100000, true, 10_000);
        s.map_id = Some(209);
        s.pos_x = Some(198);
        s.pos_y = Some(205);
        s = crate::test_support::with_clear_terrain(&s);
        let from = s.position_mps.unwrap();
        let destination = MpsCoord { x: from.x + 128, y: from.y + 128 };
        assert!(super::checked_terrain_mps_destination(&s, destination).is_some());
        s.captured_at_ms += 5_000;
        assert!(super::navigation_stall_reason(&s).is_some(), "A real stalled walk still stops");
        s.combat_ram = Some(CombatRamSnapshot {
            coherent: true, doing: Some(7), ..Default::default()
        });
        assert!(super::navigation_stall_reason(&s).is_none());
        s.combat_ram.as_mut().unwrap().doing = Some(0);
        assert!(super::navigation_stall_reason(&s).is_none(), "Combat cannot leave a stale walk timer");
        assert!(super::checked_terrain_mps_destination(&s, destination).is_some());
        s.captured_at_ms += 4_799;
        assert!(super::navigation_stall_reason(&s).is_none());
        s.captured_at_ms += 1;
        assert!(super::navigation_stall_reason(&s).is_some(), "New walks retain their own bound");
    }

    #[test]
    fn movement_stall_watchdog_resets_on_motion_start_and_position_change() {
        let mut watchdog = MovementStallWatchdog::default();
        assert!(!watchdog.observe(205, (195, 184), 202, "Thỏ xám", true, 1_000));
        assert!(!watchdog.observe(205, (195, 184), 202, "Thỏ xám", true, 2_900));
        assert!(watchdog.observe(205, (195, 184), 202, "Thỏ xám", true, 3_001));
        assert!(!watchdog.observe(205, (196, 184), 202, "Thỏ xám", true, 3_100));
        assert!(!watchdog.observe(205, (196, 184), 202, "Thỏ xám", false, 5_500));
        assert!(!watchdog.observe(205, (196, 184), 202, "Thỏ xám", true, 5_600));
    }

    #[test]
    fn u165_exact_npc_range_survives_native_arrival_across_display_cell_boundary() {
        use atfarm_contracts::{WorldSnapshot,DialogNpcSnapshot,MpsCoord};
        let mut s=WorldSnapshot::empty(1,0x10000000,true,1_000);
        s.position_mps=Some(MpsCoord{x:58365,y:106500});
        s.pos_x=Some(227); s.pos_y=Some(208);
        let npc=DialogNpcSnapshot{npc_index:9,dw_id:13257,raw_kind:0,runtime_kind:Some(6),
            name:"Tử Hạc chân nhân".into(),template_key:1,state:0,subworld_idx:0,map_id:312,
            pos_x:229,pos_y:207,mps:MpsCoord{x:58657,y:106183}};
        assert!(super::within_npc_talk_range(&s,&npc));
        s.position_mps=Some(MpsCoord{x:57000,y:106500});
        assert!(!super::within_npc_talk_range(&s,&npc));
        s.position_mps=None;
        assert!(!super::within_npc_talk_range(&s,&npc));
    }
}

