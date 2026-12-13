//! ============================================================================
//! MODULE NHIỆM VỤ : Vòng đánh quái / luyện cấp vượt cổng & nhặt vật phẩm NV
//! FILE            : crates/task-engine/src/missions/kht2/common/combat_and_loot.rs
//! NGUỒN ĐỐI CHIẾU : rust_blueprint/evidence/b5d06124144fad60.json (Sư Môn target lifecycle), B7 native guards
//! MỐC CẤP ĐỘ      : Mọi cấp độ (Lv 1 .. Lv 73+)
//! MISSION IDS     : Các bước nhiệm vụ có `progress_target > 0` hoặc cổng cấp độ (QID 587/592/598, Sư môn #1666)
//! RAM ANCHORS     : player_level, player_exp, player_exp_next_level, player_map_id, pos_x/pos_y,
//!                   KTask[3288] (`kill_current / kill_required`), KTask[2951] (`event_id`),
//!                   NpcPool exact identity, SkillOperation mode-2, SendCommand(3)
//! ĐIỀU KIỆN VÀO   : `progress_current < progress_target` hoặc `level < required_level`
//! ĐIỀU KIỆN XONG  : `progress_current >= progress_target` hoặc `level >= required_level`
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-11] Đồng bộ khóa theo combat frame; mục tiêu vắng không phải bằng chứng chết/loot.
//!   - [2026-12-09] B3: Phục hồi vòng kỹ năng trước watchdog; giữ khóa và ngân sách phục hồi chiến đấu.
//!   - [2026-12-03] Không bao giờ đoán số quái bằng ảnh; chỉ tin tiến độ & EXP từ Core RAM.
//!   - [2026-12-03] Bổ sung `plan_exp_grind_for_level_gate` hỗ trợ tự tăng cấp / luyện quái vượt cổng Lv 6, 8, 10.
//!   - [2026-12-03] SPEC_05: Zero-Tab UI tự đeo `Phán Quan bút` & gán chiêu Võ Đang Tục Gia trước giao tranh, `wait_ms <= 150ms`.
//!   - [2026-12-04] SPEC_07: Tích hợp `profiles/kht2/kb/monster_spawns.json` + quét quái `NpcPool` (`nearby_monsters`) + `KTask[3288]`.
//!
//! ============================================================================

use crate::missions::kht2::common::{
    hyperlink_nav::plan_hyperlink_navigation,
    loot_collector::select_next_loot_action_filtered,
    npc_quiz_solver::normalize_quiz_text,
    spawn_memory,
    stat_levelup::plan_levelup_if_ready,
    universal_quest_resolver::{
        infer_objective_type, is_capital_city_safe_map, is_safe_town_or_sect_map,
        is_sect_hunting_map, match_target_monster_name, parse_action_point_coords,
        QuestObjectiveType,
    },
    weapon_manager::{
        find_best_bag_sect_weapon, find_equipped_weapon, is_valid_sect_weapon, SectWeaponsCatalog,
    },
    world_navigator::{
        is_near_exit_portal, navigate_to_npc_with_util, next_walk_action, plan_walk_step,
        NavOutcome,
    },
};
use crate::missions::kht2::sect_join::vodang::{
    plan_post_join_zero_tab_gear_and_skill, SKILL_VODANG_BUT_PHAP, SKILL_VODANG_KY_KINH,
};
use crate::plugins::StepPlan;
use atfarm_contracts::{
    ActiveMission, InstanceProfile, InstanceUtilityConfig, MonsterSnapshot, QuestAction,
    WorldSnapshot,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const ATTACK_RANGE: i32 = 5;
const NEAR_PRIORITY_RADIUS_SQ: i64 = 18 * 18;
const MOVE_STALL_MS: u64 = 2_000;
const EMPTY_SPAWN_ROTATE_MS: u64 = 3_000;
/// When standing at a verified kill spot (`best_kill_anchor`), wait longer for respawn before rotating.
const VERIFIED_ANCHOR_RESPAWN_WAIT_MS: u64 = 8_000;
const SAME_MAP_ACTION_POINT_COOLDOWN_MS: u64 = 12_000;
const CHASE_WALK_DEDUP_MS: u64 = 1_500;
const CHASE_WALK_SHIFT_MPS_SQ: i64 = 128 * 128;
const BLIND_PATROL_ROTATE_MS: u64 = 4_000;
const NO_DAMAGE_WATCHDOG_MS: u64 = 5_000;
/// SPEC_24 Strict Finish-Before-Switch: mục tiêu đã mất máu (`0 < hp < hp_max`) hoặc đã vào giao tranh
/// giữ khóa tuyệt đối tới khi `hp == 0`, chỉ nhả nếu không tụt thêm 1% máu suốt `>= 15.0 giây` liên tục.
pub const DAMAGED_TARGET_NO_DAMAGE_WATCHDOG_MS: u64 = 15_000;
/// SPEC_20: Số tick vắng mặt liên tiếp trong `NpcPool` trước khi xác nhận mục tiêu đã chết/biến mất.
pub const MISSING_TARGET_CONFIRM_TICKS: u8 = 3;
/// SPEC_20: Tầm truy đuổi tối đa cho mục tiêu đang khóa cứng (`> 18` ô mới nhả khóa `out_of_range`).
pub const MAX_STICKY_CHASE_DIST: i32 = 18;
const MIN_IN_RANGE_ATTACKS_FOR_WATCHDOG: u32 = 3;
const TARGET_BLACKLIST_MS: u64 = 20_000;
const BLOCKED_COMBAT_SPOT_TTL_MS: u64 = 120_000;
const FENCE_STUCK_WINDOW_MS: u64 = 45_000;
const FENCE_CLUSTER_RADIUS_TILES: i32 = 5;
const PORTAL_SAFE_BUFFER_TILES: i32 = 8;
const DISMOUNT_VERIFY_COOLDOWN_MS: u64 = 1_200;
const ATTACK_BURST_REPEATS: u8 = 3;
const ATTACK_BURST_INTERVAL_MS: u16 = 180;
const ANTI_KS_STALE_PROGRESS_MS: u64 = 18_000;
const ANTI_KS_AVOID_CROWD_MS: u64 = 5_000;
/// SPEC_24 Post-Kill Auto-Loot Window: quét đồ rơi `KObjSet` trong bán kính `<= 8` ô,
/// nhặt nhanh tối đa `<= 4` món gần nhất trong tối đa `4.0s` ngay sau khi hạ quái.
pub const POST_KILL_LOOT_WINDOW_MS: u64 = 3_500;
pub const POST_KILL_LOOT_RADIUS_TILES: i32 = 8;
const POST_KILL_LOOT_MIN_GRACE_MS: u64 = 900;
/// SPEC_22 Boss Avoidance: bán kính phát hiện Boss/Tinh anh thù địch không thuộc mục tiêu (`<= 10` ô).
pub const BOSS_AVOID_RADIUS_TILES: i32 = 10;

/// Nhận diện thực thể Boss / Tinh anh thù địch KHÔNG phải mục tiêu nhiệm vụ (`SPEC_22`):
/// - `kind == 8` (thẻ Boss/Elite trong NpcPool)
/// - Tên khớp danh sách Boss/Thủ lĩnh/Hoàng Kim/Ác bá
/// - Hoặc `hp_max >= 50_000` / gấp `>= 5x` HP quái thường cùng bãi.
pub fn is_hostile_boss_npc(
    monster: &MonsterSnapshot,
    target_name: &str,
    reference_normal_hp: Option<i32>,
) -> bool {
    if monster.hp <= 0 || monster.kind != 0 {
        return false;
    }
    if !target_name.trim().is_empty() && crate::goals::sumon::resolver::exact_name_matches(&monster.name, target_name) {
        return false;
    }
    if monster.hp_max >= 50_000 {
        return true;
    }
    if reference_normal_hp.is_some_and(|nhp| nhp > 0 && monster.hp_max >= nhp.saturating_mul(5)) {
        return true;
    }
    let norm = spawn_memory::normalize_spawn_key_name(&monster.name);
    if norm.is_empty() {
        return false;
    }
    const BOSS_KEYWORDS: &[&str] = &[
        "thu linh",
        "boss",
        "dai dao",
        "giao chu",
        "tuong quan",
        "thong linh",
        "ma vuong",
        "yeu vuong",
        "hoang kim",
        "sat thu",
        "ba vuong",
        "cao thu",
        "quy vuong",
        "ac ba",
    ];
    BOSS_KEYWORDS.iter().any(|kw| norm.contains(kw))
}

fn reference_target_hp_max(snapshot: &WorldSnapshot, target_name: &str) -> Option<i32> {
    if target_name.trim().is_empty() {
        return None;
    }
    snapshot
        .nearby_monsters
        .iter()
        .filter(|m| {
            m.hp > 0
                && m.hp_max > 0
                && snapshot.map_id.map(|cm| m.map_id == cm).unwrap_or(true)
                && match_target_monster_name(&m.name, target_name)
        })
        .map(|m| m.hp_max)
        .min()
}

/// Phát hiện Boss/Tinh anh nguy hiểm không phải mục tiêu trong bán kính `radius_tiles` quanh nhân vật (`SPEC_22`).
pub fn detect_nearby_boss<'a>(
    snapshot: &'a WorldSnapshot,
    target_name: &str,
    radius_tiles: i32,
) -> Option<&'a MonsterSnapshot> {
    let cur_x = snapshot.pos_x?;
    let cur_y = snapshot.pos_y?;
    let ref_hp = reference_target_hp_max(snapshot, target_name);
    snapshot
        .nearby_monsters
        .iter()
        .filter(|m| {
            snapshot.map_id.map(|cm| m.map_id == cm).unwrap_or(true)
                && is_hostile_boss_npc(m, target_name, ref_hp)
                && (m.pos_x - cur_x).abs() + (m.pos_y - cur_y).abs() <= radius_tiles
        })
        .min_by_key(|m| monster_dist_sq(snapshot, m))
}

fn is_point_near_hostile_boss(
    snapshot: &WorldSnapshot,
    target_name: &str,
    x: i32,
    y: i32,
    radius_tiles: i32,
) -> bool {
    let ref_hp = reference_target_hp_max(snapshot, target_name);
    snapshot.nearby_monsters.iter().any(|m| {
        snapshot.map_id.map(|cm| m.map_id == cm).unwrap_or(true)
            && is_hostile_boss_npc(m, target_name, ref_hp)
            && (m.pos_x - x).abs() + (m.pos_y - y).abs() <= radius_tiles
    })
}

/// Phân biệt nhiệm vụ thu thập vật phẩm (`CollectItem`, vd `#1827 Đuôi Thỏ`) khỏi nhiệm vụ đánh quái
/// (`KillMonster`, vd `#1605 Mã Hầu`, `#1666 Thiết Giáp Trùng`, `#1602 Heo rừng`) theo `SPEC_15`.
pub fn is_collect_item_mission(mission: &ActiveMission) -> bool {
    if mission.mission_id == 1827 {
        return true;
    }
    let kb = MonsterSpawnsCatalog::global();
    let desc = mission
        .hyperlink_payload
        .as_deref()
        .or_else(|| kb.quest_target_description(mission.mission_id))
        .unwrap_or("");
    infer_objective_type(desc, mission.progress_target) == QuestObjectiveType::CollectItem
}

/// Bộ nhớ tọa độ bãi quái tự học theo phiên (`SPEC_14` Tầng 3):
/// Ngay khi `NpcPool` phát hiện quái mục tiêu sống tại `(map_id, pos_x, pos_y)`, lưu vào cache
/// theo khóa `(map_id, normalized_name)` để quay lại tức thì ở các chu kỳ tiếp theo mà không cần hardcode.
type LearnedSpawnMap = HashMap<(u32, String), (i32, i32)>;

fn learned_spawn_cache() -> &'static Mutex<LearnedSpawnMap> {
    static CACHE: OnceLock<Mutex<LearnedSpawnMap>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn record_learned_spawn(map_id: u32, monster_name: &str, x_map: i32, y_map: i32) {
    if map_id == 0 || x_map <= 0 || y_map <= 0 {
        return;
    }
    let key = normalize_quiz_text(monster_name);
    if key.is_empty() {
        return;
    }
    if let Ok(mut cache) = learned_spawn_cache().lock() {
        cache.insert((map_id, key), (x_map, y_map));
    }
}

pub fn lookup_learned_spawn(map_id: u32, monster_name: &str) -> Option<(i32, i32)> {
    if map_id == 0 {
        return None;
    }
    let key = normalize_quiz_text(monster_name);
    if key.is_empty() {
        return None;
    }
    let cache = learned_spawn_cache().lock().ok()?;
    if let Some(&coords) = cache.get(&(map_id, key.clone())) {
        return Some(coords);
    }
    cache
        .iter()
        .find(|((mid, cached_name), _)| {
            *mid == map_id && match_target_monster_name(cached_name, monster_name)
        })
        .map(|(_, &coords)| coords)
}

