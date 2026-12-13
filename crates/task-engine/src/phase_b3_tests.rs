//! Synthetic offline B2 replay. Never launches ADB, the game, or image capture.
use crate::action_driver::{AdbActionDriver, DeviceActionDriver, MockActionDriver};
use crate::core::arbitrator::{snapshot_tier, Tier};
use crate::missions::kht2::common::{
    combat_and_loot::{plan_combat_progress_with_tracker, CombatTracker},
    native_bridge::{verify_native_op_effect, MockNativeGameApiBridge, NativeOpRequest},
    plugin_bootstrap::PluginBootstrapState,
};
use crate::plugins::StepPlan;
use atfarm_contracts::*;
use std::sync::Arc;

fn b2_world() -> WorldSnapshot {
    let mut s = WorldSnapshot::empty(153_001, 0x1000, true, 100_000);
    s.device_id = format!("offline-b3-{}",std::thread::current().name().unwrap_or("fixture"));
    s.screen = ScreenState::InGame;
    s.integrity_ok = true;
    s.entities_read_ok = Some(true);
    s.map_id = Some(327);
    s.pos_x = Some(168);
    s.pos_y = Some(175);
    s.position_mps = Some(MpsCoord { x: 43010, y: 90111 });
    s.hp = Some(100);
    s.hp_max = Some(100);
    s.mp = Some(100);
    s.mp_max = Some(100);
    s.right_skill_id = Some(147);
    s.skill_wheel_open = Some(true);
    s.pk_mode = Some(PkMode::LuyenCong);
    s.target_monster_name = Some("Thiếu nữ Ô Mông Bộ".into());
    s.client_context_target = Some(ClientContextTarget {
        dw_id: 0, npc_index: 0, server_ack_verified: false,
    });
    s.nearby_monsters.push(MonsterSnapshot {
        npc_id: 15908, npc_index: 127, kind: 0, raw_kind: 8,
        template_key: Some(2558637029), name: "Thiếu nữ Ô Mông Bộ".into(),
        map_id: 327, pos_x: 168, pos_y: 176, hp: 100, hp_max: 100,
    });
    s.active_missions.push(ActiveMission {
        mission_id: 1607, step_id: None, progress_current: 23,
        progress_target: 30, hyperlink_payload: None,
    });
    let mut regions = Vec::new();
    for rx in 83..=85 {
        for ry in 86..=88 {
            regions.push(TerrainRegion {
                rx, ry, region_ptr: 0x400000, origin_mps: MpsCoord { x: rx*512, y: ry*1024 },
                provenance: TerrainProvenance::RamLive, words: vec![0; 512],
                occupancy_first: Some(vec![0; 512]), occupancy_second: Some(vec![0; 512]),
            });
        }
    }
    s.terrain = Some(TerrainSnapshot {
        map_id: 327, center_rx: 84, center_ry: 87, consistent: true, regions,
    });
    s
}

fn plan(s: &WorldSnapshot, tracker: &mut CombatTracker) -> StepPlan {
    let step = plan_combat_progress_with_tracker(s, &InstanceUtilityConfig::default(),
        &s.active_missions[0], "B3 offline", tracker);
    // Mirror production ownership: combat actions end navigation before recovery.
    match step {
        StepPlan::Execute(action) => StepPlan::Execute(crate::engine_hook::prepare_planned_action(s,action)),
        other => other,
    }
}

