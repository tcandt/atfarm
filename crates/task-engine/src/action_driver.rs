use crate::missions::kht2::common::native_bridge::{
    NativeGameApiBridge, NativeOpRequest, SubprocessNativeGameApiBridge,
};
use async_trait::async_trait;
use atfarm_contracts::{PkMode, QuestAction, DIALOG_ID_INFO_CONFIRM, DIALOG_ID_TALK_ADVANCE};
use atfarm_device_adb::run_silent_command;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Reference normalized landscape design resolution (SPEC_04 §5.2 & U30).
pub const BASE_DESIGN_WIDTH: u32 = 960;
pub const BASE_DESIGN_HEIGHT: u32 = 540;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiPoint {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiActionMap {
    #[serde(default = "default_base_width")]
    pub base_width: u32,
    #[serde(default = "default_base_height")]
    pub base_height: u32,
    #[serde(default)]
    pub points: HashMap<String, UiPoint>,
}

fn default_base_width() -> u32 {
    BASE_DESIGN_WIDTH
}

fn default_base_height() -> u32 {
    BASE_DESIGN_HEIGHT
}

impl Default for UiActionMap {
    fn default() -> Self {
        let mut points = HashMap::new();
        // Normalized 960x540 landscape defaults (equivalent to 1280x720 * 0.75)
        points.insert("quest_tracker_row0".into(), UiPoint { x: 139, y: 162 });
        points.insert(
            "quest_tracker_row0_right".into(),
            UiPoint { x: 180, y: 162 },
        );
        points.insert("quest_tracker_row0_left".into(), UiPoint { x: 94, y: 162 });
        points.insert(
            "quest_tracker_row0_line2".into(),
            UiPoint { x: 112, y: 182 },
        );
        points.insert("quick_talk_npc_btn".into(), UiPoint { x: 825, y: 209 });
        points.insert("talk_advance_area".into(), UiPoint { x: 480, y: 420 });
        points.insert("info_confirm_btn".into(), UiPoint { x: 405, y: 330 });
        points.insert("dialog_close_outside".into(), UiPoint { x: 360, y: 130 });
        points.insert("dialog_close_fallback".into(), UiPoint { x: 260, y: 130 });
        points.insert("map_overlay_close_btn".into(), UiPoint { x: 907, y: 31 });
        points.insert("bag_close_btn".into(), UiPoint { x: 912, y: 30 });
        points.insert("skill_wheel_toggle_btn".into(), UiPoint { x: 919, y: 379 });
        points.insert("attack_basic_btn".into(), UiPoint { x: 844, y: 390 });
        points.insert("msgsel_opt0".into(), UiPoint { x: 303, y: 400 });
        points.insert("msgsel_opt1".into(), UiPoint { x: 658, y: 400 });
        points.insert("msgsel_opt2".into(), UiPoint { x: 303, y: 459 });
        points.insert("msgsel_opt3".into(), UiPoint { x: 658, y: 459 });
        points.insert("dialog_option_base".into(), UiPoint { x: 303, y: 400 });
        points.insert("status_panel_btn".into(), UiPoint { x: 720, y: 510 });
        points.insert("levelup_btn".into(), UiPoint { x: 441, y: 464 });
        points.insert("status_panel_close_btn".into(), UiPoint { x: 474, y: 35 });
        points.insert("hp_potion_slot".into(), UiPoint { x: 645, y: 480 });
        points.insert("mp_potion_slot".into(), UiPoint { x: 690, y: 480 });
        points.insert("pk_mode_btn".into(), UiPoint { x: 172, y: 39 });
        points.insert("meditate_btn".into(), UiPoint { x: 424, y: 460 });
        points.insert("minimap_chevron_btn".into(), UiPoint { x: 914, y: 38 });
        points.insert("minimap_circle_btn".into(), UiPoint { x: 855, y: 112 });
        points.insert("respawn_town_btn".into(), UiPoint { x: 480, y: 317 });
        points.insert("joystick_center".into(), UiPoint { x: 142, y: 405 });
        points.insert("return_town_btn".into(), UiPoint { x: 885, y: 86 });
        points.insert("repair_btn".into(), UiPoint { x: 810, y: 420 });
        points.insert("sell_junk_btn".into(), UiPoint { x: 765, y: 420 });
        points.insert("free_buff_btn".into(), UiPoint { x: 735, y: 480 });
        points.insert("horse_toggle_btn".into(), UiPoint { x: 912, y: 245 });
        Self {
            base_width: BASE_DESIGN_WIDTH,
            base_height: BASE_DESIGN_HEIGHT,
            points,
        }
    }
}

impl UiActionMap {
    /// Loads normalized UI action points from `profiles/<app_id>/data/ui-actions.json`,
    /// falling back gracefully to verified defaults if the file is absent.
    pub fn load_from_file(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str::<UiActionMap>(&raw).unwrap_or_default()
    }
}

/// Scales normalized `(norm_x, norm_y)` coordinates from `(base_w, base_h)` (default `960x540`)
/// to any target screen resolution `(target_w, target_h)` (e.g., `1280x720`, `1600x900`).
pub fn scale_normalized_coords(
    norm_x: u32,
    norm_y: u32,
    base_w: u32,
    base_h: u32,
    target_w: u32,
    target_h: u32,
) -> (i32, i32) {
    if base_w == 0 || base_h == 0 || target_w == 0 || target_h == 0 {
        return (norm_x as i32, norm_y as i32);
    }
    let sx = ((norm_x as f64) * (target_w as f64) / (base_w as f64)).round() as i32;
    let sy = ((norm_y as f64) * (target_h as f64) / (base_h as f64)).round() as i32;
    (
        sx.clamp(0, target_w.saturating_sub(1) as i32),
        sy.clamp(0, target_h.saturating_sub(1) as i32),
    )
}

/// Parses `adb shell wm size` output (`Physical size: 960x540` / `Override size: 1280x720`)
/// and normalizes to landscape `(width >= height)`.
pub fn parse_wm_size_output(output: &str) -> Option<(u32, u32)> {
    let mut picked: Option<(u32, u32)> = None;
    for line in output.lines() {
        if let Some((_, rhs)) = line.split_once(':') {
            let trimmed = rhs.trim();
            if let Some((w_s, h_s)) = trimmed.split_once('x') {
                if let (Ok(w), Ok(h)) = (w_s.trim().parse::<u32>(), h_s.trim().parse::<u32>()) {
                    if w > 0 && h > 0 {
                        let landscape = if w >= h { (w, h) } else { (h, w) };
                        picked = Some(landscape);
                    }
                }
            }
        }
    }
    picked
}

/// SPEC_19 / SPEC_23 Zero-Blind-Tap HUD exclusion zone check in normalized `960x540` landscape space.
/// Trả về `false` nếu điểm chạm dự phòng rơi vào vùng nút HUD cố định:
/// - Minimap góc phải trên (`x >= 775, y <= 175` — làm bật Bản đồ lớn)
/// - Cụm nút Tài khoản / Cẩm nang / Ngự các / Tỷ võ (`x >= 530, y <= 165`)
/// - Cụm nút Lên/Xuống ngựa (`horse_toggle_btn`: `912, 245` -> `x >= 880, 215 <= y <= 275`)
/// - Cụm nút Hành trang / Nhân vật / Võ công / Plugin góc dưới phải (`x >= 565, y >= 340`)
/// - Ảnh đại diện nhân vật góc trái trên (`x <= 90, y <= 110`)
pub fn is_safe_non_hud_tap_point(norm_x: u32, norm_y: u32) -> bool {
    let in_minimap = norm_x >= 775 && norm_y <= 175;
    let in_top_right_hud = norm_x >= 530 && norm_y <= 165;
    let in_horse_toggle_hud = norm_x >= 880 && (215..=275).contains(&norm_y);
    let in_bottom_right_hud = norm_x >= 565 && norm_y >= 340;
    let in_top_left_avatar = norm_x <= 90 && norm_y <= 110;
    !(in_minimap
        || in_top_right_hud
        || in_horse_toggle_hud
        || in_bottom_right_hud
        || in_top_left_avatar)
}

/// Trả về `true` khi lựa chọn `option_index` nằm phía dưới khung hiển thị 6 nút (3 hàng × 2 cột)
/// của `KUiMsgSel` (ví dụ nút thứ 7 `"Không đi đâu cả"` trên hộp thoại Xa phu) và cần cuộn xuống đáy trước khi bấm (`SPEC_18`).
pub fn msgsel_option_requires_scroll(dialog_id: u32, option_index: u8) -> bool {
    (atfarm_contracts::DIALOG_ID_MSGSEL_BASE..=atfarm_contracts::DIALOG_ID_MSGSEL_BASE + 99)
        .contains(&dialog_id)
        && option_index >= 6
}

/// Pixel-verified `KUiMsgSel` option layout mapper in normalized `960x540` landscape space (`SPEC_17` / `SPEC_18`).
/// Covers `1, 2, 3, 4, 5, 6+` buttons cleanly (left col `x=135..471` center `303`, right col `x=490..827` center `658`):
/// - `1..=2` buttons (1 row × 2 cols): row 0 `[374..427]` -> `y = 400`.
/// - `3` buttons (2 rows × 2 cols: `[374..427, 433..486]`, also compatible with 3-row menus capped at `count=3` `[344..397, 403..456, 462..515]`):
///   - `idx 0` (row 0, left)  -> `(303, 385)` (squarely inside BOTH `[374..427]` and `[344..397]`)
///   - `idx 1` (row 0, right) -> `(658, 385)`
///   - `idx 2` (row 1, left)  -> `(303, 445)` (squarely inside BOTH `[433..486]` and `[403..456]`)
///   - `idx 3` (row 1, right) -> `(658, 445)`
///   - `idx 4+` (row 2)       -> `(col_x, 488)`
/// - `4` buttons (2 rows × 2 cols): row 0 `y = 400`, row 1 `y = 459`.
/// - `5..=6+` buttons (3 rows × 2 cols): row 0 `y = 370`, row 1 `y = 429`, row 2 `y = 488`.
pub fn resolve_msgsel_option_point(
    ui_map: &UiActionMap,
    dialog_id: u32,
    option_index: u8,
) -> (u32, u32) {
    let col_x = if option_index % 2 == 1 { 658 } else { 303 };
    let row = option_index / 2;
    let in_msgsel = (atfarm_contracts::DIALOG_ID_MSGSEL_BASE
        ..=atfarm_contracts::DIALOG_ID_MSGSEL_BASE + 99)
        .contains(&dialog_id);
    if !in_msgsel {
        return match option_index {
            0 => ui_map
                .points
                .get("msgsel_opt0")
                .map(|p| (p.x, p.y))
                .unwrap_or((303, 400)),
            1 => ui_map
                .points
                .get("msgsel_opt1")
                .map(|p| (p.x, p.y))
                .unwrap_or((658, 400)),
            2 => ui_map
                .points
                .get("msgsel_opt2")
                .map(|p| (p.x, p.y))
                .unwrap_or((303, 459)),
            3 => ui_map
                .points
                .get("msgsel_opt3")
                .map(|p| (p.x, p.y))
                .unwrap_or((658, 459)),
            _ => (col_x, (400 + u32::from(row) * 59).clamp(240, 495)),
        };
    }

    let option_count = dialog_id.saturating_sub(atfarm_contracts::DIALOG_ID_MSGSEL_BASE);
    match option_count {
        1 | 2 => (col_x, 400),
        3 => {
            let row_y = match row {
                0 => 385,
                1 => 445,
                _ => 488,
            };
            (col_x, row_y)
        }
        4 => {
            let row_y = match row {
                0 => 400,
                1 => 459,
                _ => 488,
            };
            (col_x, row_y)
        }
        c if c >= 5 => {
            let row_y = match row {
                0 => 370,
                1 => 429,
                _ => 488,
            };
            (col_x, row_y)
        }
        _ => match option_index {
            0 => ui_map
                .points
                .get("msgsel_opt0")
                .map(|p| (p.x, p.y))
                .unwrap_or((303, 400)),
            1 => ui_map
                .points
                .get("msgsel_opt1")
                .map(|p| (p.x, p.y))
                .unwrap_or((658, 400)),
            2 => ui_map
                .points
                .get("msgsel_opt2")
                .map(|p| (p.x, p.y))
                .unwrap_or((303, 459)),
            3 => ui_map
                .points
                .get("msgsel_opt3")
                .map(|p| (p.x, p.y))
                .unwrap_or((658, 459)),
            _ => (col_x, (400 + u32::from(row) * 59).clamp(240, 495)),
        },
    }
}

/// Atomic execution driver decoupled from QuestPlugin planning logic (SPEC_03 Section 3.4).
#[async_trait]
pub trait DeviceActionDriver: Send + Sync {
    async fn execute_action(&self, serial: &str, action: &QuestAction) -> Result<(), String>;

    async fn execute_checked_action(
        &self,
        serial: &str,
        snapshot: &atfarm_contracts::WorldSnapshot,
        action: &QuestAction,
    ) -> Result<(), String> {
        crate::game_api::validate_world_action(snapshot, action)?;
        if matches!(action, QuestAction::NativeSelectNpc { .. }
            | QuestAction::NativeBasicAttack | QuestAction::NativeAttackBurst { .. })
        {
            if snapshot.skill_wheel_open == Some(false) {
                return Err("COMBAT_UI_NOT_READY: restore skill wheel before combat".into());
            }
            if snapshot.combat_ram.is_some()
                && matches!(action,QuestAction::NativeBasicAttack | QuestAction::NativeAttackBurst{..})
            {
                use crate::missions::kht2::common::combat_readiness;
                if combat_readiness::normal_attack(snapshot) != snapshot.right_skill_id {
                    return Err("COMBAT_CAST_BLOCKED: native normal skill not bound".into());
                }
                let id = crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(snapshot)
                    .or(snapshot.locked_target_npc_id)
                    .or_else(|| snapshot.client_context_target.as_ref().map(|t|t.dw_id).filter(|id|*id>0))
                    .ok_or("COMBAT_RANGE_UNKNOWN: target context missing")?;
                if combat_readiness::out_of_range(snapshot,id) != Some(false) {
                    return Err("COMBAT_OUT_OF_RANGE: exact MPS approach required".into());
                }
            }
            if let Some(reason) = crate::engine_hook::guard_zero_blind_tap(snapshot, action) {
                return Err(format!("COMBAT_TARGET_REJECTED: {reason}"));
            }
            if let QuestAction::NativeSelectNpc { npc_id, npc_index } = action {
                // raw_kind is the legacy +0x71 diagnostic byte, not KNpc::m_Kind.
                // In particular raw_kind=8, canonical kind=0 is a valid combat target.
                if !snapshot.nearby_monsters.iter().any(|mob| {
                    mob.npc_id == *npc_id && mob.npc_index == *npc_index && mob.kind == 0
                        && mob.hp > 0 && snapshot.map_id == Some(mob.map_id)
                }) {
                    return Err("COMBAT_TARGET_REJECTED: live NPC id/index binding missing".into());
                }
            }
        }
        if matches!(action, QuestAction::ToggleSkillWheel)
            && crate::core::arbitrator::combat_ui_restore_action(snapshot)
                != Some(QuestAction::ToggleSkillWheel)
        {
            return Err("COMBAT_UI_NOT_READY: skill wheel toggle requires known closed HUD".into());
        }
        if let QuestAction::NativeNavigateToMps { map_id, x_mps, y_mps } = action {
            crate::game_api::nav::validate_engine_destination(
                snapshot, *map_id, atfarm_contracts::MpsCoord { x: *x_mps, y: *y_mps })?;
        }
        let walk_target = match action {
            QuestAction::NativeWalkTo { x_map, y_map } =>
                Some(atfarm_contracts::MapCellCoord { x_map:*x_map,y_map:*y_map }.mps()
                    .ok_or("TERRAIN_UNKNOWN: coordinate overflow")?),
            QuestAction::NativeWalkToMps { x_mps,y_mps } =>
                Some(atfarm_contracts::MpsCoord { x:*x_mps,y:*y_mps }),
            _ => None,
        };
        if let Some(target) = walk_target {
            let terrain = snapshot.terrain.as_ref().filter(|terrain| Some(terrain.map_id) == snapshot.map_id)
                .ok_or("TERRAIN_UNKNOWN: no matching live terrain")?;
            let from = snapshot.position_mps.ok_or("TERRAIN_UNKNOWN: missing exact MPS position")?;
            if crate::core::terrain::is_walkable_cell(terrain, target) != atfarm_contracts::CellWalkability::Clear
                || !crate::core::terrain::is_navigation_segment_clear(terrain, from, target) {
                return Err("TERRAIN_BLOCKED_OR_UNKNOWN: walk dispatch refused".into());
            }
            let dx = i64::from(target.x)-i64::from(from.x);
            let dy = i64::from(target.y)-i64::from(from.y);
            if dx*dx+dy*dy > 32*32 {
                let aligned = crate::game_api::nav::engine_endpoint(target);
                if crate::core::terrain::is_walkable_cell(terrain,aligned) != atfarm_contracts::CellWalkability::Clear
                    || !crate::core::terrain::is_navigation_segment_clear(terrain,from,aligned) {
                    return Err("TERRAIN_BLOCKED_OR_UNKNOWN: engine aligned endpoint refused".into());
                }
            }
        }
        if matches!(action, QuestAction::NativeSelectNpc { .. } | QuestAction::NativeBasicAttack
            | QuestAction::NativeAttackBurst { .. }) {
            self.execute_bound_combat(serial,snapshot,action).await
        } else {
            self.execute_bound_dialog(serial, snapshot, action).await
        }
    }

    async fn execute_bound_dialog(&self, serial: &str, _snapshot: &atfarm_contracts::WorldSnapshot,
        action: &QuestAction) -> Result<(),String> {
        self.execute_action(serial,action).await
    }

    async fn execute_bound_combat(&self, serial: &str, _snapshot: &atfarm_contracts::WorldSnapshot,
        action: &QuestAction) -> Result<(),String> {
        self.execute_action(serial,action).await
    }

    /// Captures a single offline forensic PNG screenshot ONLY when freezing on Unknown State.
    async fn capture_forensic_screenshot(&self, serial: &str) -> Result<Option<Vec<u8>>, String> {
        let _ = serial;
        Ok(None)
    }
}

/// Real ADB action driver using silent hidden subprocesses (`CREATE_NO_WINDOW`)
/// with dynamic resolution scaling from `wm size` (SPEC_04 §5.2).
#[derive(Clone)]
pub struct AdbActionDriver {
    adb_binary: PathBuf,
    timeout: Duration,
    ui_map: Arc<UiActionMap>,
    resolution_cache: Arc<Mutex<HashMap<String, (u32, u32)>>>,
    native_bridge: Arc<dyn NativeGameApiBridge>,
}

impl std::fmt::Debug for AdbActionDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdbActionDriver")
            .field("adb_binary", &self.adb_binary)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl AdbActionDriver {
    pub fn new(adb_binary: impl Into<PathBuf>) -> Self {
        Self {
            adb_binary: adb_binary.into(),
            timeout: Duration::from_secs(6),
            ui_map: Arc::new(UiActionMap::default()),
            resolution_cache: Arc::new(Mutex::new(HashMap::new())),
            native_bridge: Arc::new(SubprocessNativeGameApiBridge::default()),
        }
    }

    pub fn with_ui_map(mut self, ui_map: UiActionMap) -> Self {
        self.ui_map = Arc::new(ui_map);
        self
    }

    pub fn with_native_bridge(mut self, bridge: Arc<dyn NativeGameApiBridge>) -> Self {
        self.native_bridge = bridge;
        self
    }

    async fn resolve_screen_size(&self, serial: &str) -> (u32, u32) {
        if let Some(&cached) = self.resolution_cache.lock().unwrap().get(serial) {
            return cached;
        }
        let detected = self
            .run_adb(
                serial,
                &["shell".to_string(), "wm".to_string(), "size".to_string()],
            )
            .await
            .ok()
            .and_then(|bytes| parse_wm_size_output(&String::from_utf8_lossy(&bytes)))
            .unwrap_or((1280, 720));
        self.resolution_cache
            .lock()
            .unwrap()
            .insert(serial.to_string(), detected);
        detected
    }

    async fn tap_normalized(&self, serial: &str, norm_x: u32, norm_y: u32) -> Result<(), String> {
        let (tw, th) = self.resolve_screen_size(serial).await;
        let (x, y) = scale_normalized_coords(
            norm_x,
            norm_y,
            self.ui_map.base_width,
            self.ui_map.base_height,
            tw,
            th,
        );
        self.tap(serial, x, y).await
    }

    fn point(&self, key: &str, fallback_x: u32, fallback_y: u32) -> (u32, u32) {
        self.ui_map
            .points
            .get(key)
            .map(|p| (p.x, p.y))
            .unwrap_or((fallback_x, fallback_y))
    }

    async fn run_adb(&self, serial: &str, extra: &[String]) -> Result<Vec<u8>, String> {
        let mut args = Vec::with_capacity(extra.len() + 2);
        args.push("-s".to_string());
        args.push(serial.to_string());
        args.extend(extra.iter().cloned());
        let out = run_silent_command(&self.adb_binary, &args, None, self.timeout).await?;
        if !out.success() {
            return Err(format!(
                "ADB action failed (code={}): {}",
                out.exit_code,
                out.stderr_lossy().trim()
            ));
        }
        Ok(out.stdout)
    }

    async fn tap(&self, serial: &str, x: i32, y: i32) -> Result<(), String> {
        self.run_adb(
            serial,
            &[
                "shell".to_string(),
                "input".to_string(),
                "tap".to_string(),
                x.to_string(),
                y.to_string(),
            ],
        )
        .await?;
        Ok(())
    }

    async fn send_keyevent(&self, serial: &str, keycode: u32) -> Result<(), String> {
        self.run_adb(
            serial,
            &[
                "shell".to_string(),
                "input".to_string(),
                "keyevent".to_string(),
                keycode.to_string(),
            ],
        )
        .await?;
        Ok(())
    }
}

#[async_trait]
impl DeviceActionDriver for AdbActionDriver {
    async fn execute_bound_dialog(&self, serial: &str, snapshot: &atfarm_contracts::WorldSnapshot,
        action: &QuestAction) -> Result<(),String> {
        if let QuestAction::SelectDialogOption { dialog_id, option_index } = action {
            if (atfarm_contracts::DIALOG_ID_MSGSEL_BASE+1..=atfarm_contracts::DIALOG_ID_MSGSEL_BASE+9)
                .contains(dialog_id) {
                let op = crate::game_api::dialog::bind_msgsel(snapshot,*dialog_id,*option_index)?;
                let receipt = self.native_bridge.dispatch(serial,&op).await?;
                return if receipt.ok && receipt.dispatched_on_main_thread && receipt.uoper == 0x15 {
                    Ok(())
                } else { Err(format!("MSGSEL_DISPATCH_REJECTED: {}",receipt.detail)) };
            }
        }
        self.execute_action(serial,action).await
    }
    async fn execute_bound_combat(&self, serial: &str, snapshot: &atfarm_contracts::WorldSnapshot,
        action: &QuestAction) -> Result<(),String> {
        let id = match action {
            QuestAction::NativeSelectNpc { npc_id, .. } => Some(*npc_id),
            _ => crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(snapshot)
                .or(snapshot.locked_target_npc_id)
                .or_else(|| snapshot.client_context_target.as_ref().map(|t| t.dw_id)),
        }.ok_or("COMBAT_TARGET_UNKNOWN")?;
        let target = snapshot.nearby_monsters.iter().find(|m| m.npc_id == id)
            .ok_or("COMBAT_TARGET_UNKNOWN")?;
        let op = NativeOpRequest::NativeBoundCombat {
            npc_id:id, npc_index:target.npc_index,
            template_key:target.template_key.ok_or("COMBAT_TEMPLATE_UNKNOWN")?,
            expected_name:target.name.clone(),
            cast: !matches!(action,QuestAction::NativeSelectNpc { .. }),
        };
        let receipt = self.native_bridge.dispatch(serial,&op).await?;
        if op.accepts_combat_receipt(&receipt) { Ok(()) }
        else { Err(format!("Native bound combat rejected: {}",receipt.detail)) }
    }

    async fn execute_action(&self, serial: &str, action: &QuestAction) -> Result<(), String> {
        // Coordinates are stored in normalized 960x540 space and dynamically scaled via `wm size`.
        match action {
            QuestAction::TriggerQuestHyperlink { payload, .. } => match payload.as_str() {
                "level_up_now" => {
                    // Zero-UI via NativeGameApiBridge (0 Character tab open/close taps)
                    let receipt = self
                        .native_bridge
                        .dispatch(serial, &NativeOpRequest::NativeLevelUp)
                        .await?;
                    if !receipt.ok {
                        return Err(format!("NativeLevelUp thất bại: {}", receipt.detail));
                    }
                    Ok(())
                }
                _ if payload.starts_with("action_point:") => {
                    let arg = payload
                        .strip_prefix("action_point:")
                        .unwrap_or_default()
                        .trim();
                    let arg_hex = crate::missions::kht2::common::native_bridge::encode_action_point_hex(arg)?;
                    let receipt = self
                        .native_bridge
                        .dispatch(serial, &NativeOpRequest::NativeActionPoint { arg_hex })
                        .await?;
                    if !receipt.ok {
                        return Err(format!("NativeActionPoint thất bại: {}", receipt.detail));
                    }
                    Ok(())
                }
                "grind_attack_cycle" | "walk_to_grind_field" | "quick_talk" =>
                    Err("WORLD_NATIVE_ONLY: legacy world hyperlink disabled".into()),
                "close_storebox" => {
                    let (sx, sy) = self.point("storebox_close_btn", 410, 52);
                    let _ = self.tap_normalized(serial, sx, sy).await;
                    let (bx, by) = self.point("bag_close_btn", 913, 25);
                    self.tap_normalized(serial, bx, by).await
                }
                "close_shop" => {
                    let (sx, sy) = self.point("shop_close_btn", 563, 25);
                    let _ = self.tap_normalized(serial, sx, sy).await;
                    let (bx, by) = self.point("bag_close_btn", 913, 25);
                    self.tap_normalized(serial, bx, by).await
                }
                "hyperlink_right" => {
                    let (x, y) = self.point("quest_tracker_row0_right", 180, 162);
                    self.tap_normalized(serial, x, y).await
                }
                "hyperlink_left" => {
                    let (x, y) = self.point("quest_tracker_row0_left", 94, 162);
                    self.tap_normalized(serial, x, y).await
                }
                "hyperlink_line2" => {
                    let (x, y) = self.point("quest_tracker_row0_line2", 112, 182);
                    self.tap_normalized(serial, x, y).await
                }
                _ => {
                    let (x, y) = self.point("quest_tracker_row0", 139, 162);
                    self.tap_normalized(serial, x, y).await
                }
            },
            QuestAction::SelectDialogOption {
                dialog_id,
                option_index: _,
            } => {
                if (DIALOG_ID_TALK_ADVANCE..=DIALOG_ID_TALK_ADVANCE + 90).contains(dialog_id) {
                    let (x, y) = self.point("talk_advance_area", 480, 420);
                    return self.tap_normalized(serial, x, y).await;
                }
                if *dialog_id == DIALOG_ID_INFO_CONFIRM {
                    let (x, y) = self.point("info_confirm_btn", 405, 330);
                    return self.tap_normalized(serial, x, y).await;
                }
                Err("MSGSEL_VECTOR_UNVERIFIED: snapshot-bound native dispatch required".into())
            }
            QuestAction::CloseDialog { dialog_id, attempt } => {
                // KEYCODE_ESCAPE = 111 on Android/LDPlayer.
                const KEYCODE_ESCAPE: u32 = 111;
                if (DIALOG_ID_TALK_ADVANCE..=DIALOG_ID_TALK_ADVANCE + 90).contains(dialog_id) {
                    let (x, y) = self.point("talk_advance_area", 480, 420);
                    return self.tap_normalized(serial, x, y).await;
                }
                // Escape is an explicit UI dismissal, with RAM postcondition.
                // Never tap the playfield or move the joystick to close a dialog.
                let _ = attempt;
                self.send_keyevent(serial, KEYCODE_ESCAPE).await
            }
            QuestAction::CloseMapOverlay => {
                // SPEC_19: Đóng Bản đồ lớn (`KUiWorldmap`) qua nút `X` góc phải trên (907, 31 trong 960x540 = 1210, 42 trong 1280x720)
                let (x, y) = self.point("map_overlay_close_btn", 907, 31);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::CloseBagOverlay => {
                // SPEC_19: Đóng cửa sổ Hành Trang (`KUiItem`) thừa qua nút `X` góc phải trên (912, 30 trong 960x540 = 1216, 40 trong 1280x720)
                let (x, y) = self.point("bag_close_btn", 912, 30);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::ToggleHorse => {
                // Zero-UI native BtnHorse handler (0x00A4CB34..0x00A4CBCB): OperationRequest(0x06, 1, 0)
                let receipt = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeToggleHorse)
                    .await?;
                if !receipt.ok {
                    return Err(format!("NativeToggleHorse thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::AllocateStats {
                str_pts,
                int_pts,
                vit_pts,
                agi_pts,
                dex_pts,
            } => {
                // Zero-UI via NativeGameApiBridge (0 Character tab open/close taps)
                let op = NativeOpRequest::NativeAllocateStatBatch {
                    deltas: [
                        (*str_pts).min(u32::from(u16::MAX)) as u16,
                        (*agi_pts).min(u32::from(u16::MAX)) as u16,
                        (*int_pts).min(u32::from(u16::MAX)) as u16,
                        (*vit_pts).min(u32::from(u16::MAX)) as u16,
                        (*dex_pts).min(u32::from(u16::MAX)) as u16,
                    ],
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeAllocateStat thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeLevelUp => {
                let receipt = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeLevelUp)
                    .await?;
                if !receipt.ok {
                    return Err(format!("NativeLevelUp thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeAllocateStat {
                strength,
                agility,
                energy,
                vitality,
                dexterity,
            } => {
                let op = NativeOpRequest::NativeAllocateStatBatch {
                    deltas: [*strength, *agility, *energy, *vitality, *dexterity],
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeAllocateStat thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeCreateTeam => {
                let receipt = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeCreateTeam)
                    .await?;
                if !receipt.ok {
                    return Err(format!("NativeCreateTeam thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeLeaveTeam => {
                let receipt = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeLeaveTeam)
                    .await?;
                if !receipt.ok {
                    return Err(format!("NativeLeaveTeam thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeInviteTeam {
                npc_id,
                npc_index,
                name,
            } => {
                let op = NativeOpRequest::NativeInviteTeam {
                    npc_id: *npc_id,
                    npc_index: *npc_index,
                    name: name.clone(),
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeInviteTeam thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeApplyJoinTeam {
                npc_id,
                npc_index,
                name,
            } => {
                let op = NativeOpRequest::NativeApplyJoinTeam {
                    npc_id: *npc_id,
                    npc_index: *npc_index,
                    name: name.clone(),
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeApplyJoinTeam thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeAddFriend {
                npc_id,
                npc_index,
                name,
            } => {
                let op = NativeOpRequest::NativeAddFriend {
                    npc_id: *npc_id,
                    npc_index: *npc_index,
                    name: name.clone(),
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeAddFriend thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeUseItem { n_idx } => {
                let op = NativeOpRequest::NativeUseItem { n_idx: *n_idx };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeUseItem thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeSetShortcutSkill { skill_id, is_right } => {
                let op = NativeOpRequest::NativeSetShortcutSkill {
                    skill_id: *skill_id,
                    is_right: *is_right,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!(
                        "NativeSetShortcutSkill thất bại: {}",
                        receipt.detail
                    ));
                }
                Ok(())
            }
            QuestAction::NativeSortBag { room } => {
                let op = NativeOpRequest::NativeSortBag { room: *room };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeSortBag thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeStoreMoney { is_deposit, amount } => {
                let op = NativeOpRequest::NativeStoreMoney {
                    is_deposit: *is_deposit,
                    amount: *amount,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeStoreMoney thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::ObserveOnly { wait_ms } => {
                tokio::time::sleep(Duration::from_millis((*wait_ms).min(150))).await;
                Ok(())
            }
            QuestAction::NativeInteractNearest =>
                Err("WORLD_NATIVE_ONLY: exact kind-6 NPC binding required".into()),
            QuestAction::NativeInteractNpc { npc_id, npc_index, template_key } => {
                let receipt = self.native_bridge.dispatch(serial, &NativeOpRequest::NativeInteractNpc {
                    npc_id: *npc_id, npc_index: *npc_index, template_key: *template_key,
                }).await?;
                if receipt.ok { Ok(()) } else { Err(format!("Exact NPC interaction rejected: {}", receipt.detail)) }
            }
            QuestAction::NativeSellItem { n_idx } => {
                let op = NativeOpRequest::NativeSellItem { n_idx: *n_idx };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeSellItem thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeEquipItem { n_idx, x, y } => {
                let op = NativeOpRequest::NativeEquipItem {
                    n_idx: *n_idx,
                    x: *x,
                    y: *y,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeEquipItem thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeBuyItem { shop_n_idx, count } => {
                let op = NativeOpRequest::NativeBuyItem {
                    shop_n_idx: *shop_n_idx,
                    count: *count,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeBuyItem thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeSelectNpc { .. }
            | QuestAction::NativeBasicAttack
            | QuestAction::NativeAttackBurst { .. } => {
                // Exact binding carries the pool index without a vendor-view request. HUD attack taps
                // hit the Plugin menu when the skill wheel is collapsed.
                let op = NativeOpRequest::combat_action(action)
                    .ok_or("Native bridge: invalid combat request")?;
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if op.accepts_combat_receipt(&receipt) {
                    Ok(())
                } else {
                    Err(format!("Native bridge combat dispatch rejected: {}", receipt.detail))
                }
            }
            QuestAction::ToggleSkillWheel => {
                let (tx, ty) = self.point("skill_wheel_toggle_btn", 919, 379);
                self.tap_normalized(serial, tx, ty).await
            }
            QuestAction::TapCombatTarget { .. } =>
                Err("WORLD_NATIVE_ONLY: canvas combat taps disabled".into()),
            QuestAction::ClickSortBagButton => {
                // SPEC_21: Gọi `NativeSortBag(room=2)` qua Core RAM VÀ bấm nút `Sắp xếp` trên cột phải `Hành Trang`
                // (`(859, 341)` trên lưới chuẩn `960x540`, tương ứng `(1145, 455)` trên `1280x720`).
                let _ = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeSortBag { room: 2 })
                    .await;
                let (sx, sy) = self.point("bag_sort_btn", 859, 341);
                self.tap_normalized(serial, sx, sy).await
            }
            QuestAction::NativeMeditate => {
                if let Ok(receipt) = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeMeditate)
                    .await
                {
                    if receipt.ok {
                        return Ok(());
                    }
                }
                let (x, y) = self.point("meditate_btn", 424, 460);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::NativePickupObj { obj_id, obj_index } => {
                let op = NativeOpRequest::NativePickupObj {
                    obj_id: *obj_id,
                    obj_index: *obj_index,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativePickupObj thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativePickupBurst {
                obj_id,
                obj_index,
                repeats,
                interval_ms,
            } => {
                let op = NativeOpRequest::NativePickupBurst {
                    obj_id: *obj_id,
                    obj_index: *obj_index,
                    repeats: *repeats,
                    interval_ms: *interval_ms,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativePickupBurst thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeWalkTo { x_map, y_map } => {
                let op = NativeOpRequest::NativeWalkTo {
                    x_map: *x_map,
                    y_map: *y_map,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !op.accepts_walk_receipt(&receipt) {
                    return Err(format!("NativeWalkTo thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeWalkToMps { x_mps, y_mps } => {
                let op = NativeOpRequest::NativeWalkToMps {
                    x_mps:*x_mps,y_mps:*y_mps,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !op.accepts_walk_receipt(&receipt) {
                    return Err(format!("NativeWalkToMps thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeNavigateToMps { map_id, x_mps, y_mps } => {
                let op = NativeOpRequest::NativeNavigateToMps {
                    map_id: *map_id, x_mps: *x_mps, y_mps: *y_mps,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !op.accepts_walk_receipt(&receipt) {
                    return Err(format!("NativeNavigateToMps failed: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::NativeSellItemStack { n_idx, count } => {
                let op = NativeOpRequest::NativeSellItemStack {
                    n_idx: *n_idx,
                    count: *count,
                };
                let receipt = self.native_bridge.dispatch(serial, &op).await?;
                if !receipt.ok {
                    return Err(format!("NativeSellItemStack thất bại: {}", receipt.detail));
                }
                Ok(())
            }
            QuestAction::UseItem { item_id } => {
                let (x, y) = if *item_id == 1002 {
                    self.point("mp_potion_slot", 690, 480)
                } else {
                    self.point("hp_potion_slot", 645, 480)
                };
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::SetPkMode { mode } => {
                if *mode != PkMode::LuyenCong {
                    return Err("TRAINING_MODE_ONLY: changing to another PK mode is forbidden".into());
                }
                let receipt = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeSetPkMode { mode: 0 })
                    .await?;
                if receipt.ok {
                    Ok(())
                } else {
                    Err(format!("TRAINING_MODE_SET_FAILED: {}", receipt.detail))
                }
            }
            QuestAction::Meditate { .. } => {
                if let Ok(receipt) = self
                    .native_bridge
                    .dispatch(serial, &NativeOpRequest::NativeMeditate)
                    .await
                {
                    if receipt.ok {
                        return Ok(());
                    }
                }
                let (x, y) = self.point("meditate_btn", 424, 460);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::RespawnInTown => {
                let (x, y) = self.point("respawn_town_btn", 480, 317);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::NudgeMove { .. } => Err("WORLD_NATIVE_ONLY: use terrain-checked MPS walk".into()),
            QuestAction::ReturnToTown => {
                // SPEC_20 Zero-Blind-Tap: legacy `(885, 86)` overlaps the minimap and opens Big Map.
                // Never blindly tap HUD coordinates when no town-scroll/blacksmith route is open.
                Ok(())
            }
            QuestAction::RepairEquipment => {
                // SPEC_20 Zero-Blind-Tap: never blindly tap playfield `(810, 420)` outside a blacksmith UI.
                Ok(())
            }
            QuestAction::NativeRepairItem { n_idx, dw_id, maximum_quote } => {
                let receipt = self.native_bridge.dispatch(serial, &NativeOpRequest::NativeRepairItem {
                    n_idx: *n_idx, dw_id: *dw_id, maximum_quote: *maximum_quote,
                }).await?;
                if receipt.ok { Ok(()) } else { Err(format!("Repair item rejected: {}", receipt.detail)) }
            }
            QuestAction::SellJunk => {
                let (x, y) = self.point("sell_junk_btn", 765, 420);
                self.tap_normalized(serial, x, y).await
            }
            QuestAction::UseFreeBuff => {
                let (x, y) = self.point("free_buff_btn", 735, 480);
                self.tap_normalized(serial, x, y).await
            }
        }
    }

    async fn capture_forensic_screenshot(&self, _serial: &str) -> Result<Option<Vec<u8>>, String> {
        // Phase B forensic evidence is RAM + JSON + text only, including unknown states.
        // Never invoke a device capture command as a side effect of fail-closed handling.
        Ok(None)
    }
}

/// Deterministic mock action driver for offline scenario & replay tests (`U19`..`U27`).
#[derive(Clone, Default)]
pub struct MockActionDriver {
    actions: Arc<Mutex<Vec<(String, QuestAction)>>>,
    action_delay: Duration,
}

impl MockActionDriver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.action_delay = delay;
        self
    }

    pub fn recorded_actions(&self) -> Vec<(String, QuestAction)> {
        self.actions.lock().unwrap().clone()
    }

    pub fn recorded_for_serial(&self, serial: &str) -> Vec<QuestAction> {
        self.actions
            .lock()
            .unwrap()
            .iter()
            .filter(|(s, _)| s == serial)
            .map(|(_, a)| a.clone())
            .collect()
    }

    pub fn clear(&self) {
        self.actions.lock().unwrap().clear();
    }
}

#[async_trait]
impl DeviceActionDriver for MockActionDriver {
    async fn execute_action(&self, serial: &str, action: &QuestAction) -> Result<(), String> {
        if !self.action_delay.is_zero() {
            tokio::time::sleep(self.action_delay).await;
        }
        self.actions
            .lock()
            .unwrap()
            .push((serial.to_string(), action.clone()));
        Ok(())
    }

    async fn capture_forensic_screenshot(&self, _serial: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u30_scale_normalized_coords_from_960x540_to_any_resolution() {
        // Identity 960x540 -> 960x540
        assert_eq!(
            scale_normalized_coords(480, 270, 960, 540, 960, 540),
            (480, 270)
        );
        // Scale to 1280x720 (exact 4/3)
        assert_eq!(
            scale_normalized_coords(480, 270, 960, 540, 1280, 720),
            (640, 360)
        );
        assert_eq!(
            scale_normalized_coords(112, 161, 960, 540, 1280, 720),
            (149, 215)
        );
        // Scale to 1600x900 (exact 5/3)
        assert_eq!(
            scale_normalized_coords(480, 270, 960, 540, 1600, 900),
            (800, 450)
        );
        assert_eq!(
            scale_normalized_coords(900, 510, 960, 540, 1600, 900),
            (1500, 850)
        );
        // Parse `wm size` output including Override size & portrait swap to landscape
        assert_eq!(
            parse_wm_size_output("Physical size: 540x960\nOverride size: 1280x720\n"),
            Some((1280, 720))
        );
        assert_eq!(
            parse_wm_size_output("Physical size: 900x1600\n"),
            Some((1600, 900))
        );
    }
}