pub fn clear_learned_spawn_for_test(map_id: u32, monster_name: &str) {
    let key = normalize_quiz_text(monster_name);
    if let Ok(mut cache) = learned_spawn_cache().lock() {
        cache.remove(&(map_id, key));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetReleaseEvent {
    pub npc_id: u32,
    pub hp_last: i32,
    pub dist: i32,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Copy)]
struct LockedTarget {
    npc_id: u32,
    npc_index: i32,
    hp: i32,
    hp_max: i32,
    engaged: bool,
    missing_ticks: u8,
}

#[derive(Debug, Default)]
pub struct CombatTracker {
    missing_combat_frame_ticks: u8,
    last_native_rejection: Option<(u32, i32, u64, u8)>,
    context: Option<(u32, String)>,
    locked: Option<LockedTarget>,
    chasing_npc_id: Option<u32>,
    attacks_sent_in_range: u32,
    attack_started_ms: Option<u64>,
    last_hp_drop_ms: Option<u64>,
    blacklist_until_ms: HashMap<u32, u64>,
    /// SPEC_23: Mốc thời gian gửi `ToggleHorse` gần nhất (chỉ phát khi `is_mounted == true`, cooldown xác nhận 1.2s).
    last_dismount_sent_ms: Option<u64>,
    /// SPEC_23: Ghi nhận các lần kẹt hàng rào/vật cản (`!is_mounted && hp == hp_max && dist <= 4`) tại `(x, y, ts)`.
    fence_stuck_hits: Vec<(i32, i32, u64)>,
    /// SPEC_23: Các cụm tọa độ bị rào chắn tạm thời `(map_id, x, y, until_ms)` (TTL 120s).
    blocked_combat_spots: Vec<(u32, i32, i32, u64)>,
    last_release_event: Option<TargetReleaseEvent>,
    unstick_nudge_phase: usize,
    empty_spawn_since_ms: Option<u64>,
    spawn_rotation_index: usize,
    move_anchor: Option<(u32, i32, i32, u64)>,
    blind_patrol_origin: Option<(u32, i32, i32)>,
    blind_patrol_index: usize,
    blind_patrol_last_rotate_ms: Option<u64>,
    hyperlink_attempted: bool,
    last_mission_progress: Option<(u32, u32)>,
    post_kill_loot_opened_ms: Option<u64>,
    post_kill_loot_until_ms: Option<u64>,
    /// SPEC_15 Anti-KS: theo dõi chuỗi quái chết không tính điểm / đứng cạnh cụm bot AoE (>= 2 người chơi)
    /// để chủ động xoay sang điểm bãi vắng cách xa cụm AoE.
    last_progress_at_ms: Option<u64>,
    no_credit_kill_streak: u8,
    anti_ks_avoid_crowd_until_ms: Option<u64>,
    /// Tọa độ điểm vừa hạ quái thành công (vắng bot AoE) để ưu tiên bám bãi đó thay vì quay lại tâm đông người.
    best_kill_anchor: Option<(u32, i32, i32)>,
    /// Bounded same-target recovery; a timeout never grants permission to change targets.
    locked_recovery_attempts: u8,
    /// SPEC_24: Mốc chạm lại tọa độ chiếu của `locked` gần nhất khi mất hồng tâm giữa chừng (throttle 3.0s).
    last_reselect_ms: Option<u64>,
    /// Deduplicate in-flight chase walks toward the same locked target `(npc_id, dest_x_mps, dest_y_mps, dispatched_at_ms)`.
    last_chase_walk: Option<(u32, i32, i32, u64)>,
    /// Cooldown for same-map `ActionPoint` re-entry when far from monster field.
    last_same_map_ap_ms: Option<u64>,
}

fn wait_for_combat_frame(snapshot: &WorldSnapshot, tracker: &mut CombatTracker) -> Option<StepPlan> {
    if snapshot.combat_ram.as_ref().is_some_and(|ram|
        !ram.coherent && ram.normal_skill_id.is_none() && ram.skills.is_empty()) {
        tracker.missing_combat_frame_ticks = tracker.missing_combat_frame_ticks.saturating_add(1);
        return Some(if tracker.missing_combat_frame_ticks <= 3 {
            StepPlan::WaitObserving {
                reason: "Combat RAM đang đổi trạng thái; đọc lại snapshot đồng bộ".into(), wait_ms:120,
            }
        } else {
            StepPlan::EscalateUnknown {
                reason_code: "COMBAT_SNAPSHOT_UNAVAILABLE".into(),
                detail: "Combat frame remained unavailable after three fresh ticks".into(),
            }
        });
    }
    tracker.missing_combat_frame_ticks = 0;
    None
}

impl CombatTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drain eligible drops after confirmed death; each action renews the idle timeout.
    pub fn open_post_kill_loot_window(&mut self, now_ms: u64) {
        self.post_kill_loot_opened_ms = Some(now_ms);
        self.post_kill_loot_until_ms = Some(now_ms.saturating_add(POST_KILL_LOOT_WINDOW_MS));
    }

    fn post_kill_loot_active(&mut self, now_ms: u64) -> bool {
        match self.post_kill_loot_until_ms {
            Some(until) if now_ms <= until => true,
            Some(_) => {
                self.post_kill_loot_opened_ms = None;
                self.post_kill_loot_until_ms = None;
                false
            }
            None => false,
        }
    }

    fn renew_post_kill_loot_window(&mut self, now_ms: u64) {
        self.post_kill_loot_until_ms = Some(now_ms.saturating_add(POST_KILL_LOOT_WINDOW_MS));
    }

    fn close_post_kill_loot_window(&mut self) {
        self.post_kill_loot_opened_ms = None;
        self.post_kill_loot_until_ms = None;
    }

    fn is_in_blocked_combat_spot(&mut self, map_id: u32, x: i32, y: i32, now_ms: u64) -> bool {
        self.blocked_combat_spots
            .retain(|&(_, _, _, until)| now_ms < until);
        self.blocked_combat_spots.iter().any(|&(m, bx, by, _)| {
            m == map_id && (x - bx).abs() + (y - by).abs() <= FENCE_CLUSTER_RADIUS_TILES
        })
    }

    fn record_fence_stuck_hit(&mut self, map_id: u32, x: i32, y: i32, now_ms: u64) -> bool {
        self.fence_stuck_hits
            .retain(|&(_, _, ts)| now_ms.saturating_sub(ts) <= FENCE_STUCK_WINDOW_MS);
        self.fence_stuck_hits.push((x, y, now_ms));
        let cluster_hits = self
            .fence_stuck_hits
            .iter()
            .filter(|&&(hx, hy, _)| (hx - x).abs() + (hy - y).abs() <= FENCE_CLUSTER_RADIUS_TILES)
            .count();
        if cluster_hits >= 2 {
            self.blocked_combat_spots.push((
                map_id,
                x,
                y,
                now_ms.saturating_add(BLOCKED_COMBAT_SPOT_TTL_MS),
            ));
            self.fence_stuck_hits
                .retain(|&(hx, hy, _)| (hx - x).abs() + (hy - y).abs() > FENCE_CLUSTER_RADIUS_TILES);
            self.spawn_rotation_index = self.spawn_rotation_index.wrapping_add(1);
            true
        } else {
            false
        }
    }

    pub fn has_blocked_combat_spot_near(&mut self, map_id: u32, x: i32, y: i32, now_ms: u64) -> bool {
        self.is_in_blocked_combat_spot(map_id, x, y, now_ms)
    }

    fn reset_context(&mut self, map_id: u32, target_name: &str) {
        let next = (map_id, normalize_quiz_text(target_name));
        let map_changed = self.context.as_ref().is_some_and(|(previous,_)| *previous != map_id);
        if self.context.as_ref() != Some(&next) {
            self.context = Some(next);
            self.clear_lock();
            self.empty_spawn_since_ms = None;
            self.spawn_rotation_index = 0;
            self.move_anchor = None;
            self.blind_patrol_origin = None;
            self.blind_patrol_index = 0;
            self.blind_patrol_last_rotate_ms = None;
            self.hyperlink_attempted = false;
            self.close_post_kill_loot_window();
            self.last_progress_at_ms = None;
            self.no_credit_kill_streak = 0;
            self.anti_ks_avoid_crowd_until_ms = None;
            self.best_kill_anchor = None;
            self.last_dismount_sent_ms = None;
            self.fence_stuck_hits.clear();
            self.last_chase_walk = None;
            self.last_same_map_ap_ms = None;
            if map_changed { self.blacklist_until_ms.clear(); }
        }
    }

    fn clear_lock(&mut self) {
        self.locked = None;
        self.chasing_npc_id = None;
        self.attacks_sent_in_range = 0;
        self.attack_started_ms = None;
        self.last_hp_drop_ms = None;
        self.last_reselect_ms = None;
        self.locked_recovery_attempts = 0;
        self.last_chase_walk = None;
    }

    pub fn locked_target_id(&self) -> Option<u32> {
        self.locked.map(|l| l.npc_id)
    }

    /// SPEC_20: Bảo toàn khóa mục tiêu và cộng bù/tạm dừng đồng hồ `no_damage_watchdog` khi Guard
    /// (`G1EmergencyPotion`, `G2Meditate`, `G0OverlayDismissal`) chạy xen giữa.
    pub fn pause_watchdog_for_guard(&mut self, pause_ms: u64) {
        if self.locked.is_some() {
            if let Some(last) = self.last_hp_drop_ms {
                self.last_hp_drop_ms = Some(last.saturating_add(pause_ms));
            }
            if let Some(started) = self.attack_started_ms {
                self.attack_started_ms = Some(started.saturating_add(pause_ms));
            }
        }
    }

    pub fn take_release_event(&mut self) -> Option<TargetReleaseEvent> {
        self.last_release_event.take()
    }

    fn record_release(&mut self, npc_id: u32, hp_last: i32, dist: i32, reason: &'static str) {
        self.last_release_event = Some(TargetReleaseEvent {
            npc_id,
            hp_last,
            dist,
            reason,
        });
    }

    fn reset_attack_watchdog(&mut self) {
        self.attacks_sent_in_range = 0;
        self.attack_started_ms = None;
        self.last_hp_drop_ms = None;
    }

    fn observe_move_stall(&mut self, map_id: u32, cur_x: i32, cur_y: i32, now_ms: u64) -> (bool, bool) {
        match self.move_anchor {
            Some((am, ax, ay, ts)) if am == map_id && (cur_x - ax).abs() + (cur_y - ay).abs() < 2 => {
                (now_ms.saturating_sub(ts) > MOVE_STALL_MS, false)
            }
            Some((am, _, _, _)) if am != map_id => {
                // Vừa sang bản đồ mới: phát lệnh NativeWalkTo về tâm bãi ngay lập tức (không nudge mù ngược cổng!)
                self.move_anchor = Some((map_id, cur_x, cur_y, now_ms));
                (false, true)
            }
            None => {
                // Mới khởi tạo bối cảnh trên bản đồ này: cho phép gửi lệnh NativeWalkTo đầu tiên ngay lập tức!
                self.move_anchor = Some((map_id, cur_x, cur_y, now_ms));
                (false, true)
            }
            _ => {
                self.move_anchor = Some((map_id, cur_x, cur_y, now_ms));
                (false, false)
            }
        }
    }

    fn clear_move_anchor(&mut self) {
        self.move_anchor = None;
    }

    pub fn is_blacklisted(&mut self, npc_id: u32, now_ms: u64) -> bool {
        match self.blacklist_until_ms.get(&npc_id).copied() {
            Some(until) if now_ms < until => true,
            Some(_) => {
                self.blacklist_until_ms.remove(&npc_id);
                false
            }
            None => false,
        }
    }

    pub fn mark_blacklisted_for_test(&mut self, npc_id: u32, now_ms: u64) {
        self.blacklist_until_ms
            .insert(npc_id, now_ms.saturating_add(TARGET_BLACKLIST_MS));
    }

    fn record_in_range_attack(&mut self, repeats: u8, now_ms: u64) {
        self.attacks_sent_in_range = self
            .attacks_sent_in_range
            .saturating_add(u32::from(repeats.max(1)));
        if self.attacks_sent_in_range >= MIN_IN_RANGE_ATTACKS_FOR_WATCHDOG
            && self.attack_started_ms.is_none()
        {
            self.attack_started_ms = Some(now_ms);
            self.last_hp_drop_ms = Some(now_ms);
        }
    }

    fn no_damage_timed_out_with(&self, now_ms: u64, threshold_ms: u64) -> bool {
        self.attacks_sent_in_range >= MIN_IN_RANGE_ATTACKS_FOR_WATCHDOG
            && self.attack_started_ms.is_some()
            && self
                .last_hp_drop_ms
                .map(|last| now_ms.saturating_sub(last) >= threshold_ms)
                .unwrap_or(false)
    }

    fn next_unstick_nudge_toward(&mut self, cur_x: i32, cur_y: i32, tx: i32, ty: i32) -> QuestAction {
        // Ưu tiên góc hướng về tâm bãi `(tx, ty)` (`0°, +60°, -60°, +120°, -120°`) để tuyệt đối
        // không trượt ngược vào cổng chuyển bản đồ phía sau lưng (như Map 106 <-> Map 150)!
        let dx = f64::from(tx - cur_x);
        let dy = f64::from(cur_y - ty); // +Y trong JX2 là hướng Nam -> ngược trục màn hình
        let base_deg = if dx.abs() > 0.1 || dy.abs() > 0.1 {
            dy.atan2(dx).to_degrees().rem_euclid(360.0).round() as i32
        } else {
            225
        };
        const RELATIVE_OFFSETS: [i32; 5] = [0, 60, -60, 120, -120];
        let delta = RELATIVE_OFFSETS[self.unstick_nudge_phase % RELATIVE_OFFSETS.len()];
        let angle_deg = (base_deg + delta).rem_euclid(360) as u16;
        self.unstick_nudge_phase = self.unstick_nudge_phase.wrapping_add(1);
        QuestAction::NudgeMove {
            angle_deg,
            duration_ms: 480,
        }
    }

    fn spawn_waypoint(&self, spawn_x: i32, spawn_y: i32) -> (i32, i32) {
        // Tight hunting-ground ring (±4..±6 tiles) around verified spawn so rotation stays
        // inside real monster packs instead of wandering 10-14 tiles into cliffs/wrong mobs.
        const OFFSETS: [(i32, i32); 11] = [
            (0, 0),
            (4, -4),
            (-4, -4),
            (5, 2),
            (-5, 2),
            (0, 5),
            (0, -5),
            (6, 0),
            (-6, 0),
            (4, 4),
            (-4, 4),
        ];
        let (dx, dy) = OFFSETS[self.spawn_rotation_index % OFFSETS.len()];
        ((spawn_x + dx).max(10), (spawn_y + dy).max(10))
    }

    fn rotate_spawn_away_from_crowd(
        &mut self,
        snapshot: &WorldSnapshot,
        spawn_x: i32,
        spawn_y: i32,
        now_ms: u64,
    ) -> (i32, i32) {
        let cur_map = snapshot.map_id.unwrap_or(0);
        let terrain_clear = |wx: i32, wy: i32| -> bool {
            let Some(terrain) = snapshot.terrain.as_ref().filter(|t| t.consistent && t.map_id == cur_map) else {
                return true;
            };
            let Some(mps) = (atfarm_contracts::MapCellCoord { x_map: wx, y_map: wy }).mps() else {
                return false;
            };
            // Reject points known to be static walls or occupied; allow Clear or Unknown (outside loaded window).
            !matches!(
                crate::core::terrain::is_walkable_cell(terrain, mps),
                atfarm_contracts::CellWalkability::StaticBlocked { .. }
                    | atfarm_contracts::CellWalkability::Occupied { .. }
            )
        };
        let mut best_idx = self.spawn_rotation_index.wrapping_add(1);
        for step in 1..=11usize {
            let cand_idx = self.spawn_rotation_index.wrapping_add(step);
            let old = self.spawn_rotation_index;
            self.spawn_rotation_index = cand_idx;
            let (wx, wy) = self.spawn_waypoint(spawn_x, spawn_y);
            self.spawn_rotation_index = old;
            if other_players_near(snapshot, wx, wy, 10) < 2
                && !is_near_exit_portal(cur_map, wx, wy, 3)
                && terrain_clear(wx, wy)
            {
                best_idx = cand_idx;
                break;
            }
        }
        self.spawn_rotation_index = best_idx;
        self.empty_spawn_since_ms = Some(now_ms);
        self.move_anchor = None;
        let (wx, wy) = self.spawn_waypoint(spawn_x, spawn_y);
        // SPEC_23: Trên Map 327 giữ điểm xoay đồng bộ với clamp tuần tra (x >= 172, y <= 177)
        // để tránh ổ quái đỏ Ô Mông Tộc Nhân (175/180) + Dũng sĩ Ô Mông (179/183) và không lắc qua túp lều!
        if snapshot.map_id == Some(327) {
            return (wx.max(172), wy.min(177));
        }
        (wx, wy)
    }

    /// Quét tuần tra mở rộng (`SPEC_14` Tầng 3) khi chưa có tọa độ trong catalog:
    /// Quét các vòng mở rộng dần (`±16`, `±30`, `±44` ô) theo 8 hướng và đổi điểm mỗi 4 giây
    /// cho tới khi `NpcPool` phát hiện quái mục tiêu.
    fn next_blind_patrol_waypoint(
        &mut self,
        map_id: u32,
        cur_x: i32,
        cur_y: i32,
        now_ms: u64,
    ) -> (i32, i32) {
        let (ox, oy) = match self.blind_patrol_origin {
            Some((om, x, y)) if om == map_id => (x, y),
            _ => {
                self.blind_patrol_origin = Some((map_id, cur_x, cur_y));
                self.blind_patrol_index = 0;
                self.blind_patrol_last_rotate_ms = Some(now_ms);
                (cur_x, cur_y)
            }
        };
        const EXPANDING_OFFSETS: [(i32, i32); 16] = [
            (-16, 0),
            (0, -16),
            (16, 0),
            (0, 16),
            (-16, -16),
            (16, -16),
            (16, 16),
            (-16, 16),
            (-30, -10),
            (-10, -30),
            (30, -10),
            (10, 30),
            (-30, 18),
            (30, 18),
            (-42, 0),
            (0, -42),
        ];
        let mut wp = {
            let (dx, dy) = EXPANDING_OFFSETS[self.blind_patrol_index % EXPANDING_OFFSETS.len()];
            ((ox + dx).max(10), (oy + dy).max(10))
        };
        let arrived = (wp.0 - cur_x).abs() + (wp.1 - cur_y).abs() <= 6;
        let timed_out = self
            .blind_patrol_last_rotate_ms
            .map(|ts| now_ms.saturating_sub(ts) >= BLIND_PATROL_ROTATE_MS)
            .unwrap_or(false);
        if arrived || timed_out {
            self.blind_patrol_index = self.blind_patrol_index.wrapping_add(1);
            self.blind_patrol_last_rotate_ms = Some(now_ms);
            self.move_anchor = None;
            let (dx, dy) = EXPANDING_OFFSETS[self.blind_patrol_index % EXPANDING_OFFSETS.len()];
            wp = ((ox + dx).max(10), (oy + dy).max(10));
        }
        wp
    }
}

/// Bãi luyện quái tân thủ quanh Tuyền Châu (Map 100 -> Bắc Tuyền Châu 108 / Tây Tuyền Châu 105).
pub const MAP_TUYEN_CHAU: u32 = 100;
pub const MAP_TAY_TUYEN_CHAU: u32 = 105;
pub const MAP_BAC_TUYEN_CHAU: u32 = 108;

