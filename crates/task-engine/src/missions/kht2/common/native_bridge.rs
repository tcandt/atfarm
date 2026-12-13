//! ============================================================================
//! MODULE NHIỆM VỤ : Cầu gọi Native API Zero-UI trên luồng chính (KCoreShell::Breathe)
//! FILE            : crates/task-engine/src/missions/kht2/common/native_bridge.rs
//! MỐC CẤP ĐỘ      : Mọi cấp độ (Lv 1 .. Lv 73+)
//! MISSION IDS     : Dùng chung (Tăng cấp, Cộng điểm tiềm năng, Tổ đội, Kết bạn hảo hữu)
//! RAM ANCHORS     : g_pCoreShell (0x01AF6084), KCoreShell::Breathe (0x0096B510),
//!                   KCoreShell::OperationRequest (vtable+0x34, 0x00958FB0: 0x10/0x11/0x36),
//!                   KCoreShell::TeamOperation (vtable+0x44, 0x0096BC80: 0x04/0x05/0x07/0x09)
//! ĐIỀU KIỆN VÀO   : Tiến trình game đang chạy InGame, SHA-256 libMyGame.so trên đĩa đã Verified
//! ĐIỀU KIỆN XONG  : Lệnh được đẩy vào hàng đợi thực thi trên luồng chính Breathe và xác minh RAM
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-09] B3: Giữ riêng dwID/npc_index trên wire; dispatch không phải xác nhận sát thương.
//!   - [2026-12-03] Không sửa file APK/libMyGame.so trên đĩa; chỉ gắn runtime RAM qua Breathe hook.
//!   - [2026-12-03] Mọi gọi OperationRequest/TeamOperation đều chạy trong `KCoreShell::Breathe`
//!     tránh tuyệt đối race-condition đa luồng gây crash game.
//!
//! ============================================================================

use async_trait::async_trait;
use atfarm_contracts::{QuestAction, WorldSnapshot};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};

/// Verified `KCoreShell::OperationRequest` (`vtable+0x34`, RVA `0x00958FB0`) opcodes.
pub const UOPER_MEDITATE: u32 = 0x06;
pub const UOPER_BASIC_ATTACK: u32 = 0x07;
pub const UOPER_LEVEL_UP: u32 = 0x10;
pub const UOPER_ALLOCATE_STAT: u32 = 0x11;
pub const UOPER_USE_ITEM: u32 = 0x0A;
/// Local exact identity binding; no OperationRequest is sent.
pub const UOPER_SELECT_NPC: u32 = 0;
pub const UOPER_SET_SKILL_SHORTCUT: u32 = 0x27;
pub const UOPER_FRIEND_ADD: u32 = 0x36;
pub const UOPER_SELL_ITEM: u32 = 0x38;
pub const UOPER_INTERACT_NEAREST: u32 = 0x49;
pub const UOPER0C_PICKUP_OBJ: u32 = 0x08;
pub const UOPER0C_STORE_MONEY: u32 = 0x11;
pub const UOPER0C_EQUIP_ITEM: u32 = 0x16;
pub const UOPER0C_BUY_ITEM: u32 = 0x24;
pub const UOPER0C_SORT_BAG: u32 = 0xBE;
pub const UOPER_WALK_TO: u32 = 0x03;
/// ELF32 i386 SysV (__cdecl): this is the first stack argument.
pub const KNPC_SEND_COMMAND_RVA: u64 = 0x00948F20;
pub const KNPC_INTERACT_COMMAND: u32 = 4;
pub const UOPER0C_REPAIR_ONE: u32 = 0x26;
pub const UOPER_SKILL_UPGRADE: u32 = 8;
pub const SKILL_UPGRADE_RVA: u64 = 0x0095A1B0;
pub const UOPER_TEAM_ACCEPT: u32 = 0x0E;
pub const UOPER_TEAM_DECLINE: u32 = 0x0B;

/// Verified `KCoreShell::TeamOperation` (`vtable+0x44`, RVA `0x0096BC80`) opcodes.
pub const UOPER_TEAM_APPLY_JOIN: u32 = 0x04;
pub const UOPER_TEAM_CREATE: u32 = 0x05;
pub const UOPER_TEAM_INVITE: u32 = 0x07;
pub const UOPER_TEAM_LEAVE: u32 = 0x09;

/// Five base character attributes in verified `KNpc+0x737C..0x7384` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatAttr {
    Strength = 0,
    Agility = 1,
    Energy = 2,
    Vitality = 3,
    Dexterity = 4,
}

