//! ============================================================================
//! MODULE NHIỆM VỤ : game_api/mod.rs
//! FILE            : crates/task-engine/src/game_api/mod.rs
//! MỐC CẤP ĐỘ      : Theo catalog và cấu hình từng hồ sơ
//! MISSION IDS     : Theo dữ liệu catalog, không vá riêng một nhiệm vụ
//! RAM ANCHORS     : WorldSnapshot, KTask, typed native requests
//! ĐIỀU KIỆN VÀO   : Snapshot đúng SHA/PID/map; capability đã xác minh
//! ĐIỀU KIỆN XONG  : Hậu điều kiện RAM của primitive/goal
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-09] B8: hợp nhất vòng tick, giữ fail-closed và đường dẫn tương thích.
//!
//! ============================================================================

pub mod nav;
pub mod combat;
pub mod dialog;
pub mod loot;
pub mod item_acquisition;
pub use crate::missions::kht2::common::native_bridge::{NativeGameApiBridge, NativeOpRequest};

/// Final shared precondition for every world action, including direct driver users.
pub fn validate_world_action(
    snapshot: &atfarm_contracts::WorldSnapshot,
    action: &atfarm_contracts::QuestAction,
) -> Result<(), String> {
    use atfarm_contracts::QuestAction;
    crate::data_kb::events::validate_navigation_action(snapshot, action)?;
    if crate::data_kb::events::is_pk_event_gate(snapshot)
        && matches!(action, QuestAction::SelectDialogOption { .. })
    {
        return Err("BLOCKED_BY_EVENT: event faction selection is forbidden".into());
    }
    if matches!(action, QuestAction::SetPkMode { mode }
        if *mode != atfarm_contracts::PkMode::LuyenCong)
    {
        return Err("TRAINING_MODE_ONLY: changing to another PK mode is forbidden".into());
    }
    if matches!(action, QuestAction::NativeSelectNpc { .. }
        | QuestAction::NativeBasicAttack | QuestAction::NativeAttackBurst { .. })
        && snapshot.pk_mode != Some(atfarm_contracts::PkMode::LuyenCong)
    {
        return Err("TRAINING_MODE_REQUIRED: verify Luyen cong before combat".into());
    }
    if matches!(action, QuestAction::NativeSelectNpc { .. }
        | QuestAction::NativeBasicAttack | QuestAction::NativeAttackBurst { .. })
        && (snapshot.map_id.is_none_or(|id| crate::data_kb::events::blocked_maps(snapshot).contains(&id))
            || snapshot.quest_safety.as_ref().is_some_and(|s|
                s.state != "READY" || s.mode_conflict)
            || snapshot.objective_progress.iter().any(|o|
                o.status == atfarm_contracts::quest_safety::ObjectiveProgressStatus::Conflict))
    {
        return Err("BLOCKED_BY_EVENT: event clearance and training ACK required".into());
    }
    if matches!(action, QuestAction::SetPkMode { .. })
        && snapshot.quest_safety.as_ref().is_some_and(|s| s.state != "READY"
            && s.state != "WAITING_TRAINING_ACK")
    {
        return Err("TRAINING_MODE_COOLDOWN: safe-map ACK and 180 seconds required".into());
    }
    match action {
        QuestAction::NativeNavigateToMps { map_id, x_mps, y_mps } =>
            nav::validate_engine_destination(snapshot, *map_id,
                atfarm_contracts::MpsCoord { x: *x_mps, y: *y_mps }),
        QuestAction::TapCombatTarget { .. } | QuestAction::NativeInteractNearest
        | QuestAction::NudgeMove { .. } =>
            Err("WORLD_NATIVE_ONLY: exact typed native action required".into()),
        QuestAction::NativeInteractNpc { npc_id, npc_index, template_key } =>
            dialog::validate_npc(snapshot, *npc_id, *npc_index, *template_key),
        QuestAction::NativeSelectNpc { npc_id, npc_index } =>
            crate::data_kb::objectives::validate_quest_target(snapshot, *npc_id, Some(*npc_index))
                .and_then(|()| combat::validate_target(snapshot, *npc_id, Some(*npc_index))),
        QuestAction::NativeBasicAttack | QuestAction::NativeAttackBurst { .. } => {
            let id = crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(snapshot)
                .or(snapshot.locked_target_npc_id)
                .or_else(|| snapshot.client_context_target.as_ref().map(|t| t.dw_id))
                .ok_or("COMBAT_TARGET_UNKNOWN: exact target missing")?;
            crate::data_kb::objectives::validate_quest_target(snapshot, id, None)
                .and_then(|()| combat::validate_target(snapshot, id, None))
        },
        QuestAction::NativePickupObj { obj_id, obj_index }
        | QuestAction::NativePickupBurst { obj_id, obj_index, .. } =>
            crate::data_kb::objectives::validate_quest_pickup(snapshot, *obj_id, *obj_index),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod training_mode_tests {
    use super::*;
    use atfarm_contracts::{PkMode, QuestAction};

    #[test]
    fn combat_and_mode_changes_preserve_training_only_policy() {
        let mut snapshot = crate::test_support::snapshot(742, 0x100000, true, 10_000);
        for mode in [PkMode::Peace, PkMode::Fight, PkMode::Slaughter] {
            assert!(validate_world_action(&snapshot, &QuestAction::SetPkMode { mode }).is_err());
        }
        assert!(validate_world_action(&snapshot,
            &QuestAction::SetPkMode { mode: PkMode::LuyenCong }).is_ok());
        for mode in [None, Some(PkMode::Fight), Some(PkMode::Slaughter)] {
            snapshot.pk_mode = mode;
            assert!(validate_world_action(&snapshot, &QuestAction::NativeBasicAttack)
                .unwrap_err().starts_with("TRAINING_MODE_REQUIRED"));
        }
    }
}