#[derive(Debug, Clone, Deserialize)]
pub struct MonsterSpawnEntry {
    pub key: String,
    pub npc_name: String,
    pub map_id: u32,
    pub map_name: String,
    pub x_map: i32,
    pub y_map: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SumonTaskSpawnCoord {
    pub x_map: i32,
    pub y_map: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SumonTaskEntry {
    pub sumon_task_id: u32,
    pub npc_name: String,
    pub event_id: Option<u32>,
    pub map_id: Option<u32>,
    pub kill_count: u32,
    pub spawn: Option<SumonTaskSpawnCoord>,
}

#[derive(Debug, Clone, Deserialize)]
struct QuestTargetLoc {
    map_id: u32,
    x_map: i32,
    y_map: i32,
}

#[derive(Debug, Clone, Deserialize)]
struct QuestActionPt {
    label: String,
    #[serde(default)]
    locations: Vec<QuestTargetLoc>,
}

#[derive(Debug, Clone, Deserialize)]
struct QuestTargetEntry {
    task_id: u32,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    action_points: Vec<QuestActionPt>,
}

#[derive(Debug, Clone, Deserialize)]
struct MonsterSpawnsRoot {
    #[serde(default)]
    spawns: Vec<MonsterSpawnEntry>,
    #[serde(default)]
    sumon_tasks: Vec<SumonTaskEntry>,
    #[serde(default)]
    quest_targets: Vec<QuestTargetEntry>,
}

pub struct MonsterSpawnsCatalog {
    pub spawns: Vec<MonsterSpawnEntry>,
    pub sumon_tasks: Vec<SumonTaskEntry>,
    quest_targets: Vec<QuestTargetEntry>,
}

impl MonsterSpawnsCatalog {
    pub fn global() -> &'static Self {
        static INSTANCE: OnceLock<MonsterSpawnsCatalog> = OnceLock::new();
        INSTANCE.get_or_init(|| {
            let raw = include_str!("../../../../../../profiles/kht2/kb/monster_spawns.json");
            let root: MonsterSpawnsRoot =
                serde_json::from_str(raw).expect("valid profiles/kht2/kb/monster_spawns.json");
            Self {
                spawns: root.spawns,
                sumon_tasks: root.sumon_tasks,
                quest_targets: root.quest_targets,
            }
        })
    }

    pub fn resolve_sumon_target(
        &self,
        event_id: Option<u32>,
        target_name: Option<&str>,
    ) -> Option<(String, u32, i32, i32)> {
        self.resolve_sumon_target_on_map(event_id, target_name, None)
    }

    pub fn resolve_sumon_target_on_map(
        &self,
        event_id: Option<u32>,
        target_name: Option<&str>,
        prefer_map: Option<u32>,
    ) -> Option<(String, u32, i32, i32)> {
        if let Some(eid) = event_id {
            if let Some(st) = self.sumon_tasks.iter().find(|t| t.event_id == Some(eid)) {
                let event_name = normalize_quiz_text(&st.npc_name);
                let event_matches_runtime_name = target_name
                    .map(normalize_quiz_text)
                    .map(|runtime_name| {
                        runtime_name.is_empty()
                            || event_name.is_empty()
                            || runtime_name == event_name
                            || runtime_name.contains(&event_name)
                            || event_name.contains(&runtime_name)
                    })
                    .unwrap_or(true);

                // KTask[2951] is shared/global state and can lag behind the
                // mission-specific target. Never let a contradictory event
                // target move another mission to the wrong hunting ground.
                if event_matches_runtime_name {
                    if let (Some(mid), Some(sp)) = (st.map_id, &st.spawn) {
                        return Some((st.npc_name.clone(), mid, sp.x_map, sp.y_map));
                    }
                    if let Some(sp) = self.find_spawn(&st.npc_name, st.map_id.or(prefer_map)) {
                        return Some((st.npc_name.clone(), sp.map_id, sp.x_map, sp.y_map));
                    }
                }
            }
        }
        if let Some(name) = target_name {
            if let Some(sp) = self.find_spawn(name, prefer_map) {
                return Some((sp.npc_name.clone(), sp.map_id, sp.x_map, sp.y_map));
            }
        }
        None
    }

    pub fn quest_target_description(&self, quest_id: u32) -> Option<&str> {
        self.quest_targets
            .iter()
            .find(|q| q.task_id == quest_id)
            .and_then(|q| q.target.as_deref())
    }

    /// Trả về tên mục tiêu đầu tiên từ `quest_targets` ngay cả khi `action_points.locations` rỗng
    /// (ví dụ Sư Môn #1713 `Độc Giáp Trùng` tại Thúy Yên 404), tránh rơi về `KTask[2951]` cũ.
    pub fn quest_target_label(&self, quest_id: u32) -> Option<String> {
        if let Some(row) = crate::data_kb::quest_targets::mapping(quest_id) {
            return Some(row.actual_target_name.clone());
        }
        self.quest_targets
            .iter()
            .find(|q| q.task_id == quest_id)
            .and_then(|q| {
                q.action_points
                    .iter()
                    .map(|ap| ap.label.trim())
                    .find(|lbl| !lbl.is_empty())
                    .map(ToString::to_string)
            })
    }

    pub fn find_spawn(
        &self,
        npc_name: &str,
        prefer_map: Option<u32>,
    ) -> Option<&MonsterSpawnEntry> {
        if normalize_quiz_text(npc_name).is_empty() {
            return None;
        }
        let has_open_field_spawn = self.spawns.iter().any(|s| {
            !is_safe_town_or_sect_map(s.map_id) && match_target_monster_name(&s.npc_name, npc_name)
        });
        if let Some(mid) = prefer_map {
            // Cho phép giữ đúng bản đồ môn phái (vd: Nga My 303 cho Mã Hầu) khi không có bãi dã ngoại
            // thay thế, đồng thời vẫn ưu tiên bãi dã ngoại ngoài thành khi tồn tại (vd: Heo rừng 202 vs 204).
            let allow_preferred = !is_capital_city_safe_map(mid)
                && (!is_sect_hunting_map(mid) || !has_open_field_spawn);
            if allow_preferred {
                if let Some(hit) = self
                    .spawns
                    .iter()
                    .find(|s| s.map_id == mid && match_target_monster_name(&s.npc_name, npc_name))
                {
                    return Some(hit);
                }
            }
        }
        // Prefer open hunting field maps over sect maps when both exist.
        self.spawns
            .iter()
            .find(|s| {
                !is_safe_town_or_sect_map(s.map_id)
                    && match_target_monster_name(&s.npc_name, npc_name)
            })
            .or_else(|| {
                self.spawns.iter().find(|s| {
                    !is_capital_city_safe_map(s.map_id)
                        && match_target_monster_name(&s.npc_name, npc_name)
                })
            })
            .or_else(|| {
                self.spawns
                    .iter()
                    .find(|s| match_target_monster_name(&s.npc_name, npc_name))
            })
    }

    pub fn find_quest_target(
        &self,
        quest_id: u32,
        prefer_map: Option<u32>,
    ) -> Option<(String, u32, i32, i32)> {
        let qt = self.quest_targets.iter().find(|q| q.task_id == quest_id)?;
        for ap in &qt.action_points {
            let has_open_field = ap
                .locations
                .iter()
                .any(|l| !is_safe_town_or_sect_map(l.map_id));
            if let Some(mid) = prefer_map {
                let allow_preferred = !is_capital_city_safe_map(mid)
                    && (!is_sect_hunting_map(mid) || !has_open_field);
                if allow_preferred {
                    if let Some(loc) = ap.locations.iter().find(|l| l.map_id == mid) {
                        return Some((ap.label.clone(), loc.map_id, loc.x_map, loc.y_map));
                    }
                }
            }
            if let Some(loc) = ap
                .locations
                .iter()
                .find(|l| !is_safe_town_or_sect_map(l.map_id))
            {
                return Some((ap.label.clone(), loc.map_id, loc.x_map, loc.y_map));
            }
            if let Some(loc) = ap
                .locations
                .iter()
                .find(|l| !is_capital_city_safe_map(l.map_id))
            {
                return Some((ap.label.clone(), loc.map_id, loc.x_map, loc.y_map));
            }
            if let Some(loc) = ap.locations.first() {
                return Some((ap.label.clone(), loc.map_id, loc.x_map, loc.y_map));
            }
        }
        None
    }

    /// Resolve a combat target from the authoritative monster-bai catalog.
    ///
    /// Quest action-point rows can contain several NPC/interaction locations
    /// on the current map. Those locations are valid for dialogue routing but
    /// are not necessarily a monster spawn (for example side quest 1827 has a
    /// "Thỏ xám" row in Đông Biện Kinh near the safe-zone statue). When a
    /// matching `sumon_tasks` entry exists, its map/spawn is the only valid
    /// combat destination; the quest action-point fallback is used only when
    /// no monster-bai row is available.
    pub fn find_combat_target(
        &self,
        quest_id: u32,
        target_name: Option<&str>,
        event_id: Option<u32>,
        prefer_map: Option<u32>,
    ) -> Option<(String, u32, i32, i32)> {
        if let Some(row) = crate::data_kb::quest_targets::mapping(quest_id) {
            // A correction cannot fall back to the description/event or a fuzzy spawn.
            let exact = |s: &&MonsterSpawnEntry| crate::goals::sumon::resolver::exact_name_matches(
                &s.npc_name, &row.actual_target_name);
            let spawn = self.spawns.iter().filter(exact)
                .find(|s| Some(s.map_id) == prefer_map)
                .or_else(|| self.spawns.iter().find(exact))?;
            return Some((row.actual_target_name.clone(), spawn.map_id, spawn.x_map, spawn.y_map));
        }
        let quest_name = self
            .find_quest_target(quest_id, None)
            .map(|(name, _, _, _)| name)
            .or_else(|| self.quest_target_label(quest_id));
        let wanted = quest_name
            .as_deref()
            .or(target_name)
            .map(normalize_quiz_text)
            .filter(|name| !name.is_empty());

        let matches_name = |task: &&SumonTaskEntry| {
            wanted
                .as_deref()
                .map(|name| {
                    let task_name = normalize_quiz_text(&task.npc_name);
                    task_name == name || task_name.contains(name) || name.contains(&task_name)
                })
                .unwrap_or(false)
        };

        // Prefer the explicit event row when it agrees with the mission
        // target. KTask[2951] is shared state, so a contradictory event is
        // deliberately ignored instead of overriding the mission catalog.
        if let Some(eid) = event_id {
            if let Some(task) = self
                .sumon_tasks
                .iter()
                .find(|task| task.event_id == Some(eid) && matches_name(task))
            {
                if let Some(map_id) = task.map_id {
                    if let Some(spawn) = task.spawn.as_ref() {
                        return Some((task.npc_name.clone(), map_id, spawn.x_map, spawn.y_map));
                    }
                    if let Some(sp) = self
                        .find_spawn(&task.npc_name, Some(map_id))
                        .filter(|s| s.map_id == map_id || prefer_map != Some(map_id))
                    {
                        return Some((task.npc_name.clone(), sp.map_id, sp.x_map, sp.y_map));
                    }
                    let (lx, ly) = lookup_learned_spawn(map_id, &task.npc_name).unwrap_or((0, 0));
                    return Some((task.npc_name.clone(), map_id, lx, ly));
                }
            }
        }

        // Side quest 1827 (`Mở rương chứa đồ` -> `Thỏ xám`) can be fulfilled on
        // any safe `Thỏ xám` hunting map. Prefer the nearest free portal map
        // (`Nam Biện Kinh 201` near Biện Kinh, `Tây Tuyền Châu 105` near Tuyền
        // Châu) and avoid Đông Biện Kinh (205) safe-zone/PK-zone congestion.
        if quest_id == 1827 {
            let preferred_map = match prefer_map {
                Some(200 | 201 | 202 | 205) => Some(201),
                Some(100 | 105) => Some(105),
                _ => None,
            };
            if let Some(mid) = preferred_map {
                if let Some(sp) = self.find_spawn("Thỏ xám", Some(mid)) {
                    let canonical = quest_name.clone().unwrap_or_else(|| sp.npc_name.clone());
                    return Some((canonical, sp.map_id, sp.x_map, sp.y_map));
                }
            }
        }

        // A matching monster-bai row is authoritative even when the current
        // map has a same-name dialogue/action-point row.
        if let Some(task) = self.sumon_tasks.iter().find(matches_name) {
            if let Some(map_id) = task.map_id {
                if let Some(spawn) = task.spawn.as_ref() {
                    return Some((task.npc_name.clone(), map_id, spawn.x_map, spawn.y_map));
                }
                if let Some(sp) = self
                    .find_spawn(&task.npc_name, Some(map_id))
                    .filter(|s| s.map_id == map_id || prefer_map != Some(map_id))
                {
                    return Some((task.npc_name.clone(), sp.map_id, sp.x_map, sp.y_map));
                }
                let (lx, ly) = lookup_learned_spawn(map_id, &task.npc_name).unwrap_or((0, 0));
                return Some((task.npc_name.clone(), map_id, lx, ly));
            }
        }

        self.find_quest_target(quest_id, prefer_map)
    }
}

fn scan_radius_tiles(util: &InstanceUtilityConfig) -> i32 {
    ((util.plugin_range / 80) as i32).clamp(15, 45)
}

fn target_distance_sq_from(snapshot: &WorldSnapshot, monster: &MonsterSnapshot, x: i64, y: i64) -> Option<i128> {
    let ram = snapshot.combat_ram.as_ref().filter(|ram| ram.coherent)?;
    let target = ram.targets.iter().find(|target|
        target.dw_id == monster.npc_id && target.npc_index == monster.npc_index)?;
    let dx = i128::from(target.mps.x) - i128::from(x);
    let dy = i128::from(target.mps.y) - i128::from(y);
    Some(dx * dx + dy * dy)
}

fn configured_target_distance_sq(snapshot: &WorldSnapshot, monster: &MonsterSnapshot) -> Option<i128> {
    let own = snapshot.position_mps?;
    target_distance_sq_from(snapshot, monster, i64::from(own.x), i64::from(own.y))
}

fn monster_dist_sq(snapshot: &WorldSnapshot, monster: &MonsterSnapshot) -> i64 {
    let cur_x = snapshot.pos_x.unwrap_or(monster.pos_x);
    let cur_y = snapshot.pos_y.unwrap_or(monster.pos_y);
    let dx = i64::from(monster.pos_x - cur_x);
    let dy = i64::from(monster.pos_y - cur_y);
    dx * dx + dy * dy
}

fn combat_identity_present(snapshot: &WorldSnapshot, monster: &MonsterSnapshot) -> bool {
    snapshot.combat_ram.as_ref().is_none_or(|ram| !ram.coherent
        || ram.targets.iter().any(|target| target.dw_id == monster.npc_id
            && target.npc_index == monster.npc_index && target.map_id == monster.map_id
            && target.hp == monster.hp && target.hp_max == monster.hp_max))
}

fn monster_matches(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    monster: &MonsterSnapshot,
    target_name: &str,
    spawn_anchor: Option<(i32, i32)>,
) -> bool {
    let needle = normalize_quiz_text(target_name);
    let cur_x = snapshot.pos_x.unwrap_or(0);
    let cur_y = snapshot.pos_y.unwrap_or(0);
    let radius = scan_radius_tiles(util);
    let dist_sq = monster_dist_sq(snapshot, monster);
    let dist = (monster.pos_x - cur_x).abs() + (monster.pos_y - cur_y).abs();
    // SPEC_12 Priority Near Target: any living target within Euclidean <= 15 tiles
    // ALWAYS qualifies immediately regardless of `around_point` or patrol anchor.
    let near_priority = dist_sq <= NEAR_PRIORITY_RADIUS_SQ;
    let coherent = snapshot.combat_ram.as_ref().is_some_and(|ram| ram.coherent);
    let within_anchor = if coherent && util.around_point {
        spawn_anchor.is_none_or(|(x, y)| target_distance_sq_from(snapshot, monster,
            i64::from(x) * 256, i64::from(y) * 512)
            .is_some_and(|distance| distance <= i128::from(util.plugin_range.clamp(100, 2000)).pow(2)))
    } else if near_priority {
        true
    } else if util.around_point {
        spawn_anchor
            .map(|(sx, sy)| (monster.pos_x - sx).abs() + (monster.pos_y - sy).abs() <= radius)
            .unwrap_or(true)
    } else {
        true
    };
    combat_identity_present(snapshot, monster)
        && monster.kind == 0
        && monster.hp > 0
        && monster.pos_x > 0
        && monster.pos_y > 0
        && snapshot
            .map_id
            .map(|map_id| monster.map_id == map_id)
            .unwrap_or(true)
        && if coherent {
            configured_target_distance_sq(snapshot, monster).is_some_and(|distance|
                distance <= i128::from(util.plugin_range.clamp(100, 2000)).pow(2))
        } else {
            near_priority || dist <= radius
        }
        && within_anchor
        && (needle.is_empty() || crate::goals::sumon::resolver::exact_name_matches(&monster.name, target_name))
}

fn other_players_near(snapshot: &WorldSnapshot, x: i32, y: i32, radius_tiles: i32) -> usize {
    let self_id = snapshot.self_npc_id.unwrap_or(0);
    let cur_map = snapshot.map_id;
    snapshot
        .nearby_players
        .iter()
        .filter(|p| {
            p.npc_id != self_id
                && cur_map.map(|m| p.map_id == 0 || p.map_id == m).unwrap_or(true)
                && (p.pos_x - x).abs() + (p.pos_y - y).abs() <= radius_tiles
        })
        .count()
}

fn target_priority_key(snapshot: &WorldSnapshot, monster: &MonsterSnapshot) -> (u8, u8, i128) {
    let players = other_players_near(snapshot, monster.pos_x, monster.pos_y, 6);
    let contested_tier: u8 = if players == 0 {
        0
    } else if players == 1 {
        1
    } else {
        2
    };
    // Khi có người chơi khác cạnh bãi (`players > 0`): ưu tiên quái đầy máu (Anti-KS).
    // Khi đánh solo (`players == 0`): ưu tiên dứt điểm quái khớp nhiệm vụ đang dở máu (`0 < hp < hp_max`)!
    let damaged_tier: u8 = if players == 0 {
        if monster.hp > 0 && monster.hp < monster.hp_max {
            0
        } else {
            1
        }
    } else if monster.hp >= monster.hp_max {
        0
    } else {
        1
    };
    (contested_tier, damaged_tier, configured_target_distance_sq(snapshot, monster)
        .unwrap_or_else(|| i128::from(monster_dist_sq(snapshot, monster))))
}

fn plan_deterministic_dismount(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    tracker: &mut CombatTracker,
) -> Option<StepPlan> {
    if !snapshot.is_mounted {
        tracker.last_dismount_sent_ms = None;
        return None;
    }
    if snapshot.sect_id == Some(6) && util.equip_duong_gia_horse {
        return None;
    }
    let now_ms = snapshot.captured_at_ms;
    if let Some(sent_ms) = tracker.last_dismount_sent_ms {
        if now_ms.saturating_sub(sent_ms) < DISMOUNT_VERIFY_COOLDOWN_MS {
            return Some(StepPlan::WaitObserving {
                reason: "Đang chờ xác nhận xuống ngựa (is_mounted == false)".to_string(),
                wait_ms: 150,
            });
        }
    }
    tracker.last_dismount_sent_ms = Some(now_ms);
    tracker.reset_attack_watchdog();
    Some(StepPlan::Execute(QuestAction::ToggleHorse))
}

fn pick_open_meadow_reposition_spot(
    snapshot: &WorldSnapshot,
    tracker: &mut CombatTracker,
    cur_map: u32,
    target_name: &str,
    mission_key: Option<(u32, u32)>,
    fallback_anchor: (i32, i32),
) -> (i32, i32) {
    let now_ms = snapshot.captured_at_ms;
    let cur_x = snapshot.pos_x.unwrap_or(fallback_anchor.0);
    let cur_y = snapshot.pos_y.unwrap_or(fallback_anchor.1);
    for spot in spawn_memory::list_ranked_spawns(cur_map, target_name, mission_key) {
        if spot.boss_risk_hits == 0
            && (spot.x - cur_x).abs() + (spot.y - cur_y).abs() > FENCE_CLUSTER_RADIUS_TILES
            && !tracker.is_in_blocked_combat_spot(cur_map, spot.x, spot.y, now_ms)
            && !is_near_exit_portal(cur_map, spot.x, spot.y, PORTAL_SAFE_BUFFER_TILES)
        {
            return (spot.x, spot.y);
        }
    }
    for step in 0..12 {
        let old = tracker.spawn_rotation_index;
        tracker.spawn_rotation_index = old.wrapping_add(step);
        let (mut wx, mut wy) = tracker.spawn_waypoint(fallback_anchor.0, fallback_anchor.1);
        tracker.spawn_rotation_index = old;
        if cur_map == 327 {
            wy = wy.max(176);
            wx = wx.max(172);
        }
        if (wx - cur_x).abs() + (wy - cur_y).abs() > FENCE_CLUSTER_RADIUS_TILES
            && !tracker.is_in_blocked_combat_spot(cur_map, wx, wy, now_ms)
            && !is_near_exit_portal(cur_map, wx, wy, PORTAL_SAFE_BUFFER_TILES)
        {
            tracker.spawn_rotation_index = old.wrapping_add(step + 1);
            return (wx, wy);
        }
    }
    let mut tx = if cur_map == 327 { 178 } else { fallback_anchor.0 + 8 };
    let mut ty = if cur_map == 327 { 178 } else { fallback_anchor.1 + 6 };
    if is_near_exit_portal(cur_map, tx, ty, PORTAL_SAFE_BUFFER_TILES) {
        tx = tx.saturating_add(8);
        ty = ty.saturating_add(8);
    }
    (tx, ty)
}

fn find_nearest_matching_monster<'a>(
    snapshot: &'a WorldSnapshot,
    util: &InstanceUtilityConfig,
    target_name: &str,
    spawn_anchor: Option<(i32, i32)>,
    tracker: &mut CombatTracker,
    now_ms: u64,
) -> Option<&'a MonsterSnapshot> {
    let cur_map = snapshot.map_id.unwrap_or(0);
    let avoid_crowd = tracker
        .anti_ks_avoid_crowd_until_ms
        .is_some_and(|until| now_ms < until);
    // 1. Strict priority: living non-blacklisted target within Euclidean <= 18 tiles,
    //    preferring uncontested full-HP mobs away from AoE bot stacks & blocked fence spots.
    let near = snapshot
        .nearby_monsters
        .iter()
        .filter(|m| {
            let map327_hut_aggro_trap = cur_map == 327 && m.pos_x >= 180 && m.pos_y >= 178;
            monster_dist_sq(snapshot, m) <= NEAR_PRIORITY_RADIUS_SQ
                && !map327_hut_aggro_trap
                && monster_matches(snapshot, util, m, target_name, None)
                && !is_point_near_hostile_boss(snapshot, target_name, m.pos_x, m.pos_y, 8)
                && !tracker.is_in_blocked_combat_spot(cur_map, m.pos_x, m.pos_y, now_ms)
                && !tracker.is_blacklisted(m.npc_id, now_ms)
                && (!avoid_crowd || other_players_near(snapshot, m.pos_x, m.pos_y, 7) < 2)
        })
        .min_by_key(|m| target_priority_key(snapshot, m));
    if near.is_some() {
        return near;
    }
    // 2. Otherwise nearest matching target within scan_radius_tiles
    snapshot
        .nearby_monsters
        .iter()
        .filter(|m| {
            let map327_hut_aggro_trap = cur_map == 327 && m.pos_x >= 180 && m.pos_y >= 178;
            !map327_hut_aggro_trap
                && monster_matches(snapshot, util, m, target_name, spawn_anchor)
                && !is_point_near_hostile_boss(snapshot, target_name, m.pos_x, m.pos_y, 8)
                && (!avoid_crowd || other_players_near(snapshot, m.pos_x, m.pos_y, 7) < 2)
        })
        .filter(|m| !tracker.is_blacklisted(m.npc_id, now_ms))
        .min_by_key(|m| target_priority_key(snapshot, m))
}