#[tokio::test]
async fn u153_exact_b2_target_native_dispatch_and_terrain_failures_are_distinct() {
    let mut s = b2_world();
    let bridge = Arc::new(MockNativeGameApiBridge::new());
    // Any accidental HUD tap fails: this executable deliberately does not exist.
    let driver = AdbActionDriver::new("offline-no-adb-executable").with_native_bridge(bridge.clone());
    let mut tracker = CombatTracker::new();
    let StepPlan::Execute(select) = plan(&s, &mut tracker) else { panic!("expected selection") };
    assert_eq!(select, QuestAction::NativeSelectNpc { npc_id: 15908, npc_index: 127 });
    let select_op = NativeOpRequest::combat_action(&select).unwrap();
    assert_eq!(select_op.expected_uoper(), 0);
    assert_eq!(select_op.to_wire_json(),
        serde_json::json!({"op":"select_npc","npc_id":15908,"npc_index":127}));
    let mut audit = game_state::QuestExecutionAudit::default();
    let result = driver.execute_checked_action("offline", &s, &select).await;
    crate::execution_audit::observe_dispatch(&mut audit, &s, &select, result.is_ok());
    result.unwrap();
    assert!(!verify_native_op_effect(&s, &s, &select_op));
    s.client_context_target = Some(ClientContextTarget {
        dw_id: 15908, npc_index: 127, server_ack_verified: false,
    });
    assert!(verify_native_op_effect(&s, &s, &select_op));
    s.locked_target_npc_id = tracker.locked_target_id();
    s.captured_at_ms += 200;
    let StepPlan::Execute(attack) = plan(&s, &mut tracker) else { panic!("expected attack") };
    assert!(matches!(attack, QuestAction::NativeAttackBurst { repeats: 3, .. }));
    let result = driver.execute_checked_action("offline", &s, &attack).await;
    crate::execution_audit::observe_dispatch(&mut audit, &s, &attack, result.is_ok());
    result.unwrap();
    driver.execute_checked_action("offline", &s, &QuestAction::NativeBasicAttack).await.unwrap();
    let attack_op = NativeOpRequest::combat_action(&attack).unwrap();
    assert!(!verify_native_op_effect(&s, &s, &attack_op));
    let mut after = s.clone();
    after.nearby_monsters[0].hp = 70;
    assert!(verify_native_op_effect(&s, &after, &attack_op));
    assert_eq!(audit.action_failures, 0);
    assert_eq!(audit.combat_actions_dispatched, 1);
    assert_eq!(bridge.recorded_calls().len(), 3);
    assert!(matches!(bridge.recorded_calls()[0].1, NativeOpRequest::NativeBoundCombat { npc_id:15908, cast:false, .. }));
    assert!(matches!(bridge.recorded_calls()[1].1, NativeOpRequest::NativeBoundCombat { npc_id:15908, cast:true, .. }));
    let mut receipt = crate::missions::kht2::common::native_bridge::NativeOpReceipt {
        ok: true, dispatched_on_main_thread: true, uoper: 0, detail: String::new(),
    };
    assert!(select_op.accepts_combat_receipt(&receipt));
    receipt.dispatched_on_main_thread = false;
    assert!(!select_op.accepts_combat_receipt(&receipt));
    receipt.dispatched_on_main_thread = true;
    receipt.uoper = 0x02;
    assert!(!select_op.accepts_combat_receipt(&receipt));
    assert!(attack_op.accepts_combat_receipt(&receipt));
    receipt.ok = false;
    assert!(!attack_op.accepts_combat_receipt(&receipt));
    assert!(driver.execute_checked_action("offline", &s,
        &QuestAction::NativeSelectNpc { npc_id: 15908, npc_index: 15908 }).await.is_err());
    let mut invalid = s.clone();
    invalid.nearby_monsters[0].kind = 6;
    assert!(driver.execute_checked_action("offline", &invalid, &select).await.is_err());
    invalid = s.clone();
    invalid.skill_wheel_open = Some(false);
    assert!(driver.execute_checked_action("offline", &invalid, &attack).await.is_err());
    assert_eq!(bridge.recorded_calls().len(), 3, "blocked intents must never reach the bridge");

    // The B2 total is accumulated terrain rejections (77+73+76+55), not select failures.
    let mock = MockActionDriver::new();
    let mut route = b2_world();
    route.map_id = Some(305);
    route.terrain.as_mut().unwrap().map_id = 305;
    for region in &mut route.terrain.as_mut().unwrap().regions { region.words.fill(1); }
    let walk = QuestAction::NativeWalkTo { x_map: 169, y_map: 175 };
    let mut old_audit = game_state::QuestExecutionAudit::default();
    let mut fixed_audit = game_state::QuestExecutionAudit::default();
    for _ in 0..281 {
        let result = mock.execute_checked_action("offline", &route, &walk).await;
        assert!(result.as_ref().unwrap_err().contains("TERRAIN_BLOCKED_OR_UNKNOWN"));
        crate::execution_audit::observe_dispatch(&mut old_audit, &route, &walk, result.is_ok());
        let checked = crate::engine_hook::prepare_planned_action(&route, walk.clone());
        assert!(matches!(checked, QuestAction::ObserveOnly { .. }));
        let result = mock.execute_checked_action("offline", &route, &checked).await;
        crate::execution_audit::observe_dispatch(&mut fixed_audit, &route, &checked, result.is_ok());
    }
    crate::execution_audit::observe_dispatch(&mut old_audit, &s, &select, true);
    assert_eq!(old_audit.action_failures, 281);
    assert_eq!(old_audit.last_action.as_deref(), Some("select_target"),
        "last_action records the last successful dispatch, not the failing action");
    assert_eq!(fixed_audit.action_failures, 0);
    assert!(mock.recorded_actions().iter().all(|(_, act)| matches!(act, QuestAction::ObserveOnly { .. })));
}