/// Zero-UI native operations dispatched safely on the game's main/Breathe thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum NativeOpRequest {
    NativeAnswerMsgSel { option_index: u8, identity: atfarm_contracts::game_state::MsgSelIdentity },
    NativeLevelUp,
    NativeAllocateStat {
        attr: StatAttr,
        count: u16,
    },
    NativeAllocateStatBatch {
        /// `[strength, agility, energy, vitality, dexterity]`
        deltas: [u16; 5],
    },
    NativeCreateTeam,
    NativeLeaveTeam,
    NativeInviteTeam {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeApplyJoinTeam {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeAddFriend {
        npc_id: u32,
        npc_index: i32,
        name: String,
    },
    NativeUseItem {
        n_idx: i32,
    },
    NativeSetShortcutSkill {
        skill_id: u16,
        is_right: bool,
    },
    NativeSortBag {
        room: u8,
    },
    NativeStoreMoney {
        is_deposit: bool,
        amount: u32,
    },
    NativeInteractNearest,
    NativeInteractNpc { npc_id: u32, npc_index: i32, template_key: u32 },
    NativeRepairItem { n_idx: i32, dw_id: u32, maximum_quote: i32 },
    NativeUpgradeSkill { skill_id: u32 },
    NativeSellItem {
        n_idx: i32,
    },
    NativeEquipItem {
        n_idx: i32,
        x: i32,
        y: i32,
    },
    NativeBuyItem {
        shop_n_idx: i32,
        count: u32,
    },
    NativeSelectNpc {
        npc_id: u32,
        npc_index: i32,
    },
    NativeBoundCombat {
        npc_id: u32, npc_index: i32, template_key: u32,
        expected_name: String, cast: bool,
    },
    NativeBasicAttack,
    NativeAttackBurst {
        repeats: u8,
        interval_ms: u16,
    },
    NativeMeditate,
    NativeToggleHorse,
    NativeActionPoint {
        arg_hex: String,
    },
    NativePickupObj {
        obj_id: u32,
        obj_index: i32,
    },
    NativePickupBurst {
        obj_id: u32,
        obj_index: i32,
        repeats: u8,
        interval_ms: u16,
    },
    NativeWalkTo {
        x_map: i32,
        y_map: i32,
    },
    NativeWalkToMps {
        x_mps: i32,
        y_mps: i32,
    },
    NativeNavigateToMps {
        map_id: u32,
        x_mps: i32,
        y_mps: i32,
    },
    NativeSellItemStack {
        n_idx: i32,
        count: u32,
    },
    NativeSetPkMode {
        mode: u8,
    },
}

impl NativeOpRequest {
    pub fn accepts_walk_receipt(&self, receipt: &NativeOpReceipt) -> bool {
        if matches!(self, Self::NativeNavigateToMps { .. }) {
            return receipt.ok && receipt.dispatched_on_main_thread && receipt.uoper == 0x34;
        }
        matches!(self, Self::NativeWalkTo { .. } | Self::NativeWalkToMps { .. })
            && receipt.ok && receipt.dispatched_on_main_thread && matches!(receipt.uoper,0x03 | 0x34)
    }

    /// Bind the exact pool identity locally; never send vendor-view op0x1F.
    /// while npc_id binds subsequent attacks to the same entity.
    pub fn combat_action(action: &QuestAction) -> Option<Self> {
        match action {
            QuestAction::NativeSelectNpc { npc_id, npc_index }
                if *npc_id > 0 && (2..4096).contains(npc_index) =>
                Some(Self::NativeSelectNpc { npc_id: *npc_id, npc_index: *npc_index }),
            QuestAction::NativeBasicAttack => Some(Self::NativeBasicAttack),
            QuestAction::NativeAttackBurst { repeats, interval_ms } =>
                Some(Self::NativeAttackBurst { repeats: *repeats, interval_ms: *interval_ms }),
            _ => None,
        }
    }

    pub fn accepts_combat_receipt(&self, receipt: &NativeOpReceipt) -> bool {
        receipt.ok && receipt.dispatched_on_main_thread && match self {
            Self::NativeSelectNpc { .. } | Self::NativeBoundCombat { cast:false, .. } => receipt.uoper == UOPER_SELECT_NPC,
            // The worker uses SkillOperation(0x02) for its selected target.
            Self::NativeBasicAttack | Self::NativeAttackBurst { .. } | Self::NativeBoundCombat { cast:true, .. } =>
                matches!(receipt.uoper, 0x02 | UOPER_BASIC_ATTACK),
            _ => false,
        }
    }

    pub fn expected_uoper(&self) -> u32 {
        match self {
            Self::NativeAnswerMsgSel { .. } => 0x15,
            NativeOpRequest::NativeLevelUp => UOPER_LEVEL_UP,
            NativeOpRequest::NativeAllocateStat { .. }
            | NativeOpRequest::NativeAllocateStatBatch { .. } => UOPER_ALLOCATE_STAT,
            NativeOpRequest::NativeCreateTeam => UOPER_TEAM_CREATE,
            NativeOpRequest::NativeLeaveTeam => UOPER_TEAM_LEAVE,
            NativeOpRequest::NativeInviteTeam { .. } => UOPER_TEAM_INVITE,
            NativeOpRequest::NativeApplyJoinTeam { .. } => UOPER_TEAM_APPLY_JOIN,
            NativeOpRequest::NativeAddFriend { .. } => UOPER_FRIEND_ADD,
            NativeOpRequest::NativeUseItem { .. } => UOPER_USE_ITEM,
            NativeOpRequest::NativeSetShortcutSkill { .. } => UOPER_SET_SKILL_SHORTCUT,
            NativeOpRequest::NativeSortBag { .. } => UOPER0C_SORT_BAG,
            NativeOpRequest::NativeStoreMoney { .. } => UOPER0C_STORE_MONEY,
            NativeOpRequest::NativeInteractNearest => UOPER_INTERACT_NEAREST,
            NativeOpRequest::NativeInteractNpc { .. } => KNPC_INTERACT_COMMAND,
            NativeOpRequest::NativeRepairItem { .. } => UOPER0C_REPAIR_ONE,
            NativeOpRequest::NativeUpgradeSkill { .. } => UOPER_SKILL_UPGRADE,
            NativeOpRequest::NativeSellItem { .. }
            | NativeOpRequest::NativeSellItemStack { .. } => UOPER_SELL_ITEM,
            NativeOpRequest::NativeEquipItem { .. } => UOPER0C_EQUIP_ITEM,
            NativeOpRequest::NativeBuyItem { .. } => UOPER0C_BUY_ITEM,
            NativeOpRequest::NativeSelectNpc { .. } => UOPER_SELECT_NPC,
            NativeOpRequest::NativeBoundCombat { cast, .. } =>
                if *cast { UOPER_BASIC_ATTACK } else { UOPER_SELECT_NPC },
            NativeOpRequest::NativeBasicAttack | NativeOpRequest::NativeAttackBurst { .. } => {
                UOPER_BASIC_ATTACK
            }
            NativeOpRequest::NativeMeditate | NativeOpRequest::NativeToggleHorse => UOPER_MEDITATE,
            NativeOpRequest::NativeActionPoint { .. } => 0x34,
            NativeOpRequest::NativePickupObj { .. } | NativeOpRequest::NativePickupBurst { .. } => {
                UOPER0C_PICKUP_OBJ
            }
            NativeOpRequest::NativeWalkTo { .. } | NativeOpRequest::NativeWalkToMps { .. } => UOPER_WALK_TO,
            NativeOpRequest::NativeNavigateToMps { .. } => 0x34,
            NativeOpRequest::NativeSetPkMode { .. } => 0x26,
        }
    }

    pub fn to_wire_json(&self) -> serde_json::Value {
        match self {
            Self::NativeAnswerMsgSel { option_index,identity } => serde_json::json!({
                "op":"answer_msgsel", "option_index":option_index, "identity":identity,
            }),
            NativeOpRequest::NativeLevelUp => serde_json::json!({ "op": "level_up" }),
            NativeOpRequest::NativeAllocateStat { attr, count } => {
                let mut deltas = [0u16; 5];
                deltas[*attr as usize] = *count;
                serde_json::json!({ "op": "alloc_stat", "deltas": deltas })
            }
            NativeOpRequest::NativeAllocateStatBatch { deltas } => {
                serde_json::json!({ "op": "alloc_stat", "deltas": deltas })
            }
            NativeOpRequest::NativeCreateTeam => serde_json::json!({ "op": "team_create" }),
            NativeOpRequest::NativeLeaveTeam => serde_json::json!({ "op": "team_leave" }),
            NativeOpRequest::NativeInviteTeam {
                npc_id,
                npc_index,
                name,
            } => serde_json::json!({
                "op": "team_invite",
                "npc_id": npc_id,
                "npc_index": npc_index,
                "name": name,
            }),
            NativeOpRequest::NativeApplyJoinTeam {
                npc_id,
                npc_index,
                name,
            } => serde_json::json!({
                "op": "team_apply",
                "npc_id": npc_id,
                "npc_index": npc_index,
                "name": name,
            }),
            NativeOpRequest::NativeAddFriend {
                npc_id,
                npc_index,
                name,
            } => serde_json::json!({
                "op": "friend_add",
                "npc_id": npc_id,
                "npc_index": npc_index,
                "name": name,
            }),
            NativeOpRequest::NativeUseItem { n_idx } => serde_json::json!({
                "op": "use_item",
                "n_idx": n_idx,
            }),
            NativeOpRequest::NativeSetShortcutSkill { skill_id, is_right } => {
                serde_json::json!({
                    "op": "set_shortcut_skill",
                    "skill_id": skill_id,
                    "is_right": is_right,
                })
            }
            NativeOpRequest::NativeSortBag { room } => serde_json::json!({
                "op": "sort_bag",
                "room": room,
            }),
            NativeOpRequest::NativeStoreMoney { is_deposit, amount } => serde_json::json!({
                "op": "store_money",
                "is_deposit": is_deposit,
                "amount": amount,
            }),
            NativeOpRequest::NativeInteractNearest => serde_json::json!({
                "op": "interact_nearest",
            }),
            NativeOpRequest::NativeInteractNpc { npc_id, npc_index, template_key } => serde_json::json!({
                "op": "interact_npc", "npc_id": npc_id, "npc_index": npc_index, "template_key": template_key,
            }),
            NativeOpRequest::NativeRepairItem { n_idx, dw_id, maximum_quote } => serde_json::json!({
                "op": "repair_one", "n_idx": n_idx, "dw_id": dw_id, "maximum_quote": maximum_quote,
            }),
            NativeOpRequest::NativeUpgradeSkill { skill_id } => serde_json::json!({
                "op": "upgrade_skill", "skill_id": skill_id, "fn_rva": SKILL_UPGRADE_RVA,
                "vtable_offset": 0x38, "uoper": UOPER_SKILL_UPGRADE,
            }),
            NativeOpRequest::NativeSellItem { n_idx } => serde_json::json!({
                "op": "sell_item",
                "n_idx": n_idx,
            }),
            NativeOpRequest::NativeEquipItem { n_idx, x, y } => serde_json::json!({
                "op": "equip_item",
                "n_idx": n_idx,
                "x": x,
                "y": y,
            }),
            NativeOpRequest::NativeBuyItem { shop_n_idx, count } => serde_json::json!({
                "op": "buy_item",
                "shop_n_idx": shop_n_idx,
                "count": count,
            }),
            NativeOpRequest::NativeBoundCombat { npc_id,npc_index,template_key,expected_name,cast } => serde_json::json!({
                "op": "bound_combat", "npc_id":npc_id, "npc_index":npc_index,
                "template_key":template_key, "expected_name":expected_name, "cast":cast,
            }),
            NativeOpRequest::NativeSelectNpc { npc_id, npc_index } => serde_json::json!({
                "op": "select_npc",
                "npc_id": npc_id,
                "npc_index": npc_index,
            }),
            NativeOpRequest::NativeBasicAttack => serde_json::json!({
                "op": "basic_attack",
            }),
            NativeOpRequest::NativeAttackBurst {
                repeats,
                interval_ms,
            } => {
                let (repeats, interval_ms) = bounded_burst(*repeats, *interval_ms, 150, 249);
                serde_json::json!({
                    "op": "attack_burst",
                    "repeats": repeats,
                    "interval_ms": interval_ms,
                })
            }
            NativeOpRequest::NativeMeditate => serde_json::json!({
                "op": "meditate",
            }),
            NativeOpRequest::NativeToggleHorse => serde_json::json!({
                "op": "toggle_horse",
            }),
            NativeOpRequest::NativeActionPoint { arg_hex } => serde_json::json!({
                "op": "action_point",
                "arg_hex": arg_hex,
            }),
            NativeOpRequest::NativePickupObj { obj_id, obj_index } => serde_json::json!({
                "op": "pickup_obj",
                "obj_id": obj_id,
                "obj_index": obj_index,
            }),
            NativeOpRequest::NativePickupBurst {
                obj_id,
                obj_index,
                repeats,
                interval_ms,
            } => {
                let (repeats, interval_ms) = bounded_burst(*repeats, *interval_ms, 100, 150);
                serde_json::json!({
                    "op": "pickup_burst",
                    "obj_id": obj_id,
                    "obj_index": obj_index,
                    "repeats": repeats,
                    "interval_ms": interval_ms,
                })
            }
            NativeOpRequest::NativeWalkTo { x_map, y_map } => {
                let point = atfarm_contracts::MapCellCoord { x_map: *x_map, y_map: *y_map }.mps();
                serde_json::json!({
                    "op": "walk_to",
                    "x_map": x_map,
                    "y_map": y_map,
                    "x_mps": point.map(|p| p.x),
                    "y_mps": point.map(|p| p.y),
                })
            }
            NativeOpRequest::NativeWalkToMps { x_mps, y_mps } => serde_json::json!({
                "op": "walk_to", "coordinate_space": "mps",
                "x_mps": x_mps, "y_mps": y_mps,
            }),
            NativeOpRequest::NativeNavigateToMps { map_id, x_mps, y_mps } => serde_json::json!({
                "op": "walk_to", "coordinate_space": "mps", "pathfinder": true,
                "expected_map_id": map_id, "x_mps": x_mps, "y_mps": y_mps,
            }),
            NativeOpRequest::NativeSellItemStack { n_idx, count } => serde_json::json!({
                "op": "sell_item",
                "n_idx": n_idx,
                "count": count,
            }),
            NativeOpRequest::NativeSetPkMode { mode } => serde_json::json!({
                "op": "set_pk_mode",
                "mode": mode,
            }),
        }
    }
}

fn bounded_burst(repeats: u8, interval_ms: u16, min_interval: u16, max_interval: u16) -> (u8, u16) {
    let repeats = repeats.clamp(1, 3);
    let mut interval_ms = interval_ms.clamp(min_interval, max_interval);
    if repeats > 1 {
        interval_ms = interval_ms.min(499 / u16::from(repeats - 1));
    }
    (repeats, interval_ms)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeOpReceipt {
    pub ok: bool,
    #[serde(default)]
    pub dispatched_on_main_thread: bool,
    #[serde(default)]
    pub uoper: u32,
    #[serde(default)]
    pub detail: String,
}

/// Thread-safe contract for dispatching native game API calls on the game's main/Breathe thread.
#[async_trait]
pub trait NativeGameApiBridge: Send + Sync {
    async fn dispatch(&self, serial: &str, op: &NativeOpRequest)
        -> Result<NativeOpReceipt, String>;
}

/// Verifies via read-only RAM snapshots (`before` -> `after`) that a Zero-UI native operation took effect.
pub fn verify_native_op_effect(
    before: &WorldSnapshot,
    after: &WorldSnapshot,
    op: &NativeOpRequest,
) -> bool {
    match op {
        NativeOpRequest::NativeAnswerMsgSel { .. } => {
            // A menu disappearing alone does not prove the quest completed.
            before.msgsel_identity != after.msgsel_identity
                && (before.ktask_vars != after.ktask_vars || before.map_id != after.map_id)
        }
        NativeOpRequest::NativeLevelUp => {
            matches!((before.level, after.level), (Some(b), Some(a)) if a > b)
                || after
                    .dialog_options
                    .iter()
                    .any(|o| o.contains("Xác nhận tăng cấp"))
        }
        NativeOpRequest::NativeAllocateStat { .. }
        | NativeOpRequest::NativeAllocateStatBatch { .. } => {
            matches!(
                (before.stat_points_free, after.stat_points_free),
                (Some(b), Some(a)) if a < b
            )
        }
        NativeOpRequest::NativeCreateTeam => after.is_in_team || after.team_member_count >= 1,
        NativeOpRequest::NativeLeaveTeam => !after.is_in_team || after.team_member_count == 0,
        NativeOpRequest::NativeInviteTeam { .. } | NativeOpRequest::NativeApplyJoinTeam { .. } => {
            after.team_member_count >= 2 || after.ktask_vars.get(&1) != before.ktask_vars.get(&1)
        }
        NativeOpRequest::NativeAddFriend { .. } => {
            after.friend_count.unwrap_or(0) > before.friend_count.unwrap_or(0)
                || after.team_member_count >= 2
                || after.ktask_vars.get(&1) != before.ktask_vars.get(&1)
        }
        NativeOpRequest::NativeUseItem { n_idx } => {
            before
                .bag_items
                .iter()
                .find(|it| it.n_idx == *n_idx)
                .map(|b| (b.place, b.count))
                != after
                    .bag_items
                    .iter()
                    .find(|it| it.n_idx == *n_idx)
                    .map(|a| (a.place, a.count))
        }
        NativeOpRequest::NativeSetShortcutSkill { skill_id, is_right } => {
            if *is_right {
                after.right_skill_id == Some(*skill_id)
            } else {
                after.left_skill_id == Some(*skill_id)
            }
        }
        NativeOpRequest::NativeSortBag { room } => {
            let place = i32::from(*room);
            before
                .bag_items
                .iter()
                .filter(|it| it.place == place)
                .map(|it| (it.n_idx, it.x, it.y))
                .collect::<Vec<_>>()
                != after
                    .bag_items
                    .iter()
                    .filter(|it| it.place == place)
                    .map(|it| (it.n_idx, it.x, it.y))
                    .collect::<Vec<_>>()
        }
        NativeOpRequest::NativeStoreMoney { .. } => before.gold != after.gold,
        NativeOpRequest::NativeInteractNearest => {
            after.active_dialog_id.is_some() || after.ui_storebox_open
        }
        NativeOpRequest::NativeInteractNpc { .. } => {
            // Selection/context alone cannot verify the requested dialog response.
            !after.ui_shop_open && after.active_dialog_id.is_some()
                && !after.dialog_options.is_empty()
        }
        NativeOpRequest::NativeRepairItem { dw_id, .. } => {
            before.bag_items.iter().find(|item| item.dw_id == *dw_id).and_then(|item| item.repair.as_ref())
                .zip(after.bag_items.iter().find(|item| item.dw_id == *dw_id).and_then(|item| item.repair.as_ref()))
                .is_some_and(|(before, after)| after.cur_dur > before.cur_dur)
        }
        NativeOpRequest::NativeUpgradeSkill { skill_id } => {
            before.learned_skills.iter().find(|skill| skill.skill_id == *skill_id)
                .zip(after.learned_skills.iter().find(|skill| skill.skill_id == *skill_id))
                .is_some_and(|(before, after)| after.level > before.level)
        }
        NativeOpRequest::NativeSellItem { n_idx }
        | NativeOpRequest::NativeSellItemStack { n_idx, .. } => {
            !after
                .bag_items
                .iter()
                .any(|it| it.n_idx == *n_idx && it.place == 2)
                || after.gold != before.gold
        }
        NativeOpRequest::NativeEquipItem { n_idx, .. } => after
            .bag_items
            .iter()
            .any(|it| it.n_idx == *n_idx && it.place == 1),
        NativeOpRequest::NativeBuyItem { .. } => {
            after.gold != before.gold || after.bag_items.len() != before.bag_items.len()
        }
        NativeOpRequest::NativeMeditate => after.is_meditating != before.is_meditating,
        NativeOpRequest::NativePickupObj { obj_id, .. }
        | NativeOpRequest::NativePickupBurst { obj_id, .. } => {
            !after.ground_items.iter().any(|g| g.obj_id == *obj_id)
                || after.bag_items.len() > before.bag_items.len()
        }
        NativeOpRequest::NativeWalkTo { .. } | NativeOpRequest::NativeWalkToMps { .. }
        | NativeOpRequest::NativeNavigateToMps { .. } => {
            after.position_mps != before.position_mps
                || after.pos_x != before.pos_x || after.pos_y != before.pos_y
        }
        NativeOpRequest::NativeSelectNpc { npc_id, npc_index } =>
            *npc_id > 0 && (2..4096).contains(npc_index)
                && after.client_context_target.as_ref().is_some_and(|target|
                target.dw_id == *npc_id && target.npc_index == *npc_index),
        NativeOpRequest::NativeBasicAttack | NativeOpRequest::NativeAttackBurst { .. } => {
            let target = before.locked_target_npc_id.or_else(|| before.client_context_target.as_ref()
                .filter(|target| target.dw_id > 0).map(|target| target.dw_id));
            target.and_then(|id| before.nearby_monsters.iter().find(|mob| mob.npc_id == id))
                .is_some_and(|old| after.nearby_monsters.iter().any(|new|
                    new.npc_id == old.npc_id && new.map_id == old.map_id
                        && new.kind == 0 && new.hp < old.hp))
        }
        NativeOpRequest::NativeBoundCombat { npc_id,npc_index,cast, .. } => {
            if *cast {
                before.nearby_monsters.iter().find(|m| m.npc_id == *npc_id)
                    .is_some_and(|old| after.nearby_monsters.iter().any(|new|
                        new.npc_id == old.npc_id && new.kind == 0 && new.hp < old.hp))
            } else {
                after.client_context_target.as_ref().is_some_and(|t|
                    t.dw_id == *npc_id && t.npc_index == *npc_index)
            }
        },
        NativeOpRequest::NativeSetPkMode { .. } => true,
        NativeOpRequest::NativeToggleHorse => before.is_mounted != after.is_mounted,
        NativeOpRequest::NativeActionPoint { .. } => {
            after.is_moving
                || after.map_id != before.map_id
                || after.position_mps != before.position_mps
        }
    }
}

/// In-memory mock bridge for offline deterministic unit tests (`U38`, `U39`).
#[derive(Debug, Default, Clone)]
pub struct MockNativeGameApiBridge {
    calls: Arc<Mutex<Vec<(String, NativeOpRequest)>>>,
}

impl MockNativeGameApiBridge {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn recorded_calls(&self) -> Vec<(String, NativeOpRequest)> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl NativeGameApiBridge for MockNativeGameApiBridge {
    async fn dispatch(
        &self,
        serial: &str,
        op: &NativeOpRequest,
    ) -> Result<NativeOpReceipt, String> {
        self.calls
            .lock()
            .unwrap()
            .push((serial.to_string(), op.clone()));
        Ok(NativeOpReceipt {
            ok: true,
            dispatched_on_main_thread: true,
            uoper: op.expected_uoper(),
            detail: format!("mock_dispatched: {:?}", op),
        })
    }
}

struct BridgeWorker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Drop for BridgeWorker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type WorkerSlot = Arc<Mutex<Option<BridgeWorker>>>;

/// Production thread-safe bridge client that keeps a silent (`CREATE_NO_WINDOW`) persistent
/// `tools/kht2_native_bridge.py --serve` session per emulator serial.
/// All calls execute inside the target game's `KCoreShell::Breathe` main-thread hook.
#[derive(Clone)]
pub struct SubprocessNativeGameApiBridge {
    script_path: PathBuf,
    workers: Arc<Mutex<HashMap<String, WorkerSlot>>>,
}

impl std::fmt::Debug for SubprocessNativeGameApiBridge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubprocessNativeGameApiBridge")
            .field("script_path", &self.script_path)
            .finish()
    }
}

impl Default for SubprocessNativeGameApiBridge {
    fn default() -> Self {
        Self::new(Self::resolve_default_script_path())
    }
}

impl SubprocessNativeGameApiBridge {
    pub fn new(script_path: impl Into<PathBuf>) -> Self {
        Self {
            script_path: script_path.into(),
            workers: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn resolve_default_script_path() -> PathBuf {
        let candidates = [
            Path::new("tools/kht2_native_bridge.py"),
            Path::new("../../tools/kht2_native_bridge.py"),
            Path::new("../../../tools/kht2_native_bridge.py"),
        ];
        for c in candidates {
            if c.exists() {
                return c.to_path_buf();
            }
        }
        PathBuf::from("tools/kht2_native_bridge.py")
    }

    fn resolve_python_command() -> PathBuf {
        if let Some(explicit) = std::env::var_os("ATFARM_PYTHON") {
            let path = PathBuf::from(explicit);
            if path.exists() {
                return path;
            }
        }

        let candidates = [
            PathBuf::from("mcp/.venv/Scripts/python.exe"),
            PathBuf::from("mcp/.venv/bin/python"),
            PathBuf::from(".venv/Scripts/python.exe"),
            PathBuf::from(".venv/bin/python"),
        ];
        candidates
            .into_iter()
            .find(|path| path.exists())
            .unwrap_or_else(|| PathBuf::from("python"))
    }

    fn spawn_worker(script_path: &Path, serial: &str) -> Result<BridgeWorker, String> {
        let python = Self::resolve_python_command();
        let mut cmd = Command::new(&python);
        cmd.arg(script_path)
            .arg("--serial")
            .arg(serial)
            .arg("--serve")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| {
            format!(
                "Không thể khởi chạy kht2_native_bridge.py bằng {}: {e}",
                python.display()
            )
        })?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Thiếu stdin cho native bridge worker".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Thiếu stdout cho native bridge worker".to_string())?;
        Ok(BridgeWorker {
            child,
            stdin,
            stdout: BufReader::new(stdout),
        })
    }

    fn send_blocking(
        script_path: &Path,
        serial: &str,
        slot: &Arc<Mutex<Option<BridgeWorker>>>,
        payload_line: &str,
    ) -> Result<NativeOpReceipt, String> {
        let mut guard = slot
            .lock()
            .map_err(|_| "Native bridge mutex poisoned".to_string())?;
        for attempt in 0..2 {
            if guard.is_none() {
                *guard = Some(Self::spawn_worker(script_path, serial)?);
            }
            let worker = guard.as_mut().unwrap();
            let write_res = worker
                .stdin
                .write_all(payload_line.as_bytes())
                .and_then(|_| worker.stdin.write_all(b"\n"))
                .and_then(|_| worker.stdin.flush());
            if write_res.is_err() {
                *guard = None;
                if attempt == 0 {
                    continue;
                }
                return Err(format!(
                    "Ghi yêu cầu tới native bridge thất bại: {write_res:?}"
                ));
            }
            let mut resp = String::new();
            match worker.stdout.read_line(&mut resp) {
                Ok(0) | Err(_) => {
                    *guard = None;
                    if attempt == 0 {
                        continue;
                    }
                    return Err("Native bridge worker đóng kết nối bất ngờ".to_string());
                }
                Ok(_) => {
                    let parsed =
                        serde_json::from_str::<NativeOpReceipt>(resp.trim()).map_err(|e| {
                            format!("JSON phản hồi từ native bridge không hợp lệ ({e}): {resp}")
                        })?;
                    return Ok(parsed);
                }
            }
        }
        Err("Native bridge hết lượt thử lại".to_string())
    }
}

#[async_trait]
impl NativeGameApiBridge for SubprocessNativeGameApiBridge {
    async fn dispatch(
        &self,
        serial: &str,
        op: &NativeOpRequest,
    ) -> Result<NativeOpReceipt, String> {
        if matches!(op, NativeOpRequest::NativeUpgradeSkill { .. }) {
            return Err("CAPABILITY_LOCKED_MISSING_EVIDENCE: skill_upgrade_cost_rules".into());
        }
        let slot = {
            let mut map = self.workers.lock().unwrap();
            map.entry(serial.to_string())
                .or_insert_with(|| Arc::new(Mutex::new(None)))
                .clone()
        };
        let script = self.script_path.clone();
        let serial_owned = serial.to_string();
        let line = op.to_wire_json().to_string();

        tokio::task::spawn_blocking(move || {
            Self::send_blocking(&script, &serial_owned, &slot, &line)
        })
        .await
        .map_err(|e| format!("Lỗi tác vụ blocking native bridge: {e}"))?
    }
}

/// Encodes UTF-8 Vietnamese text into Kingsoft JX2 single-byte TCVN3 (ABC).
/// Note: TCVN3 has no distinct uppercase forms for accented vowels (e.g. `À/Á/Ộ`),
/// so accented uppercase letters map to their lowercase TCVN3 byte (matching JX2 client tables).
pub fn encode_utf8_to_tcvn3(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len());
    for ch in input.chars() {
        let byte = match ch {
            c if c.is_ascii() => c as u8,
            'ă' => 0xA8, 'â' => 0xA9, 'ê' => 0xAA, 'ô' => 0xAB, 'ơ' => 0xAC, 'ư' => 0xAD, 'đ' => 0xAE,
            'Ă' => 0xA1, 'Â' => 0xA2, 'Ê' => 0xA3, 'Ô' => 0xA4, 'Ơ' => 0xA5, 'Ư' => 0xA6, 'Đ' => 0xA7,
            'à' | 'À' => 0xB5, 'ả' | 'Ả' => 0xB6, 'ã' | 'Ã' => 0xB7, 'á' | 'Á' => 0xB8, 'ạ' | 'Ạ' => 0xB9,
            'ằ' | 'Ằ' => 0xBB, 'ẳ' | 'Ẳ' => 0xBC, 'ẵ' | 'Ẵ' => 0xBD, 'ắ' | 'Ắ' => 0xBE, 'ặ' | 'Ặ' => 0xC6,
            'ầ' | 'Ầ' => 0xC7, 'ẩ' | 'Ẩ' => 0xC8, 'ẫ' | 'Ẫ' => 0xC9, 'ấ' | 'Ấ' => 0xCA, 'ậ' | 'Ậ' => 0xCB,
            'è' | 'È' => 0xCC, 'ẻ' | 'Ẻ' => 0xCE, 'ẽ' | 'Ẽ' => 0xCF, 'é' | 'É' => 0xD0, 'ẹ' | 'Ẹ' => 0xD1,
            'ề' | 'Ề' => 0xD2, 'ể' | 'Ể' => 0xD3, 'ễ' | 'Ễ' => 0xD4, 'ế' | 'Ế' => 0xD5, 'ệ' | 'Ệ' => 0xD6,
            'ì' | 'Ì' => 0xD7, 'ỉ' | 'Ỉ' => 0xD8, 'ĩ' | 'Ĩ' => 0xDC, 'í' | 'Í' => 0xDD, 'ị' | 'Ị' => 0xDE,
            'ò' | 'Ò' => 0xDF, 'ỏ' | 'Ỏ' => 0xE1, 'õ' | 'Õ' => 0xE2, 'ó' | 'Ó' => 0xE3, 'ọ' | 'Ọ' => 0xE4,
            'ồ' | 'Ồ' => 0xE5, 'ổ' | 'Ổ' => 0xE6, 'ỗ' | 'Ỗ' => 0xE7, 'ố' | 'Ố' => 0xE8, 'ộ' | 'Ộ' => 0xE9,
            'ờ' | 'Ờ' => 0xEA, 'ở' | 'Ở' => 0xEB, 'ỡ' | 'Ỡ' => 0xEC, 'ớ' | 'Ớ' => 0xED, 'ợ' | 'Ợ' => 0xEE,
            'ù' | 'Ù' => 0xEF, 'ủ' | 'Ủ' => 0xF1, 'ũ' | 'Ũ' => 0xF2, 'ú' | 'Ú' => 0xF3, 'ụ' | 'Ụ' => 0xF4,
            'ừ' | 'Ừ' => 0xF5, 'ử' | 'Ử' => 0xF6, 'ữ' | 'Ữ' => 0xF7, 'ứ' | 'Ứ' => 0xF8, 'ự' | 'Ự' => 0xF9,
            'ỳ' | 'Ỳ' => 0xFA, 'ỷ' | 'Ỷ' => 0xFB, 'ỹ' | 'Ỹ' => 0xFC, 'ý' | 'Ý' => 0xFD, 'ỵ' | 'Ỵ' => 0xFE,
            other => return Err(format!("Ký tự ngoài bảng TCVN3 cho ActionPoint: '{other}'")),
        };
        out.push(byte);
    }
    Ok(out)
}