fn plan_combat_setup(snapshot: &WorldSnapshot, util: &InstanceUtilityConfig) -> Option<StepPlan> {
    if snapshot.combat_ram.is_some() {
        if let Some(trigger) = super::weapon_manager::plan_weapon_guard(snapshot,util) {
            if let Some(action) = trigger.action {return Some(StepPlan::Execute(action));}
        }
        return Some(match super::combat_readiness::normal_attack(snapshot) {
            Some(skill_id) if snapshot.right_skill_id != Some(skill_id) =>
                StepPlan::Execute(QuestAction::NativeSetShortcutSkill {skill_id,is_right:true}),
            Some(_) => return None,
            None => StepPlan::EscalateUnknown { reason_code:"COMBAT_CAST_BLOCKED".into(),
                detail:"Native weapon normal skill missing, unlearned, passive, zero-range or broken weapon".into() },
        });
    }
    if let (Some(sect_id), Some(level)) = (snapshot.sect_id.filter(|&id| id > 0), snapshot.level) {
        if let Some(spec) = SectWeaponsCatalog::global().find_branch(sect_id, snapshot.branch_id) {
            let equipped_ok = find_equipped_weapon(snapshot)
                .map(|item| is_valid_sect_weapon(item, spec, level))
                .unwrap_or(false);
            if !equipped_ok {
                if let Some(item) = find_best_bag_sect_weapon(snapshot, spec, level) {
                    return Some(StepPlan::Execute(QuestAction::NativeUseItem {
                        n_idx: item.n_idx,
                    }));
                }
            }
        }
    }

    let plugin_skill_empty = util.plugin_skills.is_empty();
    let shortcut_empty =
        snapshot.left_skill_id.unwrap_or(0) == 0 && snapshot.right_skill_id.unwrap_or(0) == 0;
    if util.auto_bind_basic_skill && (plugin_skill_empty || shortcut_empty) {
        let skill_id = if snapshot.sect_id == Some(2) && snapshot.branch_id == Some(15) {
            [SKILL_VODANG_KY_KINH, SKILL_VODANG_BUT_PHAP]
                .into_iter()
                .find(|&skill| snapshot.has_skill(u32::from(skill)))
        } else {
            util.plugin_skills
                .iter()
                .filter(|skill| skill.skill_id > 0)
                .find(|skill| snapshot.has_skill(u32::from(skill.skill_id)))
                .map(|skill| skill.skill_id)
                .or_else(|| {
                    snapshot
                        .learned_skills
                        .iter()
                        .find(|sk| sk.level > 0 && sk.skill_id > 0 && sk.skill_id <= u32::from(u16::MAX))
                        .map(|sk| sk.skill_id as u16)
                })
        };
        if let Some(skill_id) = skill_id {
            if snapshot.right_skill_id != Some(skill_id) {
                return Some(StepPlan::Execute(QuestAction::NativeSetShortcutSkill {
                    skill_id,
                    is_right: true,
                }));
            }
        }
    }
    None
}