#[test]
fn u154_tier_one_restores_wheel_without_consuming_combat_recovery_or_rebinding() {
    let mut s = b2_world();
    let mut tracker = CombatTracker::new();
    assert!(matches!(plan(&s, &mut tracker), StepPlan::Execute(QuestAction::NativeSelectNpc { .. })));
    s.locked_target_npc_id = tracker.locked_target_id();
    // HUD downtime must never release a target or consume a no-damage observation.
    for _ in 0..2 {
        s.captured_at_ms += 200;
        assert!(matches!(plan(&s, &mut tracker), StepPlan::Execute(QuestAction::NativeAttackBurst { .. })));
    }
    s.captured_at_ms += 200;
    let _ = plan(&s, &mut tracker);
    s.skill_wheel_open = Some(false);
    let mut guards = crate::guards::GuardPipeline::new();
    assert_eq!(snapshot_tier(&s), Tier::SessionRecovery);
    let restore = guards.evaluate(&s, &InstanceUtilityConfig::default(), Some("nv-sumon"), s.captured_at_ms).unwrap();
    assert_eq!(restore.kind, GuardKind::G0OverlayDismissal);
    assert_eq!(restore.action, Some(QuestAction::ToggleSkillWheel));
    // No rapid toggling on the same/stale RAM frame.
    assert!(guards.evaluate(&s, &InstanceUtilityConfig::default(), Some("nv-sumon"), s.captured_at_ms+100).unwrap().action.is_none());
    for _ in 0..6 {
        s.captured_at_ms += 20_000;
        assert_eq!(plan(&s, &mut tracker), StepPlan::Execute(QuestAction::ToggleSkillWheel));
        assert_eq!(tracker.locked_target_id(), Some(15908));
    }
    s.skill_wheel_open = Some(true);
    assert_eq!(snapshot_tier(&s), Tier::FinishLockedTarget);
    assert!(matches!(plan(&s, &mut tracker), StepPlan::Execute(QuestAction::NativeAttackBurst { .. })));
    s.captured_at_ms += 20_000;
    assert!(matches!(plan(&s, &mut tracker), StepPlan::Execute(QuestAction::NativeWalkTo { .. }
        | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })));
    assert_eq!(tracker.locked_target_id(),None);
    assert!(tracker.is_blacklisted(15908,s.captured_at_ms));

    let mut bootstrap = PluginBootstrapState::new();
    s.learned_skills.push(LearnedSkillSnapshot { skill_id:147, level:1 });
    assert!(bootstrap.plan_bootstrap(&s, &InstanceUtilityConfig::default()).is_none());
    assert!(bootstrap.is_bootstrapped(&s));
    s.skill_wheel_open = Some(false);
    assert_eq!(bootstrap.plan_bootstrap(&s, &InstanceUtilityConfig::default()),
        Some(StepPlan::Execute(QuestAction::ToggleSkillWheel)));
    s.skill_wheel_open = Some(true);
    s.right_skill_id = None;
    assert!(bootstrap.plan_bootstrap(&s, &InstanceUtilityConfig::default()).is_none());
    s.skill_wheel_open = Some(false);
    s.active_dialog_id = Some(999999);
    assert!(crate::core::arbitrator::combat_ui_restore_action(&s).is_none());
    s.active_dialog_id = None;
    // A persistent unresponsive HUD gets its own bounded incident, never a combat timeout.
    let mut stuck_ui = crate::guards::GuardPipeline::new();
    for i in 0..3 {
        let now = s.captured_at_ms+i*1_200;
        assert_eq!(stuck_ui.evaluate(&s, &InstanceUtilityConfig::default(), Some("nv-sumon"), now).unwrap().action,
            Some(QuestAction::ToggleSkillWheel));
    }
    let trigger = stuck_ui.evaluate(&s, &InstanceUtilityConfig::default(), Some("nv-sumon"), s.captured_at_ms+3_600).unwrap();
    assert!(trigger.action.is_none());
    assert_eq!(stuck_ui.take_pending_incident().unwrap().0, "COMBAT_UI_RESTORE_NO_PROGRESS");
}

#[test]
fn u155_attention_status_is_single_per_device_and_duplicate_events_are_suppressed() {
    let hub = crate::engine_hook::TaskStatusHub::new();
    let mut events = hub.subscribe();
    let detail = "Mục tiêu #15908 còn sống, 2 lần phục hồi không có sát thương xác nhận";
    for _ in 0..2 {
        hub.set_status("ld-1", "nv-sumon", TaskRuntimeStatus::NeedsAttention, Some(detail.into()));
    }
    assert_eq!(events.try_recv().unwrap().detail.as_deref(), Some(detail));
    assert!(events.try_recv().is_err());
    let statuses = hub.get_device_statuses("ld-1");
    assert_eq!(statuses.len(), 1);
    assert_eq!(statuses[0].detail.as_deref(), Some(detail));
    assert!(hub.get_device_statuses("ld-0").is_empty());
}

#[tokio::test]
async fn u159_production_forensic_driver_never_launches_device_capture() {
    let driver = AdbActionDriver::new("offline-no-adb-executable");
    assert_eq!(driver.capture_forensic_screenshot("offline").await.unwrap(), None);
}