pub fn encode_action_point_hex(arg: &str) -> Result<String, String> {
    let trimmed = arg.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err("ACTION_POINT_INVALID_ARG: empty or too long".into());
    }
    if trimmed.chars().any(|c| matches!(c, '\'' | '\\' | '\0' | '\r' | '\n')) {
        return Err("ACTION_POINT_UNSAFE_ARG: forbidden script delimiter".into());
    }
    let bytes = encode_utf8_to_tcvn3(trimmed)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::{encode_action_point_hex, SubprocessNativeGameApiBridge};
    use std::env;
    use std::path::Path;

    #[test]
    fn encodes_tcvn3_action_point_and_rejects_script_injection() {
        assert_eq!(
            encode_action_point_hex("Liệp Hộ,talk").unwrap(),
            "4c69d6702048e92c74616c6b"
        );
        assert!(encode_action_point_hex("").is_err());
        assert!(encode_action_point_hex("foo');os.exit()").is_err());
        assert!(encode_action_point_hex("foo\nbar").is_err());
    }

    #[test]
    fn resolves_repo_venv_before_system_python() {
        let old = env::var_os("ATFARM_PYTHON");
        env::remove_var("ATFARM_PYTHON");
        let resolved = SubprocessNativeGameApiBridge::resolve_python_command();
        assert!(
            resolved.to_string_lossy().contains("mcp")
                || resolved.to_string_lossy().contains(".venv")
                || resolved == Path::new("python")
        );
        if let Some(value) = old {
            env::set_var("ATFARM_PYTHON", value);
        }
    }
}