fn plan_locked_target(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    tracker: &mut CombatTracker,
    target_name: &str,
    spawn_anchor: Option<(i32, i32)>,
) -> Option<StepPlan> {
    let now_ms = snapshot.captured_at_ms;
    let cur_map = snapshot.map_id.unwrap_or(0);
    if snapshot.skill_wheel_open == Some(false) {
        // UI downtime is not an attempted fight, and cannot consume a combat
        // recovery or masquerade as a fence/terrain failure.
        tracker.reset_attack_watchdog();
        return Some(match crate::core::arbitrator::combat_ui_restore_action(snapshot) {
            Some(action) => StepPlan::Execute(action),
            None => StepPlan::WaitObserving {
                reason: "Chờ UI chiến đấu sẵn sàng; giữ khóa mục tiêu".into(), wait_ms: 150,
            },
        });
    }
    if snapshot.entities_read_ok != Some(true) {
        return Some(StepPlan::WaitObserving {
            reason: "NpcPool đọc lỗi — giữ khóa, chưa xác nhận mục tiêu biến mất".into(),
            wait_ms: 150,
        });
    }
    let needle = normalize_quiz_text(target_name);
        let (mob, newly_locked, engaged_flag) = if let Some(mut lock) = tracker.locked {
            if let Some(mob) = snapshot
                .nearby_monsters
                .iter()
                .find(|m| m.npc_id == lock.npc_id && combat_identity_present(snapshot, m))
            {
                let cur_x = snapshot.pos_x.unwrap_or(mob.pos_x);
                let cur_y = snapshot.pos_y.unwrap_or(mob.pos_y);
                let locked_dist = (mob.pos_x - cur_x).abs() + (mob.pos_y - cur_y).abs();

                // Điều kiện nhả khóa #1: Quái xác nhận đã chết (`hp <= 0`)
                if mob.hp <= 0 {
                    let had_attacked = tracker.attacks_sent_in_range > 0
                        || lock.engaged
                        || locked_dist <= POST_KILL_LOOT_RADIUS_TILES;
                    tracker.record_release(lock.npc_id, 0, locked_dist, "dead");
                    tracker.clear_lock();
                    if had_attacked {
                        tracker.open_post_kill_loot_window(now_ms);
                        super::loot_collector::open_post_kill_batch(snapshot);
                        tracker.no_credit_kill_streak =
                            tracker.no_credit_kill_streak.saturating_add(1);
                        if !tracker_has_unfinished_combat(snapshot, tracker, Some(target_name)) {
                            if let Some((loot_act, _)) = select_next_loot_action_filtered(
                                snapshot,
                                util,
                                POST_KILL_LOOT_RADIUS_TILES,
                                false,
                            ) {
                                tracker.renew_post_kill_loot_window(now_ms);
                                return Some(StepPlan::Execute(loot_act));
                            }
                        }
                    }
                    return Some(StepPlan::WaitObserving {
                        reason: "Mục tiêu đã chết — chờ KObjSet tươi trước mục tiêu kế tiếp".into(),
                        wait_ms: 120,
                    });
                }

                // Điều kiện nhả khóa #4: Mục tiêu không còn khớp nhiệm vụ / rơi vào danh sách chặn / không phải quái
                let map_ok = snapshot
                    .map_id
                    .map(|mid| mob.map_id == mid)
                    .unwrap_or(true);
                let name_ok =
                    needle.is_empty() || crate::goals::sumon::resolver::exact_name_matches(&mob.name, target_name);
                if mob.hp < lock.hp || lock.engaged {
                    tracker.blacklist_until_ms.remove(&mob.npc_id);
                }
                let valid_monster = mob.kind == 0
                    && map_ok
                    && name_ok
                    && (lock.engaged || !tracker.is_blacklisted(mob.npc_id, now_ms));
                if !valid_monster {
                    return Some(StepPlan::EscalateUnknown {
                        reason_code: "COMBAT_LOCK_IDENTITY_CHANGED".into(),
                        detail: format!("Mục tiêu khóa #{} đổi miền/map/tên; chưa có bằng chứng chết", lock.npc_id),
                    });
                }

                // SPEC_20 STRICT STICKY TARGET LOCK:
                // Tuyệt đối KHÔNG đổi sang con quái khác gần hơn trong khi mục tiêu đang khóa còn sống (`hp > 0`)!
                lock.missing_ticks = 0;
                if mob.hp < lock.hp {
                    lock.engaged = true;
                    tracker.locked_recovery_attempts = 0;
                    tracker.attacks_sent_in_range = 0;
                    tracker.last_hp_drop_ms = Some(now_ms);
                } else if mob.hp < mob.hp_max {
                    lock.engaged = true;
                }
                lock.hp = mob.hp;
                lock.hp_max = mob.hp_max;
                lock.npc_index = mob.npc_index;
                tracker.locked = Some(lock);
                (mob.clone(), false, lock.engaged)
            } else {
                // Absence can release a stale lock, but never proves death or grants loot.
                lock.missing_ticks = lock.missing_ticks.saturating_add(1);
                if lock.missing_ticks < MISSING_TARGET_CONFIRM_TICKS {
                    tracker.locked = Some(lock);
                    return Some(StepPlan::WaitObserving {
                        reason: format!(
                            "Giữ khóa mục tiêu #{} chờ xác nhận NpcPool ({}/{})",
                            lock.npc_id, lock.missing_ticks, MISSING_TARGET_CONFIRM_TICKS
                        ),
                        wait_ms: 120,
                    });
                }
                tracker.record_release(lock.npc_id, lock.hp, 0, "target_unavailable");
                tracker.clear_lock();
                tracker.close_post_kill_loot_window();
                return Some(StepPlan::WaitObserving {
                    reason: "Mục tiêu rời pool/map — nhả khóa và quét lại, chưa xác nhận chết".into(),
                    wait_ms: 120,
                });
            }
        } else {
            let Some(mob) = find_nearest_matching_monster(
                snapshot,
                util,
                target_name,
                spawn_anchor,
                tracker,
                now_ms,
            ) else {
                // SPEC_12 Self-Unstick Blacklist vs SPEC_23 Fence Obstacle Blacklist:
                // Tuyệt đối KHÔNG gỡ blacklist nếu đang có dấu hiệu kẹt hàng rào (`fence_stuck_hits`
                // hoặc đứng trong `blocked_combat_spots`) — thay vào đó trả `None` để chạy sang bãi thoáng!
                let cur_x_now = snapshot.pos_x.unwrap_or(0);
                let cur_y_now = snapshot.pos_y.unwrap_or(0);
                let fence_active = !tracker.fence_stuck_hits.is_empty()
                    || tracker.is_in_blocked_combat_spot(cur_map, cur_x_now, cur_y_now, now_ms);
                if fence_active {
                    let anchor = spawn_anchor.unwrap_or((cur_x_now, cur_y_now));
                    let (rx, ry) = pick_open_meadow_reposition_spot(
                        snapshot,
                        tracker,
                        cur_map,
                        target_name,
                        None,
                        anchor,
                    );
                    if (rx - cur_x_now).abs() + (ry - cur_y_now).abs() > 3 {
                        return Some(plan_walk_step(snapshot, rx, ry));
                    }
                    return None;
                }
                // SkipStuckMonster expiry is by dwID. No nearest-target bypass of the lease.
                return None;
            };
            let engaged = mob.hp < mob.hp_max;
            tracker.locked = Some(LockedTarget {
                npc_id: mob.npc_id,
                npc_index: mob.npc_index,
                hp: mob.hp,
                hp_max: mob.hp_max,
                engaged,
                missing_ticks: 0,
            });
            tracker.reset_attack_watchdog();
            tracker.empty_spawn_since_ms = None;
            (mob.clone(), true, engaged)
        };

        let cur_x = snapshot.pos_x.unwrap_or(mob.pos_x);
        let cur_y = snapshot.pos_y.unwrap_or(mob.pos_y);
        let dist = (mob.pos_x - cur_x).abs() + (mob.pos_y - cur_y).abs();

        if snapshot.combat_ram.is_some() {
            if let Some(plan) = plan_combat_setup(snapshot,util) {
                return Some(plan);
            }
        }

        // Movement-only state cannot arm a cast. Preserve the living lock and
        // return to the verified quest field; death/loot above retain priority.
        if snapshot.combat_ram.as_ref().is_some_and(|r| r.right_target_moves_only == Some(true)) {
            tracker.reset_attack_watchdog();
            if let Some((mission_id, _)) = tracker.last_mission_progress {
                return crate::game_api::combat::approach_combat_field(snapshot, mission_id);
            }
            return Some(StepPlan::EscalateUnknown {
                reason_code: "COMBAT_FIELD_UNAVAILABLE".into(),
                detail: "Living target retained; movement-only state lacks mission context".into(),
            });
        }

        // SPEC_23 PHẦN 1: Xuống ngựa tất định — CHỈ phát `ToggleHorse` khi `snapshot.is_mounted == true`.
        // Tuyệt đối không bao giờ bấm `ToggleHorse` khi `is_mounted == false`!
        if let Some(dismount_step) = plan_deterministic_dismount(snapshot, util, tracker) {
            return Some(dismount_step);
        }

        // Điều kiện nhả khóa #3: Watchdog không tụt máu khi đứng sát (`dist <= 4`, `!is_moving` hoặc `dist <= 2`).
        // Mục tiêu đang mất máu (`hp < hp_max`) hoặc đã giao tranh được giữ >= 8.0s (và 20.0s nếu tay không chưa có vũ khí) trước khi nhả!
        let unarmed_on_damaged = mob.hp < mob.hp_max
            && !snapshot.bag_items.is_empty()
            && crate::missions::kht2::common::weapon_manager::find_equipped_weapon(snapshot)
                .is_none();
        let watchdog_ms = if unarmed_on_damaged {
            20_000
        } else if mob.hp < mob.hp_max || engaged_flag {
            DAMAGED_TARGET_NO_DAMAGE_WATCHDOG_MS
        } else {
            NO_DAMAGE_WATCHDOG_MS
        };
        let effective_watchdog_ms = if snapshot.is_moving && dist > 0 {
            // Đang trong trạng thái is_moving ở cự ly sát (dist = 1..2, vd kẹt góc đá): cho 10s trước khi nhả khóa
            // để không nhả sớm khi đang bước vào tầm đánh (bảo toàn u94) nhưng cũng không treo hàng trăm giây.
            watchdog_ms.max(10_000)
        } else {
            watchdog_ms
        };
        if dist <= 4
            && (!snapshot.is_moving || dist <= 2)
            && tracker.no_damage_timed_out_with(now_ms, effective_watchdog_ms)
        {
            // NhiemVuSuMonGoal root.26/27: unchanged HP -> temporary ID lease -> rotation.
            // Durations remain explicit ATFarm policy; source capture timeouts are unresolved.
            tracker.blacklist_until_ms.insert(mob.npc_id,now_ms.saturating_add(TARGET_BLACKLIST_MS));
            tracker.record_fence_stuck_hit(cur_map,cur_x,cur_y,now_ms);
            tracker.record_release(mob.npc_id,mob.hp,dist,"stuck_hp_unchanged");
            tracker.clear_lock();
            tracker.clear_move_anchor();
            tracker.spawn_rotation_index = tracker.spawn_rotation_index.wrapping_add(1);
            let anchor = spawn_anchor.unwrap_or((cur_x,cur_y));
            let waypoint = pick_open_meadow_reposition_spot(snapshot,tracker,cur_map,target_name,None,anchor);
            return Some(plan_walk_step(snapshot,waypoint.0,waypoint.1));
        }

        if newly_locked {
            tracker.clear_move_anchor();
            record_learned_spawn(mob.map_id, &mob.name, mob.pos_x, mob.pos_y);
            if !target_name.trim().is_empty() {
                record_learned_spawn(mob.map_id, target_name, mob.pos_x, mob.pos_y);
            }
            return Some(StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: mob.npc_id,
                npc_index: mob.npc_index,
            }));
        }

        if snapshot.combat_ram.is_some() {
            let Some(outside) = super::combat_readiness::needs_closer_approach(snapshot, mob.npc_id) else {
                return Some(StepPlan::EscalateUnknown {
                    reason_code:"COMBAT_RANGE_UNKNOWN".into(),detail:"Exact target MPS/radius unavailable".into(),
                });
            };
            if outside {
                tracker.reset_attack_watchdog();
                let destination = super::combat_readiness::target(snapshot,mob.npc_id)?;
                if snapshot.is_moving {
                    if let Some((prev_id, prev_x, prev_y, prev_ms)) = tracker.last_chase_walk {
                        let shift_x = i64::from(destination.x) - i64::from(prev_x);
                        let shift_y = i64::from(destination.y) - i64::from(prev_y);
                        if prev_id == mob.npc_id
                            && now_ms.saturating_sub(prev_ms) < CHASE_WALK_DEDUP_MS
                            && shift_x * shift_x + shift_y * shift_y <= CHASE_WALK_SHIFT_MPS_SQ
                        {
                            return Some(StepPlan::WaitObserving {
                                reason: format!("Đang áp sát '{}' ({}/{})", mob.name, mob.pos_x, mob.pos_y),
                                wait_ms: 150,
                            });
                        }
                    }
                }
                tracker.last_chase_walk = Some((mob.npc_id, destination.x, destination.y, now_ms));
                return Some(super::world_navigator::plan_walk_mps(snapshot,destination));
            }
            // Arrival ends the navigation watchdog; combat owns the stationary interval.
            super::world_navigator::reset_terrain_navigation_session(&snapshot.device_id);
            tracker.record_in_range_attack(ATTACK_BURST_REPEATS,now_ms);
            return Some(StepPlan::Execute(QuestAction::NativeAttackBurst {repeats:1,interval_ms:180}));
        }

        if dist > ATTACK_RANGE {
            // Never accumulate walk/turn time into the no-damage combat watchdog!
            tracker.reset_attack_watchdog();
            let (stalled, _) = tracker.observe_move_stall(cur_map, cur_x, cur_y, now_ms);
            // Combat-Interrupt-On-Sight: if we were patrolling (`is_moving == true`) and haven't
            // issued a direct chase toward THIS locked monster yet, interrupt immediately!
            let needs_interrupt_chase = tracker.chasing_npc_id != Some(mob.npc_id);
            if util.chase_target && (!snapshot.is_moving || stalled || needs_interrupt_chase) {
                if stalled {
                    tracker.clear_move_anchor();
                    return Some(StepPlan::Execute(tracker.next_unstick_nudge_toward(
                        cur_x, cur_y, mob.pos_x, mob.pos_y,
                    )));
                }
                tracker.chasing_npc_id = Some(mob.npc_id);
                return Some(StepPlan::Execute(next_walk_action(
                    snapshot, mob.pos_x, mob.pos_y,
                )));
            }
            return Some(StepPlan::WaitObserving {
                reason: format!(
                    "Đang áp sát '{}' tại {}/{} (khoảng cách {})",
                    mob.name, mob.pos_x, mob.pos_y, dist
                ),
                wait_ms: 150,
            });
        }

        tracker.clear_move_anchor();
        // SPEC_24 Melee Close-In: ở cự ly 3..5 ô nếu đã tung >= 1 loạt đòn mà mục tiêu chưa hề tụt máu,
        // bước áp sát thẳng tới `dist <= 2` để đòn đánh cận chiến & chạm tọa độ chiếu luôn trúng 100%.
        if dist >= 3
            && !snapshot.is_moving
            && tracker.attacks_sent_in_range >= MIN_IN_RANGE_ATTACKS_FOR_WATCHDOG
            && mob.hp >= mob.hp_max
            && util.chase_target
        {
            tracker.reset_attack_watchdog();
            tracker.chasing_npc_id = Some(mob.npc_id);
            return Some(StepPlan::Execute(next_walk_action(
                snapshot, mob.pos_x, mob.pos_y,
            )));
        }
        // SPEC_24 Reticle Re-Tap: CHỈ chạm lại tọa độ chiếu khi mục tiêu chưa tụt máu (`hp >= hp_max`)
        // để tránh chạm nhầm nền đất làm hủy auto-attack trên quái đang tụt máu (`0 < hp < hp_max`).
        let reselect_ready = tracker
            .last_reselect_ms
            .is_none_or(|ts| now_ms.saturating_sub(ts) >= 3_000);
        let no_drop_2500ms = tracker
            .last_hp_drop_ms
            .is_some_and(|ts| now_ms.saturating_sub(ts) >= 2_500);
        if dist <= 2
            && mob.hp >= mob.hp_max
            && tracker.attacks_sent_in_range >= MIN_IN_RANGE_ATTACKS_FOR_WATCHDOG.saturating_mul(3)
            && no_drop_2500ms
            && reselect_ready
        {
            tracker.last_reselect_ms = Some(now_ms);
            return Some(StepPlan::Execute(QuestAction::NativeSelectNpc {
                npc_id: mob.npc_id,
                npc_index: mob.npc_index,
            }));
        }
        if !snapshot.is_moving || dist <= 2 {
            tracker.record_in_range_attack(ATTACK_BURST_REPEATS, now_ms);
        } else {
            // Đang bước áp sát 3..5 ô vào tầm đánh cận chiến: không tính thời gian chạy bộ vào watchdog!
            tracker.reset_attack_watchdog();
        }
        Some(StepPlan::Execute(QuestAction::NativeAttackBurst {
            repeats: ATTACK_BURST_REPEATS,
            interval_ms: ATTACK_BURST_INTERVAL_MS,
        }))
}

#[cfg(test)]
#[test]
fn u203_native_rejection_reacquires_without_loot_and_bounds_same_identity() {
    let s = crate::test_support::snapshot(203_001, 0x100000, true, 1000);
    let key = s.session_identity();
    reset_combat_session(&s.device_id);
    for attempt in 1..=3 {
        let mut trackers = combat_trackers().lock().unwrap();
        let tracker = trackers.entry(key.clone()).or_default();
        tracker.locked = Some(LockedTarget {
            npc_id: 42, npc_index: 2, hp: 40, hp_max: 100, engaged: true, missing_ticks: 0,
        });
        tracker.open_post_kill_loot_window(s.captured_at_ms);
        drop(trackers);
        assert_eq!(invalidate_rejected_target(&s), attempt);
        assert_eq!(current_locked_target_npc_id(&s), None);
        assert!(!session_has_post_kill_loot(&s));
        assert_eq!(take_combat_release_event(&s).unwrap().reason, "target_unavailable");
    }
    reset_combat_session(&s.device_id);
}

#[cfg(test)]
#[test]
fn u201_exact_mps_search_range_and_anchor_reject_stale_candidates() {
    use atfarm_contracts::game_state::{CombatRamSnapshot, CombatTargetSnapshot};
    let mut s = crate::test_support::snapshot(201_001, 0x100000, true, 1000);
    s.map_id = Some(202);
    s.pos_x = Some(200);
    s.pos_y = Some(200);
    s.position_mps = Some(atfarm_contracts::MpsCoord { x: 51200, y: 102400 });
    let mob = MonsterSnapshot { npc_id: 42, npc_index: 2, name: "mob".into(),
        map_id: 202, pos_x: 200, pos_y: 200, kind: 0, hp: 100, hp_max: 100, ..Default::default() };
    s.combat_ram = Some(CombatRamSnapshot { coherent: true, targets: vec![
        CombatTargetSnapshot { dw_id: 42, npc_index: 2, map_id: 202, hp: 100, hp_max: 100,
            mps: atfarm_contracts::MpsCoord { x: 51300, y: 102400 } }
    ], ..Default::default() });
    let mut util = InstanceUtilityConfig { plugin_range: 100, around_point: false, ..Default::default() };
    assert!(monster_matches(&s, &util, &mob, "mob", None));
    s.combat_ram.as_mut().unwrap().targets[0].mps.x += 1;
    assert!(!monster_matches(&s, &util, &mob, "mob", None));
    util.plugin_range = 2000;
    s.combat_ram.as_mut().unwrap().targets[0].mps.y += 1900;
    assert!(monster_matches(&s, &util, &mob, "mob", None));
    s.combat_ram.as_mut().unwrap().targets[0].mps.y = 104401;
    assert!(!monster_matches(&s, &util, &mob, "mob", None));
    s.combat_ram.as_mut().unwrap().targets[0].mps = s.position_mps.unwrap();
    util.around_point = true;
    assert!(!monster_matches(&s, &util, &mob, "mob", Some((200, 204))));
    assert!(monster_matches(&s, &util, &mob, "mob", Some((200, 203))));
    s.combat_ram.as_mut().unwrap().targets[0].dw_id = 43;
    assert!(!monster_matches(&s, &util, &mob, "mob", None));
    util.plugin_range = u32::MAX;
    assert!(!monster_matches(&s, &util, &mob, "mob", None));
}

