//! ============================================================================
//! MODULE NHIỆM VỤ : game_api/nav.rs
//! FILE            : crates/task-engine/src/game_api/nav.rs
//! MỐC CẤP ĐỘ      : Theo catalog và cấu hình từng hồ sơ
//! MISSION IDS     : Theo dữ liệu catalog, không vá riêng một nhiệm vụ
//! RAM ANCHORS     : WorldSnapshot, KTask, typed native requests
//! ĐIỀU KIỆN VÀO   : Snapshot đúng SHA/PID/map; capability đã xác minh
//! ĐIỀU KIỆN XONG  : Hậu điều kiện RAM của primitive/goal
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-09] B8: hợp nhất vòng tick, giữ fail-closed và đường dẫn tương thích.
//!
//! ============================================================================

pub use crate::missions::kht2::common::world_navigator::{
    navigate_to_npc_with_util as move_to, plan_walk_step,
    reset_exact_npc_retry_session, reset_terrain_navigation_session, NavOutcome,
};
pub(crate) use crate::missions::kht2::common::world_navigator::plan_portal_walk_mps as cross_portal;

/// CommonHandler.GameMoveTo root.64 floors both axes to the engine's 32 MPS grid.
pub fn engine_endpoint(point: atfarm_contracts::MpsCoord) -> atfarm_contracts::MpsCoord {
    atfarm_contracts::MpsCoord { x: point.x.div_euclid(32)*32, y: point.y.div_euclid(32)*32 }
}

/// PathFinder owns intervening cells; a straight segment is not its route.
pub fn validate_engine_destination(
    snapshot: &atfarm_contracts::WorldSnapshot,
    map_id: u32,
    target: atfarm_contracts::MpsCoord,
) -> Result<(), String> {
    use atfarm_contracts::{CellWalkability, ScreenState};
    if !snapshot.sha256_verified || !snapshot.integrity_ok
        || snapshot.screen != ScreenState::InGame || snapshot.map_id != Some(map_id)
        || snapshot.position_mps.is_none() || snapshot.is_dead
    {
        return Err("NAV_SESSION_UNKNOWN: pinned live map and position required".into());
    }
    if target.x < 0 || target.y < 0 || target.x > 16_777_216 || target.y > 16_777_216 {
        return Err("NAV_DESTINATION_INVALID: MPS outside supported domain".into());
    }
    if snapshot.terrain.as_ref().filter(|t| t.map_id == map_id && t.consistent)
        .is_some_and(|t| matches!(crate::core::terrain::is_walkable_cell(t, engine_endpoint(target)),
            CellWalkability::StaticBlocked { .. }))
    {
        return Err("NAV_DESTINATION_BLOCKED: loaded endpoint is obstructed".into());
    }
    Ok(())
}

#[cfg(test)]
mod destination_tests {
    use crate::{missions::kht2::common::world_navigator as nav, plugins::StepPlan};
    use atfarm_contracts::{MpsCoord, QuestAction, ScreenState};

    #[test]
    fn client_destination_survives_motion_without_reissuing_or_replanning() {
        let mut s = crate::test_support::snapshot(91001, 4096, true, 10_000);
        s.device_id = "engine-progress".into();
        s.screen = ScreenState::InGame;
        s.map_id = Some(200);
        s.position_mps = Some(MpsCoord { x: 40000, y: 90000 });
        s.terrain = None;
        let target = MpsCoord { x: 50000, y: 100000 };
        let StepPlan::Execute(action) = nav::plan_walk_mps(&s, target) else { panic!("destination"); };
        assert!(matches!(action, QuestAction::NativeNavigateToMps { map_id: 200, .. }));
        assert_eq!(nav::prepare_terrain_walk(&s, action.clone()), action);
        nav::observe_walk_dispatch(&s, &action);
        for i in 1..=20 {
            s.captured_at_ms += 2000;
            s.position_mps = Some(MpsCoord { x: 40000 + 200*i, y: 90000 + 200*i });
            s.is_moving = true;
            assert!(matches!(nav::plan_walk_mps(&s, target), StepPlan::WaitObserving { .. }));
        }
        assert_eq!(nav::navigation_telemetry(&s).unwrap().path_plans, 1);
        s.position_mps = Some(crate::game_api::nav::engine_endpoint(target));
        assert!(matches!(nav::plan_walk_mps(&s, target), StepPlan::Completed));
        nav::reset_terrain_navigation_session(&s.device_id);
    }

    #[test]
    fn client_destination_retries_only_after_stall_and_has_total_deadline() {
        let mut s = crate::test_support::snapshot(91002, 4096, true, 10_000);
        s.device_id = "engine-stall".into();
        s.screen = ScreenState::InGame;
        s.map_id = Some(200);
        s.position_mps = Some(MpsCoord { x: 40000, y: 90000 });
        s.terrain = None;
        let target = MpsCoord { x: 50000, y: 100000 };
        for _ in 0..3 {
            let StepPlan::Execute(action) = nav::plan_walk_mps(&s, target) else { panic!("dispatch"); };
            nav::observe_walk_dispatch(&s, &action);
            s.captured_at_ms += 4799;
            assert!(matches!(nav::plan_walk_mps(&s, target), StepPlan::WaitObserving { .. }));
            s.captured_at_ms += 1;
        }
        assert!(matches!(nav::plan_walk_mps(&s, target),
            StepPlan::EscalateUnknown { reason_code, .. } if reason_code == "NAVIGATION_STUCK"));
        s.captured_at_ms = 130_000;
        assert!(matches!(nav::plan_walk_mps(&s, target),
            StepPlan::EscalateUnknown { reason_code, .. } if reason_code == "NAVIGATION_TIMEOUT"));
        assert!(super::validate_engine_destination(&s, 205, target).is_err());
        s.sha256_verified = false;
        assert!(super::validate_engine_destination(&s, 200, target).is_err());
        nav::reset_terrain_navigation_session(&s.device_id);
    }
}