#[cfg(test)]
#[test]
fn u200_pool_absence_and_read_errors_never_open_post_kill_loot() {
    let mut snapshot = crate::test_support::snapshot(200_001,0x100000,true,1000);
    snapshot.map_id = Some(202);
    snapshot.entities_read_ok = Some(true);
    snapshot.skill_wheel_open = Some(true);
    let mut tracker = CombatTracker::new();
    tracker.locked = Some(LockedTarget {
        npc_id:42,npc_index:2,hp:40,hp_max:100,engaged:true,missing_ticks:0,
    });
    tracker.attacks_sent_in_range = 3;
    for _ in 0..5 {
        snapshot.entities_read_ok = Some(false);
        assert!(matches!(plan_locked_target(&snapshot,&Default::default(),&mut tracker,"mob",None),
            Some(StepPlan::WaitObserving{..})));
        assert_eq!(tracker.locked.unwrap().missing_ticks,0);
    }
    snapshot.entities_read_ok = Some(true);
    for _ in 0..MISSING_TARGET_CONFIRM_TICKS {
        snapshot.captured_at_ms += 150;
        assert!(matches!(plan_locked_target(&snapshot,&Default::default(),&mut tracker,"mob",None),
            Some(StepPlan::WaitObserving{..})));
    }
    assert!(tracker.locked.is_none());
    assert!(tracker.post_kill_loot_opened_ms.is_none());
    assert_eq!(tracker.no_credit_kill_streak,0);
    assert_eq!(tracker.take_release_event().unwrap().reason,"target_unavailable");
    tracker.locked = Some(LockedTarget {
        npc_id:42,npc_index:2,hp:40,hp_max:100,engaged:true,missing_ticks:0,
    });
    snapshot.nearby_monsters.push(MonsterSnapshot {
        npc_id:42,npc_index:2,kind:0,map_id:202,hp:0,hp_max:100,..Default::default()
    });
    let _ = plan_locked_target(&snapshot,&Default::default(),&mut tracker,"mob",None);
    assert!(tracker.locked.is_none());
    assert!(tracker.post_kill_loot_opened_ms.is_some());
    assert_eq!(tracker.take_release_event().unwrap().reason,"dead");
}

#[cfg(test)]
    #[test]
    fn u179_hp_stagnation_skips_only_dwid_without_credit_or_loot() {
        let mut s=crate::test_support::snapshot(179,0x100000,true,50_000);
        s.map_id=Some(407);s.pos_x=Some(192);s.pos_y=Some(199);
        s.entities_read_ok=Some(true);s.skill_wheel_open=Some(true);
        s.nearby_monsters=vec![MonsterSnapshot{npc_id:1001,npc_index:2,kind:0,
            name:"Muỗi độc".into(),hp:100,hp_max:100,map_id:407,pos_x:192,pos_y:199,
            ..Default::default()}];
        let s=crate::test_support::with_clear_terrain(&s);
        let mut tracker=CombatTracker::default();
        tracker.reset_context(407,"Muỗi độc");
        tracker.locked=Some(LockedTarget{npc_id:1001,npc_index:2,hp:100,hp_max:100,
            engaged:false,missing_ticks:0});
        tracker.attacks_sent_in_range=3;tracker.attack_started_ms=Some(40_000);
        tracker.last_hp_drop_ms=Some(40_000);
        let result=plan_locked_target(&s,&InstanceUtilityConfig::default(),&mut tracker,
            "Muỗi độc",Some((192,199)));
        assert!(result.is_some());
        assert_eq!(tracker.locked_target_id(),None);
        assert!(tracker.is_blacklisted(1001,50_000));
        assert!(!tracker.is_blacklisted(1002,50_000),"Same name on another dwID remains eligible");
        assert!(tracker.post_kill_loot_opened_ms.is_none());
        assert_eq!(tracker.take_release_event().unwrap().reason,"stuck_hp_unchanged");
        assert!(!tracker.is_blacklisted(1001,71_000));
        tracker.mark_blacklisted_for_test(1001,71_000);
        tracker.reset_context(327,"Muỗi độc");
        assert!(!tracker.is_blacklisted(1001,71_000),"Map lifecycle invalidates recycled dwIDs");
    }
type CombatSessionKey = (String, u32, u64);
fn combat_trackers() -> &'static Mutex<HashMap<CombatSessionKey, CombatTracker>> {
    static TRACKERS: OnceLock<Mutex<HashMap<CombatSessionKey, CombatTracker>>> = OnceLock::new();
    TRACKERS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn session_has_post_kill_loot(snapshot: &WorldSnapshot) -> bool {
    combat_trackers().lock().ok().is_some_and(|trackers| {
        trackers.get(&snapshot.session_identity()).is_some_and(|tracker| {
            tracker.post_kill_loot_until_ms.is_some_and(|until| snapshot.captured_at_ms <= until)
        })
    })
}

/// Tier 3/4 owns the tick independently of scheduler task selection or new party intent.
pub fn plan_owned_combat_tick(snapshot: &WorldSnapshot, util: &InstanceUtilityConfig) -> Option<StepPlan> {
    let mut trackers = combat_trackers().lock().ok()?;
    let tracker = trackers.get_mut(&snapshot.session_identity())?;
    if let Some(wait) = wait_for_combat_frame(snapshot, tracker) { return Some(wait); }
    if let Some(lock) = tracker.locked {
        let name = snapshot.nearby_monsters.iter().find(|mob| mob.npc_id == lock.npc_id)
            .map(|mob| mob.name.clone()).or_else(|| tracker.context.as_ref().map(|(_, name)| name.clone()))?;
        return plan_locked_target(snapshot, util, tracker, &name, None);
    }
    if tracker.post_kill_loot_active(snapshot.captured_at_ms) {
        if let Some((action, _)) = select_next_loot_action_filtered(snapshot, util, POST_KILL_LOOT_RADIUS_TILES, false) {
            tracker.renew_post_kill_loot_window(snapshot.captured_at_ms);
            return Some(StepPlan::Execute(action));
        }
        if tracker.post_kill_loot_opened_ms.is_some_and(|opened|
            snapshot.captured_at_ms.saturating_sub(opened) < POST_KILL_LOOT_MIN_GRACE_MS) {
            return Some(StepPlan::WaitObserving { reason: "Post-kill: chờ KObjSet/RAM loot".into(), wait_ms: 120 });
        }
        tracker.close_post_kill_loot_window();
    }
    None
}

/// SPEC_25 §3.1: Kiểm tra nghiêm ngặt `Combat-Before-Loot` — trả về `true` khi:
/// 1. `tracker.locked` đang giữ một mục tiêu còn sống (`hp > 0`) hoặc chưa đủ `3` tick xác nhận biến mất.
/// 2. Hoặc trong tầm cận chiến (`<= ATTACK_RANGE` ô trên cùng bản đồ) đang có quái mục tiêu bị dở máu
///    (`0 < hp < hp_max`) chưa chết hẳn (ngăn tuyệt đối việc bỏ quái còn 44% HP để đi nhặt đồ rơi!).
pub fn tracker_has_unfinished_combat(
    snapshot: &WorldSnapshot,
    tracker: &CombatTracker,
    target_filter: Option<&str>,
) -> bool {
    if let Some(lock) = tracker.locked {
        if let Some(mob) = snapshot
            .nearby_monsters
            .iter()
            .find(|m| m.npc_id == lock.npc_id)
        {
            if mob.hp > 0 {
                return true;
            }
        } else if lock.missing_ticks < MISSING_TARGET_CONFIRM_TICKS {
            return true;
        }
    }
    if let (Some(cur_map), Some(px), Some(py)) = (snapshot.map_id, snapshot.pos_x, snapshot.pos_y) {
        let tf = target_filter.unwrap_or_default().trim();
        let has_damaged_melee = snapshot.nearby_monsters.iter().any(|m| {
            m.map_id == cur_map
                && m.kind == 0
                && m.hp > 0
                && m.hp_max > 0
                && m.hp < m.hp_max
                && (m.pos_x - px).abs() + (m.pos_y - py).abs() <= ATTACK_RANGE
                && tracker
                    .blacklist_until_ms
                    .get(&m.npc_id)
                    .is_none_or(|&until| snapshot.captured_at_ms >= until)
                && !is_hostile_boss_npc(m, tf, None)
                && (tf.is_empty() || match_target_monster_name(&m.name, tf))
        });
        if has_damaged_melee {
            return true;
        }
    }
    false
}

/// SPEC_25 §3.1: Kiểm tra ở cấp `engine_hook` / `party_manager` xem tiến trình `snapshot.pid`
/// có đang giao tranh dở dang với quái chưa chết (`hp > 0`) hay không.
pub fn pid_has_unfinished_combat(snapshot: &WorldSnapshot) -> bool {
    if let Ok(map) = combat_trackers().lock() {
        if let Some(tracker) = map.get(&snapshot.session_identity()) {
            return tracker_has_unfinished_combat(
                snapshot,
                tracker,
                snapshot.target_monster_name.as_deref(),
            );
        }
    }
    let dummy = CombatTracker::default();
    tracker_has_unfinished_combat(snapshot, &dummy, snapshot.target_monster_name.as_deref())
}

/// SPEC_20: Trả về `npc_id` của mục tiêu đang được khóa cứng cho tiến trình `pid`.
pub fn current_locked_target_npc_id(snapshot: &WorldSnapshot) -> Option<u32> {
    combat_trackers()
        .lock()
        .ok()
        .and_then(|map| map.get(&snapshot.session_identity()).and_then(CombatTracker::locked_target_id))
}

pub fn current_combat_objective_name(snapshot: &WorldSnapshot) -> Option<String> {
    combat_trackers().lock().unwrap().get(&snapshot.session_identity())
        .and_then(|tracker| {
            let (map, name) = tracker.context.as_ref()?;
            if Some(*map) != snapshot.map_id { return None; }
            if let Some((id, _)) = tracker.last_mission_progress {
                if !snapshot.active_missions.iter().any(|m| m.mission_id == id) { return None; }
                if let Some(row) = crate::data_kb::quest_targets::mapping(id) {
                    return Some(row.actual_target_name.clone());
                }
            }
            Some(name.clone())
        }).filter(|name| !name.trim().is_empty())
}

/// Only an active mission bound by the combat planner owns its lock/loot window.
pub fn current_combat_mission_id(snapshot: &WorldSnapshot) -> Option<u32> {
    combat_trackers().lock().ok()?.get(&snapshot.session_identity()).and_then(|tracker| {
        let (map, _) = tracker.context.as_ref()?;
        let (id, _) = tracker.last_mission_progress?;
        (Some(*map) == snapshot.map_id
            && snapshot.active_missions.iter().any(|m| m.mission_id == id)).then_some(id)
    })
}

#[cfg(test)]
#[test]
fn paused_world_quest_does_not_take_ownership_of_a_sumon_combat_window() {
    let mut s = crate::test_support::snapshot(8844, 0x100000, true, 10_000);
    s.device_id = "objective-owner-isolation".into();
    s.map_id = Some(306);
    s.pending_mission_progress = vec![742];
    s.active_missions = vec![ActiveMission {
        mission_id: 1714, step_id: None, progress_current: 11, progress_target: 30, hyperlink_payload: None,
    }];
    let tracker = CombatTracker {
        context: Some((306, "Hủ thi".into())), last_mission_progress: Some((1714, 11)), ..Default::default()
    };
    combat_trackers().lock().unwrap().insert(s.session_identity(), tracker);
    assert_eq!(current_combat_mission_id(&s), Some(1714));
    s.main_quest = crate::goals::main_quest::execution::observe(&s);
    crate::data_kb::objectives::ObjectiveTracker::default().observe(&mut s);
    let summary = crate::data_kb::objectives::live_task_summary(&s).unwrap();
    assert_eq!(summary.active_task_label, "NV #1714");
    assert!(!summary.objective_summary.contains("Côn đồ"));
    // The existing Sư Môn target validator remains responsible for its entity.
    assert!(crate::data_kb::objectives::validate_quest_target(&s, 44, None).is_ok());
    s.active_missions.clear();
    assert_eq!(current_combat_mission_id(&s), None);
    assert!(crate::data_kb::objectives::validate_quest_target(&s, 44, None).is_err());
    reset_combat_session(&s.device_id);
}

pub fn reset_combat_session(device_id: &str) {
    if let Ok(mut trackers) = combat_trackers().lock() { trackers.retain(|(id, _, _), _| id != device_id); }
    super::loot_collector::reset_loot_session(device_id);
}

/// A native precondition rejection invalidates the lock, never proves a kill.
pub fn invalidate_rejected_target(snapshot: &WorldSnapshot) -> u8 {
    if let Ok(mut trackers) = combat_trackers().lock() {
        if let Some(tracker) = trackers.get_mut(&snapshot.session_identity()) {
            if let Some(lock) = tracker.locked {
                let attempts = match tracker.last_native_rejection {
                    Some((id, index, at, count)) if id == lock.npc_id && index == lock.npc_index
                        && snapshot.captured_at_ms.saturating_sub(at) < 10_000 => count.saturating_add(1),
                    _ => 1,
                };
                tracker.last_native_rejection = Some((lock.npc_id, lock.npc_index, snapshot.captured_at_ms, attempts));
                tracker.record_release(lock.npc_id, lock.hp, 0, "target_unavailable");
            }
            tracker.clear_lock();
            tracker.close_post_kill_loot_window();
            return tracker.last_native_rejection.map_or(0, |(_, _, _, count)| count);
        }
    }
    0
}

/// SPEC_20: Bảo toàn khóa mục tiêu và cộng bù đồng hồ watchdog khi Guard cắt ngang.
pub fn pause_combat_watchdog_for_guard(snapshot: &WorldSnapshot, pause_ms: u64) {
    if let Ok(mut map) = combat_trackers().lock() {
        if let Some(tracker) = map.get_mut(&snapshot.session_identity()) {
            if snapshot.skill_wheel_open == Some(false) {
                tracker.reset_attack_watchdog();
            } else {
                tracker.pause_watchdog_for_guard(pause_ms);
            }
        }
    }
}

/// SPEC_20: Lấy sự kiện nhả khóa gần nhất để `engine_hook.rs` ghi log lên `DeviceLogHub`.
pub fn take_combat_release_event(snapshot: &WorldSnapshot) -> Option<TargetReleaseEvent> {
    combat_trackers()
        .lock()
        .ok()
        .and_then(|mut map| map.get_mut(&snapshot.session_identity()).and_then(CombatTracker::take_release_event))
}

/// Lập kế hoạch đánh quái / thu thập vật phẩm dựa trên `progress_current / progress_target`,
/// bộ lọc auto-loot `KObjSet`, tọa độ quái `monster_spawns.json` và thực thể quái `NpcPool`.
pub fn plan_combat_progress(
    snapshot: &WorldSnapshot,
    mission: &ActiveMission,
    label: &str,
) -> StepPlan {
    plan_combat_progress_with_util(snapshot, &InstanceUtilityConfig::default(), mission, label)
}

pub fn plan_combat_progress_with_util(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    mission: &ActiveMission,
    label: &str,
) -> StepPlan {
    let mut trackers = combat_trackers().lock().unwrap();
    let tracker = trackers.entry(snapshot.session_identity()).or_default();
    plan_combat_progress_with_tracker(snapshot, util, mission, label, tracker)
}

/// Execute only the selected objective. Unknown progress must not become a
/// synthetic ActiveMission or inherit a different active quest's event/target.
pub fn plan_exact_combat_objective(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    target_name: &str,
) -> StepPlan {
    let mut trackers = combat_trackers().lock().unwrap();
    let tracker = trackers.entry(snapshot.session_identity()).or_default();
    if let Some(wait) = wait_for_combat_frame(snapshot, tracker) {
        return wait;
    }
    if snapshot.is_meditating {
        return StepPlan::WaitObserving {
            reason: "Waiting for meditation before objective combat".into(),
            wait_ms: 150,
        };
    }
    if tracker.locked.is_none() {
        tracker.reset_context(snapshot.map_id.unwrap_or(0), target_name);
    }
    if let Some(setup) = plan_combat_setup(snapshot, util) {
        return setup;
    }
    plan_locked_target(snapshot, util, tracker, target_name, None).unwrap_or_else(|| {
        StepPlan::WaitObserving {
            reason: format!("Waiting for exact objective target: {target_name}"),
            wait_ms: 150,
        }
    })
}

pub fn plan_combat_progress_with_tracker(
    snapshot: &WorldSnapshot,
    util: &InstanceUtilityConfig,
    mission: &ActiveMission,
    label: &str,
    tracker: &mut CombatTracker,
) -> StepPlan {
    if let Some(wait) = wait_for_combat_frame(snapshot, tracker) { return wait; }
    if snapshot.is_meditating {
        return StepPlan::WaitObserving {
            reason: format!("{label}: đang ngồi thiền hồi phục — tạm dừng tấn công"),
            wait_ms: 150,
        };
    }

    // A progress credit, including the final party credit, cannot abandon a living lock.
    if let Some(lock) = tracker.locked {
        let locked_name = snapshot.nearby_monsters.iter()
            .find(|m| m.npc_id == lock.npc_id).map(|m| m.name.clone())
            .or_else(|| tracker.context.as_ref().map(|(_, n)| n.clone()))
            .unwrap_or_default();
        if let Some(plan) = plan_locked_target(snapshot, util, tracker, &locked_name, None) {
            return plan;
        }
    }

    // SPEC_15 Quest-First Priority & SPEC_22 Persistent Spawn Learning:
    // Phát hiện vừa tăng tiến độ kill -> mở cửa sổ nhặt nhanh 1.5s (`<= 2` món sát chân `dist <= 4`),
    // reset bộ đếm Anti-KS và lưu tọa độ bãi sạch vào `learned_monster_spawns.json`.
    match tracker.last_mission_progress {
        Some((prev_mid, prev_cur))
            if prev_mid == mission.mission_id && mission.progress_current > prev_cur =>
        {
            // KTask credits alone do not prove this target died (party/shared progress).
            tracker.no_credit_kill_streak = 0;
            tracker.last_progress_at_ms = Some(snapshot.captured_at_ms);
            tracker.anti_ks_avoid_crowd_until_ms = None;
            if let (Some(cm), Some(px), Some(py)) = (snapshot.map_id, snapshot.pos_x, snapshot.pos_y) {
                if other_players_near(snapshot, px, py, 10) < 2 {
                    tracker.best_kill_anchor = Some((cm, px, py));
                }
            }
        }
        Some((prev_mid, _)) if prev_mid != mission.mission_id => {
            tracker.no_credit_kill_streak = 0;
            tracker.last_progress_at_ms = Some(snapshot.captured_at_ms);
            tracker.anti_ks_avoid_crowd_until_ms = None;
            tracker.best_kill_anchor = None;
        }
        None => {
            tracker.last_progress_at_ms = Some(snapshot.captured_at_ms);
        }
        _ => {}
    }
    tracker.last_mission_progress = Some((mission.mission_id, mission.progress_current));

    if tracker.locked.is_none() && tracker.no_credit_kill_streak >= 3
        && tracker.last_progress_at_ms.is_some_and(|at|
            snapshot.captured_at_ms.saturating_sub(at) >= 5_000)
    {
        return StepPlan::EscalateUnknown {
            reason_code: "QUEST_TARGET_NO_CREDIT".into(),
            detail: format!("Mission #{}: 3 observed deaths without progress; target/counter requires review",
                mission.mission_id),
        };
    }

    let unfinished_combat =
        tracker_has_unfinished_combat(snapshot, tracker, snapshot.target_monster_name.as_deref());
    if is_collect_item_mission(mission) {
        // Trường hợp 2 (CollectItem, vd #1827 Đuôi Thỏ): CHỈ nhặt khi không có mục tiêu đang giao tranh dở máu (`!unfinished_combat`)!
        if !unfinished_combat {
            if let Some((loot_act, _reason)) =
                select_next_loot_action_filtered(snapshot, util, 15, true)
            {
                tracker.clear_lock();
                return StepPlan::Execute(loot_act);
            }
        }
    } else if !unfinished_combat && tracker.post_kill_loot_active(snapshot.captured_at_ms) {
        // SPEC_23 Post-Kill Auto-Loot: nhặt nhanh tối đa `<= 4` món gần nhất trong bán kính `<= 8` ô
        // trong tối đa `3.5s` ngay sau khi hạ quái rồi mới khóa mục tiêu kế tiếp!
        if let Some((loot_act, _reason)) = select_next_loot_action_filtered(
            snapshot,
            util,
            POST_KILL_LOOT_RADIUS_TILES,
            false,
        ) {
            tracker.renew_post_kill_loot_window(snapshot.captured_at_ms);
            tracker.clear_lock();
            return StepPlan::Execute(loot_act);
        }
        let elapsed_since_open = tracker
            .post_kill_loot_opened_ms
            .map(|t| snapshot.captured_at_ms.saturating_sub(t))
            .unwrap_or(POST_KILL_LOOT_MIN_GRACE_MS);
        if elapsed_since_open < POST_KILL_LOOT_MIN_GRACE_MS && util.auto_loot_enabled {
            return StepPlan::WaitObserving {
                reason: format!("{label}: chờ KObjSet làm tươi để nhặt vật phẩm vừa rơi"),
                wait_ms: 150,
            };
        }
        tracker.close_post_kill_loot_window();
    }

    if mission.progress_target > 0 && mission.progress_current >= mission.progress_target {
        tracker.empty_spawn_since_ms = None;
        return plan_hyperlink_navigation(snapshot, mission, &format!(
            "{label}: đã đủ tiến độ {}/{} — di chuyển trả nhiệm vụ",
            mission.progress_current, mission.progress_target
        ));
    }

    if snapshot.combat_ram.as_ref().is_some_and(|r|r.right_target_moves_only==Some(true)) {
        tracker.reset_attack_watchdog();
        return crate::game_api::combat::approach_combat_field(snapshot,mission.mission_id)
            .unwrap_or_else(||StepPlan::EscalateUnknown {
                reason_code:"COMBAT_FIELD_UNAVAILABLE".into(),
                detail:"Movement-only combat state has no verified quest field/MPS".into(),
            });
    }

    if let Some(setup_step) = plan_combat_setup(snapshot, util) {
        return setup_step;
    }

    let kb = MonsterSpawnsCatalog::global();
    let event_id = snapshot
        .ktask_vars
        .get(&2951)
        .copied()
        .filter(|&v| v > 0)
        .map(|v| v as u32);
    // Tầng 1: Parse `<ActionPoint=map,x,y>` từ `hyperlink_payload` nếu có.
    let tier1_ap = mission
        .hyperlink_payload
        .as_deref()
        .and_then(parse_action_point_coords);

    // Tầng 2: Tra danh mục bãi quái `monster_spawns.json` (`find_combat_target` / `resolve_sumon_target_on_map`).
    // Mission-specific catalog data is authoritative when present. KTask[2951]
    // is shared runtime state and may still describe another active task (for
    // example Sư Môn #1666 while side quest #1827 is being resumed).
    let mut resolved_target = kb
        .find_combat_target(
            mission.mission_id,
            snapshot.target_monster_name.as_deref(),
            event_id,
            snapshot.map_id,
        )
        .or_else(|| {
            kb.resolve_sumon_target_on_map(
                event_id,
                snapshot.target_monster_name.as_deref(),
                snapshot.map_id,
            )
        });

    // Verified evidence takes precedence. Discovery is bounded to the indicated hunting
    // map/anchor; no arbitrary cross-map target substitution.
    if let Some(map) = snapshot.map_id {
        if let Some(verified) = super::quest_monster_learner::lookup_verified_quest_monster(mission.mission_id, map)
            .filter(|entry| resolved_target.as_ref().is_none_or(|(name,_,_,_)|
                crate::goals::sumon::resolver::exact_name_matches(name,&entry.verified_monster_name))) {
            let point = verified.spawn_points.first().map(|p| (p.x, p.y))
                .or_else(|| snapshot.pos_x.zip(snapshot.pos_y)).unwrap_or((0, 0));
            resolved_target = Some((verified.verified_monster_name, map, point.0, point.1));
        }
    }

    // Nếu Tầng 2 chưa có tọa độ trong catalog nhưng kho bền vững `by_quest`, `<ActionPoint>` hoặc `LearnedSpawnCache` có -> dùng ngay!
    if resolved_target.is_none() {
        if let Some(saved_q) = spawn_memory::lookup_quest_spawn(mission.mission_id, 0) {
            resolved_target = Some(saved_q);
        }
    }
    if resolved_target.is_none() {
        let fallback_name_owned = snapshot
            .target_monster_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        if let (Some(name), Some(cm)) = (fallback_name_owned.clone(), snapshot.map_id) {
            if let Some(spot) =
                spawn_memory::lookup_best_clean_spawn(cm, &name, Some((mission.mission_id, 0)))
            {
                resolved_target = Some((name, cm, spot.x, spot.y));
            }
        }
        if resolved_target.is_none() {
            if let (Some(name), Some((ap_map, ap_x, ap_y))) =
                (fallback_name_owned.clone(), tier1_ap)
            {
                resolved_target = Some((name, ap_map, ap_x, ap_y));
            } else if let (Some(name), Some(cm)) = (fallback_name_owned, snapshot.map_id) {
                if let Some((lx, ly)) = lookup_learned_spawn(cm, &name) {
                    resolved_target = Some((name, cm, lx, ly));
                }
            }
        }
    }

    // SPEC_22 Priority #1 Universal Lookup: nếu kho tự học bền vững (`learned_monster_spawns.json`)
    // đã có tọa độ sạch (`boss_risk_hits == 0, confirmations > 0`) cho mục tiêu này -> ưu tiên dùng thẳng!
    if let Some((ref target_name, target_map, ref mut sx, ref mut sy)) = resolved_target {
        if let Some(clean_spot) =
            spawn_memory::lookup_best_clean_spawn(target_map, target_name, Some((mission.mission_id, 0)))
        {
            *sx = clean_spot.x;
            *sy = clean_spot.y;
        }
        if *sx <= 0 || *sy <= 0 {
            if let Some((ap_map, ap_x, ap_y)) = tier1_ap {
                if ap_map == target_map && ap_x > 0 && ap_y > 0 {
                    *sx = ap_x;
                    *sy = ap_y;
                }
            }
        }
        if *sx <= 0 || *sy <= 0 {
            if let Some((lx, ly)) = lookup_learned_spawn(target_map, target_name) {
                *sx = lx;
                *sy = ly;
            }
        }
    }

    let mut blind_target_name: Option<String> = None;
    if let Some((target_name, target_map, spawn_x, spawn_y)) = resolved_target {
        let cur_map = snapshot.map_id.unwrap_or(target_map);
        // SPEC_22 Boss Avoidance: khi có Boss/Tinh anh nguy hiểm không phải mục tiêu trong bán kính <= 10 ô,
        // đánh dấu `boss_risk_hits += 1` cho điểm hiện tại và chuyển ngay sang điểm sạch kế tiếp trong kho!
        if cur_map == target_map {
            if let Some(boss) =
                detect_nearby_boss(snapshot, &target_name, BOSS_AVOID_RADIUS_TILES)
            {
                spawn_memory::record_boss_risk(
                    cur_map,
                    &target_name,
                    Some((mission.mission_id, 0)),
                    boss.pos_x,
                    boss.pos_y,
                    snapshot.captured_at_ms,
                );
                tracker.clear_lock();
                let cur_x = snapshot.pos_x.unwrap_or(spawn_x);
                let cur_y = snapshot.pos_y.unwrap_or(spawn_y);
                let safe_spot = spawn_memory::list_ranked_spawns(
                    cur_map,
                    &target_name,
                    Some((mission.mission_id, 0)),
                )
                .into_iter()
                .find(|s| {
                    s.boss_risk_hits == 0
                        && (s.x - boss.pos_x).abs() + (s.y - boss.pos_y).abs() > 12
                })
                .map(|s| (s.x, s.y))
                .unwrap_or_else(|| {
                    let dx = (cur_x - boss.pos_x).signum();
                    let dy = (cur_y - boss.pos_y).signum();
                    let step_x = if dx == 0 && dy == 0 { 16 } else { dx * 16 };
                    let step_y = dy * 16;
                    ((cur_x + step_x).max(1), (cur_y + step_y).max(1))
                });
                return plan_walk_step(snapshot, safe_spot.0, safe_spot.1);
            }
            // SPEC_23 PHẦN 4: Nếu bị >= 2 quái chủ động sai nhiệm vụ (vd Ô Mông Tộc Nhân) vây đánh kéo tụt HP < 65%
            // -> chủ động dịch sang điểm bãi sạch khác trong `learned_monster_spawns.json`!
            let hp_pct = crate::guards::calc_pct(snapshot.hp, snapshot.hp_max);
            if hp_pct.is_some_and(|h| h < 65) {
                if let (Some(px), Some(py)) = (snapshot.pos_x, snapshot.pos_y) {
                    let wrong_aggro_count = snapshot
                        .nearby_monsters
                        .iter()
                        .filter(|m| {
                            m.kind == 0
                                && m.hp > 0
                                && m.map_id == cur_map
                                && !match_target_monster_name(&m.name, &target_name)
                                && (m.pos_x - px).abs() + (m.pos_y - py).abs() <= 6
                        })
                        .count();
                    if wrong_aggro_count >= 2 {
                        tracker.clear_lock();
                        let (rx, ry) = pick_open_meadow_reposition_spot(
                            snapshot,
                            tracker,
                            cur_map,
                            &target_name,
                            Some((mission.mission_id, 0)),
                            (spawn_x, spawn_y),
                        );
                        return plan_walk_step(snapshot, rx, ry);
                    }
                }
            }
        }
        let live_on_cur_map = snapshot
            .nearby_monsters
            .iter()
            .any(|m| monster_matches(snapshot, util, m, &target_name, None));
        if live_on_cur_map {
            if let Some(first_live) = snapshot
                .nearby_monsters
                .iter()
                .filter(|m| monster_matches(snapshot, util, m, &target_name, None))
                .min_by_key(|m| monster_dist_sq(snapshot, m))
            {
                record_learned_spawn(first_live.map_id, &first_live.name, first_live.pos_x, first_live.pos_y);
                record_learned_spawn(first_live.map_id, &target_name, first_live.pos_x, first_live.pos_y);
                if !is_point_near_hostile_boss(
                    snapshot,
                    &target_name,
                    first_live.pos_x,
                    first_live.pos_y,
                    BOSS_AVOID_RADIUS_TILES,
                ) {
                    spawn_memory::record_verified_spawn(
                        first_live.map_id,
                        &target_name,
                        Some((mission.mission_id, 0)),
                        first_live.pos_x,
                        first_live.pos_y,
                        snapshot.captured_at_ms,
                        false,
                    );
                }
            }
        }
        let effective_map = if live_on_cur_map { cur_map } else { target_map };
        tracker.reset_context(effective_map, &target_name);
        let has_static_spawn = spawn_x > 0 && spawn_y > 0;
        if !live_on_cur_map {
            if let Some(cm) = snapshot.map_id {
                if cm != target_map {
                    let nav_fallback = has_static_spawn.then_some((spawn_x, spawn_y));
                    match navigate_to_npc_with_util(
                        snapshot,
                        target_map,
                        &target_name,
                        nav_fallback,
                        Some(util),
                    ) {
                        NavOutcome::Plan(plan) => return plan,
                        NavOutcome::ArrivedDialogOpen(_) | NavOutcome::NoRoute(_) => {}
                    }
                }
            }
        }

        if !has_static_spawn {
            // Đã ở đúng bản đồ đích (`target_map`) nhưng chưa có tọa độ spawn tĩnh (`spawn: null`,
            // ví dụ Độc Giáp Trùng trên Thúy Yên 404): khóa mục tiêu ngay nếu thấy trong `NpcPool`,
            // ngược lại chuyển thẳng sang Tầng 3 Blind Patrol + Combat-Interrupt-On-Sight trên bản đồ này
            // (tuyệt đối không chạy về (0, 0) hay rơi về bãi quái của `KTask[2951]` cũ!).
            if let Some(plan) = plan_locked_target(snapshot, util, tracker, &target_name, None) {
                return plan;
            }
            blind_target_name = Some(target_name);
        } else {

        // SPEC_15 Anti-KS Escape: chỉ đổi điểm khi bị cướp kill liên tiếp (>= 2 lần)
        // hoặc >= 18s chưa tăng tiến độ VÀ hiện KHÔNG đang gây sát thương hiệu quả lên mục tiêu khóa.
        // Tuyệt đối không bỏ dở quái đang đánh dở tay!
        let (effective_spawn_x, effective_spawn_y) = match tracker.best_kill_anchor {
            Some((am, ax, ay)) if am == cur_map && other_players_near(snapshot, ax, ay, 10) < 2 => {
                (ax, ay)
            }
            _ => (spawn_x, spawn_y),
        };
        let actively_damaging = tracker.locked.is_some_and(|lock| {
            let hp_dropped_now = snapshot
                .nearby_monsters
                .iter()
                .any(|m| m.npc_id == lock.npc_id && m.hp > 0 && m.hp < lock.hp);
            let hp_dropped_recently = tracker
                .last_hp_drop_ms
                .is_some_and(|ts| snapshot.captured_at_ms.saturating_sub(ts) < 4_000);
            hp_dropped_now || hp_dropped_recently
        });
        if let (Some(cur_x), Some(cur_y)) = (snapshot.pos_x, snapshot.pos_y) {
            let crowd_here = other_players_near(snapshot, cur_x, cur_y, 10);
            let stale_no_progress = tracker
                .last_progress_at_ms
                .map(|ts| snapshot.captured_at_ms.saturating_sub(ts) >= ANTI_KS_STALE_PROGRESS_MS)
                .unwrap_or(false);
            if !actively_damaging
                && crowd_here >= 2
                && (tracker.no_credit_kill_streak >= 2 || stale_no_progress)
            {
                tracker.clear_lock();
                tracker.no_credit_kill_streak = 0;
                tracker.last_progress_at_ms = Some(snapshot.captured_at_ms);
                tracker.anti_ks_avoid_crowd_until_ms =
                    Some(snapshot.captured_at_ms.saturating_add(ANTI_KS_AVOID_CROWD_MS));
                let (wx, wy) = tracker.rotate_spawn_away_from_crowd(
                    snapshot,
                    effective_spawn_x,
                    effective_spawn_y,
                    snapshot.captured_at_ms,
                );
                return StepPlan::Execute(next_walk_action(snapshot, wx, wy));
            }
        }

        if let Some(plan) = plan_locked_target(
            snapshot,
            util,
            tracker,
            &target_name,
            if live_on_cur_map {
                None
            } else {
                Some((effective_spawn_x, effective_spawn_y))
            },
        ) {
            return plan;
        }

        if let (Some(cur_x), Some(cur_y)) = (snapshot.pos_x, snapshot.pos_y) {
            let cur_map = snapshot.map_id.unwrap_or(target_map);
            let (mut waypoint_x, mut waypoint_y) =
                tracker.spawn_waypoint(effective_spawn_x, effective_spawn_y);
            // SPEC_23: Trên Map 327 giữ mọi điểm tuần tra cách xa cổng `trap_portal` (164/173) >= 8 ô (`x >= 172`)
            // và phía bắc ổ quái đỏ Ô Mông Tộc Nhân (175/180) + Dũng sĩ Ô Mông (179/183) (`y <= 177`)!
            if cur_map == 327 {
                waypoint_x = waypoint_x.max(172);
                waypoint_y = waypoint_y.min(177);
            } else if cur_map == 209 {
                // Tránh cổng Dã Trư lâm (214, 191) & cổng Tường Vân động (185, 192) ở mép bắc Cái Bang
                waypoint_y = waypoint_y.max(196);
            }
            let portal_margin = if cur_map == 327 {
                PORTAL_SAFE_BUFFER_TILES
            } else {
                3
            };
            if is_near_exit_portal(cur_map, waypoint_x, waypoint_y, portal_margin)
                || tracker.is_in_blocked_combat_spot(
                    cur_map,
                    waypoint_x,
                    waypoint_y,
                    snapshot.captured_at_ms,
                )
            {
                let (rx, ry) = pick_open_meadow_reposition_spot(
                    snapshot,
                    tracker,
                    cur_map,
                    &target_name,
                    Some((mission.mission_id, 0)),
                    (effective_spawn_x, effective_spawn_y),
                );
                waypoint_x = rx;
                waypoint_y = ry;
            }
            let dist_spawn = (waypoint_x - cur_x).abs() + (waypoint_y - cur_y).abs();
            let (stalled, just_arrived_map) =
                tracker.observe_move_stall(cur_map, cur_x, cur_y, snapshot.captured_at_ms);
            if dist_spawn > 6 && just_arrived_map {
                tracker.empty_spawn_since_ms = None;
                if let Some(mount_plan) = super::world_navigator::plan_mount_before_move(snapshot) {
                    return mount_plan;
                }
                return StepPlan::Execute(next_walk_action(snapshot, waypoint_x, waypoint_y));
            }
            if dist_spawn > 6 && stalled {
                // Điểm hiện tại bị kẹt vật cản / vách đá -> xoay sang điểm thông thoáng đã kiểm tra terrain
                // (tuyệt đối không phát `NudgeMove` khi đã có live terrain vì driver native cấm `NudgeMove`).
                tracker.empty_spawn_since_ms = None;
                let (next_x, next_y) = tracker.rotate_spawn_away_from_crowd(
                    snapshot,
                    effective_spawn_x,
                    effective_spawn_y,
                    snapshot.captured_at_ms,
                );
                if snapshot.terrain.is_some() {
                    if (next_x - cur_x).abs() + (next_y - cur_y).abs() > 3 {
                        return plan_walk_step(snapshot, next_x, next_y);
                    }
                    return StepPlan::WaitObserving {
                        reason: format!("{label}: chờ thoát kẹt tại bãi '{target_name}'"),
                        wait_ms: 150,
                    };
                }
                if snapshot.is_moving {
                    tracker.clear_move_anchor();
                    return StepPlan::Execute(tracker.next_unstick_nudge_toward(
                        cur_x,
                        cur_y,
                        effective_spawn_x,
                        effective_spawn_y,
                    ));
                }
                if (next_x - cur_x).abs() + (next_y - cur_y).abs() > 6 {
                    return StepPlan::Execute(next_walk_action(snapshot, next_x, next_y));
                }
                return StepPlan::Execute(tracker.next_unstick_nudge_toward(
                    cur_x,
                    cur_y,
                    effective_spawn_x,
                    effective_spawn_y,
                ));
            }
            if dist_spawn > 6 && !snapshot.is_moving {
                tracker.empty_spawn_since_ms = None;
                if let Some(mount_plan) = super::world_navigator::plan_mount_before_move(snapshot) {
                    return mount_plan;
                }
                // Khi ở khá xa bãi quái trên cùng map (`dist_spawn >= 12`) và nhiệm vụ có ActionPoint
                // dẫn đường native -> ưu tiên bắn ActionPoint 1 lần (cooldown 12s) để engine tự vòng
                // qua vách đá/bờ rào về đúng bãi mà không spam từng bước `walk_to`.
                if dist_spawn >= 12 {
                    let ap_ready = tracker.last_same_map_ap_ms.is_none_or(|ts| {
                        snapshot.captured_at_ms.saturating_sub(ts) >= SAME_MAP_ACTION_POINT_COOLDOWN_MS
                    });
                    if ap_ready {
                        if let Some(ap_arg) = crate::data_kb::f11::action_point_arg(mission.mission_id)
                            .filter(|arg| crate::data_kb::f11::action_point_has_known_location(arg))
                        {
                            tracker.last_same_map_ap_ms = Some(snapshot.captured_at_ms);
                            return StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
                                mission_id: mission.mission_id,
                                payload: format!("action_point:{ap_arg}"),
                            });
                        }
                    }
                }
                return plan_walk_step(snapshot, waypoint_x, waypoint_y);
            }
            if dist_spawn <= 6 {
                // Đã tới điểm bãi mới: gỡ avoid_crowd ngay để có thể đánh mục tiêu vừa xuất hiện thay vì đứng chờ
                if tracker.anti_ks_avoid_crowd_until_ms.is_some() {
                    tracker.anti_ks_avoid_crowd_until_ms = None;
                    if let Some(plan) = plan_locked_target(
                        snapshot,
                        util,
                        tracker,
                        &target_name,
                        if live_on_cur_map {
                            None
                        } else {
                            Some((effective_spawn_x, effective_spawn_y))
                        },
                    ) {
                        return plan;
                    }
                }
                let empty_since = tracker
                    .empty_spawn_since_ms
                    .get_or_insert(snapshot.captured_at_ms);
                let rotate_wait_ms = if tracker.best_kill_anchor.is_some_and(|(am, _, _)| am == cur_map) {
                    VERIFIED_ANCHOR_RESPAWN_WAIT_MS
                } else {
                    EMPTY_SPAWN_ROTATE_MS
                };
                if snapshot.captured_at_ms.saturating_sub(*empty_since) >= rotate_wait_ms {
                    let (next_x, next_y) = tracker.rotate_spawn_away_from_crowd(
                        snapshot,
                        effective_spawn_x,
                        effective_spawn_y,
                        snapshot.captured_at_ms,
                    );
                    return StepPlan::Execute(next_walk_action(snapshot, next_x, next_y));
                }
            }
        }
        return StepPlan::WaitObserving {
            reason: format!(
                "{label}: quét NpcPool tìm '{}' tối đa 3 giây trước khi đổi điểm bãi",
                target_name
            ),
            wait_ms: 150,
        };
        }
    }

    // Tầng 3 Fallback (Quái hoàn toàn mới, chưa có trong catalog lẫn `<ActionPoint>`,
    // hoặc mục tiêu Sư Môn có `map_id` nhưng `spawn: null` như #1713 Độc Giáp Trùng trên Thúy Yên 404):
    // 1. Combat-Interrupt-On-Sight: quét NpcPool ngay lập tức và lưu LearnedSpawnCache khi thấy quái.
    let fallback_name = blind_target_name
        .as_deref()
        .or(snapshot.target_monster_name.as_deref())
        .unwrap_or_default();
    let cur_map = snapshot.map_id.unwrap_or(0);
    tracker.reset_context(cur_map, fallback_name);
    if let Some(plan) = plan_locked_target(snapshot, util, tracker, fallback_name, None) {
        return plan;
    }

    if snapshot.in_combat {
        return StepPlan::WaitObserving {
            reason: format!(
                "{label}: đang chiến đấu ({}/{})",
                mission.progress_current, mission.progress_target
            ),
            wait_ms: 150,
        };
    }

    // 2. Nếu có hyperlink_payload từ game -> thử kích hoạt hyperlink dẫn đường tự nhiên của game 1 lần.
    if !tracker.hyperlink_attempted
        && mission
            .hyperlink_payload
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty())
    {
        tracker.hyperlink_attempted = true;
        return plan_hyperlink_navigation(
            snapshot,
            mission,
            &format!(
                "{label}: kích hoạt hyperlink tìm '{}' ({}/{})",
                fallback_name, mission.progress_current, mission.progress_target
            ),
        );
    }

    // 3. Nếu đang trên bản đồ không phải thành thị an toàn và có tọa độ nhân vật -> tuần tra mở rộng mỗi 4 giây
    // cho tới khi NpcPool phát hiện quái mục tiêu rồi cắt ngang để khóa mục tiêu & ghi LearnedSpawnCache.
    if cur_map > 0 && !is_capital_city_safe_map(cur_map) && !fallback_name.trim().is_empty() {
        if let (Some(cur_x), Some(cur_y)) = (snapshot.pos_x, snapshot.pos_y) {
            let (wx, wy) = tracker.next_blind_patrol_waypoint(
                cur_map,
                cur_x,
                cur_y,
                snapshot.captured_at_ms,
            );
            let (stalled, just_arrived_map) =
                tracker.observe_move_stall(cur_map, cur_x, cur_y, snapshot.captured_at_ms);
            if just_arrived_map {
                return StepPlan::Execute(next_walk_action(snapshot, wx, wy));
            }
            if stalled {
                tracker.blind_patrol_index = tracker.blind_patrol_index.wrapping_add(1);
                tracker.blind_patrol_last_rotate_ms = Some(snapshot.captured_at_ms);
                tracker.clear_move_anchor();
                let (nwx, nwy) = tracker.next_blind_patrol_waypoint(
                    cur_map,
                    cur_x,
                    cur_y,
                    snapshot.captured_at_ms,
                );
                // Dùng joystick `NudgeMove` hướng về điểm tuần tra kế tiếp để thoát ngay mép ao/vách đá
                // trên bản đồ `spawn: null` (vd Thúy Yên 404) mà không lặp `NativeWalkTo` bị từ chối > 5s!
                return StepPlan::Execute(
                    tracker.next_unstick_nudge_toward(cur_x, cur_y, nwx, nwy),
                );
            }
            if !snapshot.is_moving {
                return StepPlan::Execute(next_walk_action(snapshot, wx, wy));
            }
            return StepPlan::WaitObserving {
                reason: format!(
                    "{label}: tuần tra mở rộng tìm '{}' quanh {wx}/{wy} trên Map {cur_map}",
                    fallback_name
                ),
                wait_ms: 150,
            };
        }
    }

    plan_hyperlink_navigation(
        snapshot,
        mission,
        &format!(
            "{label}: dẫn tới bãi quái ({}/{})",
            mission.progress_current, mission.progress_target
        ),
    )
}

#[cfg(test)]
#[test]
fn repeated_observed_deaths_without_credit_stop_and_progress_resets_bound() {
    let mut s=crate::test_support::snapshot(262,0x100000,true,10_000);
    s.map_id=Some(209);s.pos_x=Some(198);s.pos_y=Some(203);
    s=crate::test_support::with_clear_terrain(&s);
    let mut mission=ActiveMission {mission_id:1729,step_id:None,
        progress_current:0,progress_target:30,hyperlink_payload:None};
    let mut tracker=CombatTracker::new();
    tracker.last_mission_progress=Some((1729,0));
    tracker.last_progress_at_ms=Some(1_000);
    tracker.no_credit_kill_streak=3;
    assert!(matches!(plan_combat_progress_with_tracker(&s,&InstanceUtilityConfig::default(),
        &mission,"fixture",&mut tracker),StepPlan::EscalateUnknown {reason_code,..}
        if reason_code=="QUEST_TARGET_NO_CREDIT"));
    mission.progress_current=1;
    let _=plan_combat_progress_with_tracker(&s,&InstanceUtilityConfig::default(),
        &mission,"fixture",&mut tracker);
    assert_eq!(tracker.no_credit_kill_streak,0);
}

/// Xử lý cổng cấp độ (vd: QID 587 yêu cầu Lv 6, QID 592 yêu cầu Lv 8, QID 598 yêu cầu Lv 10):
/// 1. Nếu đã tích đủ EXP -> gọi thẳng `NativeLevelUp` (Zero-UI).
/// 2. Nếu còn thiếu EXP và đang ở bãi quái (`105` / `108`) -> tung chiêu đánh quái (`grind_attack_cycle`).
/// 3. Nếu đang trong thành an toàn (`100`) -> di chuyển ra cổng Bắc/Tây Tuyền Châu (`walk_to_grind_field`).
pub fn plan_exp_grind_for_level_gate(
    snapshot: &WorldSnapshot,
    profile: &InstanceProfile,
    mission_id: u32,
    required_level: u32,
) -> StepPlan {
    if snapshot.sect_id == Some(2) && snapshot.branch_id == Some(15) {
        if let Some(setup_step) = plan_post_join_zero_tab_gear_and_skill(snapshot) {
            return setup_step;
        }
    }

    if let Some(lv_step) = plan_levelup_if_ready(snapshot, profile, required_level) {
        return lv_step;
    }

    let in_grind_field = matches!(
        snapshot.map_id,
        Some(MAP_BAC_TUYEN_CHAU | MAP_TAY_TUYEN_CHAU)
    );
    if !in_grind_field && snapshot.map_id == Some(MAP_TUYEN_CHAU) {
        return StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
            mission_id,
            payload: "walk_to_grind_field".to_string(),
        });
    }

    if snapshot.in_combat {
        return StepPlan::WaitObserving {
            reason: format!(
                "Đang luyện quái tích EXP lên Lv {required_level} ({} EXP/{})",
                snapshot.exp.unwrap_or(0),
                snapshot.exp_next_level.unwrap_or(0)
            ),
            wait_ms: 150,
        };
    }

    StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
        mission_id,
        payload: "grind_attack_cycle".to_string(),
    })
}
