use super::{arbitrator::*, capabilities::*, repair_quote::*, terrain::*};
use atfarm_contracts::*;

#[test]
fn u145_repair_price_quote_matches_native_formula_and_overflow_safe() {
    let mut item = RepairItemFacts { max_dur: 100, cur_dur: 50, base_price: 123,
        factor: 0, genre: 0, detail: 1, children_absent_verified: true };
    assert_eq!(quote(&item), Ok(61));
    item.factor = 30;
    assert_eq!(quote(&item), Ok(91));
    item.cur_dur = 0;
    assert_eq!(quote(&item), Ok(368));
    for detail in [108, 109, 110, 111, 119, 120, 121, 190] {
        item.detail = detail;
        assert_eq!(quote(&item), Ok(10_000_000));
    }
    for detail in [107, 112] { item.detail = detail; assert_eq!(quote(&item), Ok(0)); }
    item.detail = 1; item.max_dur = 0;
    assert_eq!(quote(&item), Err(QuoteError::InvalidDurability));
    item.max_dur = i32::MAX; item.base_price = i32::MAX;
    assert_eq!(quote(&item), Err(QuoteError::Overflow));
    item.genre = 2; assert_eq!(quote(&item), Ok(0));
    item.genre = 0; item.max_dur = 100; item.cur_dur = 99; item.base_price = 0;
    assert_eq!(quote(&item), Ok(1));
    item.children_absent_verified = false;
    assert_eq!(quote(&item), Err(QuoteError::UnknownChildren));
    let mut snapshot = WorldSnapshot::empty(1, 0xA0000000, true, 0);
    snapshot.cash = Some(100_000);
    assert!(!affordable(&snapshot));
    snapshot.bag_items.push(BagItemSnapshot { place: 1, repair: Some(item.clone()), ..Default::default() });
    assert!(!affordable(&snapshot));
    item.children_absent_verified = true;
    snapshot.bag_items[0].repair = Some(item);
    assert!(affordable(&snapshot));
    snapshot.cash = None;
    assert!(!affordable(&snapshot));
}

fn terrain() -> TerrainSnapshot {
    TerrainSnapshot { map_id: 100, center_rx: 0, center_ry: 0, consistent: true,
        regions: vec![TerrainRegion { rx: 0, ry: 0, region_ptr: 0x400000,
            origin_mps: MpsCoord { x: 0, y: 0 }, provenance: TerrainProvenance::RamLive,
            words: vec![0; 512], occupancy_first: Some(vec![0; 512]), occupancy_second: Some(vec![0; 512]) }] }
}

#[test]
fn u146_terrain_grid_triangle_shapes_and_occupancy_lookup() {
    for u in 0..32 {
        for v in 0..32 {
            for (shape, clear) in [(2, u+v >= 33), (3, u < v), (4, u > v), (5, u+v < 32)] {
                assert_eq!(static_type((shape<<4)|7, u, v), Some(if clear { 0 } else { 7 }));
            }
        }
    }
    let negative = MpsCoord { x: -1, y: -513 };
    assert_eq!(negative.map_cell(), MapCellCoord { x_map: 0, y_map: -1 }); // trunc_zero
    assert_eq!(negative.x / 512, 0);
    assert_eq!(negative.y / 1024, 0);
    assert_eq!(indices(MpsCoord { x: 33, y: 65 }, MpsCoord { x: 0, y: 0 }), Some((34, 33, 1, 1)));
    let mut grid = terrain();
    let point = MpsCoord { x: 33, y: 65 };
    assert_eq!(is_walkable_cell(&grid, point), CellWalkability::Clear);
    grid.regions[0].words[34] = 9;
    assert_eq!(is_walkable_cell(&grid, point), CellWalkability::StaticBlocked { raw_type: 9 });
    grid.regions[0].words[34] = 0;
    grid.regions[0].occupancy_second.as_mut().unwrap()[33] = 1;
    assert_eq!(is_walkable_cell(&grid, point), CellWalkability::Occupied { raw_type: 5 });
    grid.regions[0].occupancy_second.as_mut().unwrap()[33] = 0;
    grid.regions[0].occupancy_first.as_mut().unwrap()[33] = 1;
    assert_eq!(is_walkable_cell(&grid, point), CellWalkability::Occupied { raw_type: 4 });
    assert_eq!(is_walkable_cell(&grid, MpsCoord { x: 513, y: 0 }), CellWalkability::Unknown);
    grid.regions[0].occupancy_first = None;
    assert_eq!(is_walkable_cell(&grid, point), CellWalkability::Unknown);
    grid.regions[0].words[34] = 1;
    assert!(!is_segment_clear_terrain(&grid, MpsCoord { x: 0, y: 0 }, point));
}

#[test]
fn u146_loaded_waypoint_routes_around_wall_and_never_dispatches_unknown_goal() {
    let mut grid = terrain();
    let from = MpsCoord { x:0, y:0 };
    assert_eq!(reachable_waypoint(&grid, from, MapCellCoord { x_map:50, y_map:0 }),
        Some(MapCellCoord { x_map:1, y_map:0 }));
    let mut second = grid.regions[0].clone();
    second.rx = 1; second.origin_mps.x = 512;
    grid.regions.push(second);
    for cy in 0..16 { grid.regions[0].words[8*32+cy] = 1; }
    let target = MapCellCoord { x_map:2, y_map:0 };
    assert!(!is_segment_clear_terrain(&grid, from, target.mps().unwrap()));
    let waypoint = reachable_waypoint(&grid, from, target).unwrap();
    assert_ne!(waypoint, target);
    assert_eq!(is_walkable_cell(&grid, waypoint.mps().unwrap()), CellWalkability::Clear);
    assert!(is_segment_clear_terrain(&grid, from, waypoint.mps().unwrap()));
    grid.regions.clear();
    assert!(reachable_waypoint(&grid, from, target).is_none());
}

#[test]
fn u146_legacy_recovery_waypoints_still_require_ram_clearance() {
    use crate::missions::kht2::common::world_navigator::next_walk_action;
    let mut snapshot = WorldSnapshot::empty(146_999, 0xA0000000, true, 1_000);
    snapshot.map_id = Some(100); snapshot.pos_x = Some(0); snapshot.pos_y = Some(0);
    snapshot.position_mps = Some(MpsCoord { x:64, y:0 });
    snapshot.terrain = Some(terrain());
    snapshot.terrain.as_mut().unwrap().regions[0].words[0] = 1;
    for timestamp in [1_000, 2_500, 4_000, 6_000, 9_000, 12_000] {
        snapshot.captured_at_ms = timestamp;
        match next_walk_action(&snapshot, 1, 0) {
            QuestAction::NativeWalkTo { x_map, y_map } => {
                let point = MapCellCoord { x_map, y_map }.mps().unwrap();
                let grid = snapshot.terrain.as_ref().unwrap();
                assert_eq!(is_walkable_cell(grid, point), CellWalkability::Clear);
                assert!(is_segment_clear_terrain(grid, snapshot.position_mps.unwrap(), point));
            }
            QuestAction::ObserveOnly { .. } => {}
            other => panic!("Unverified legacy recovery escaped RAM checks: {other:?}"),
        }
    }
}

#[test]
fn u148_six_tier_arbitrator_and_capability_registry_fail_closed() {
    let mut c = TickCandidates { session_recovery: true, survival: true,
        locked_target_unfinished: true, post_kill_window: true, maintenance: true };
    assert_eq!(arbitrate(c), Tier::SessionRecovery);
    c.session_recovery = false; assert_eq!(arbitrate(c), Tier::Survival);
    c.survival = false; assert_eq!(arbitrate(c), Tier::FinishLockedTarget);
    c.locked_target_unfinished = false; assert_eq!(arbitrate(c), Tier::PostKillLoot);
    c.post_kill_window = false; assert_eq!(arbitrate(c), Tier::Maintenance);
    c.maintenance = false; assert_eq!(arbitrate(c), Tier::ActiveTaskAndParty);
    let registry = CapabilityRegistry::for_binary(PHASE_A_SHA256);
    for name in LOCKED_PHASE_A { assert!(!registry.allows(name), "{name}"); }
    let tasks = atfarm_task_registry::kht2::TaskCatalog::load_default().unwrap();
    let locked: Vec<_> = tasks.tasks.iter().filter(|task| !task.native_plugin).collect();
    assert_eq!(locked.len(), 14);
    for task in locked { assert!(!registry.plugin_allowed(&task.id)); }
    assert!(!registry.allows("unknown"));
    assert!(!CapabilityRegistry::for_binary(&"0".repeat(64)).allows("ram_readers"));
    assert!(registry.allows("exact_npc_interact"));
}

#[test]
fn u151_medicine_shop_npc_behind_counter_approaches_nearest_walkable_and_circuit_breaks() {
    use crate::guards::GuardPipeline;
    use crate::missions::kht2::common::world_navigator::{npc_approach_destination,navigate_to_npc,NavOutcome,reset_exact_npc_retry_session};
    use crate::plugins::StepPlan;
    let (_,route) = crate::missions::kht2::common::world_navigator::WorldCatalogs::global()
        .find_shortest_path_for_player(100,327,Some(16),Some(2)).unwrap();
    assert_eq!((route.route_type.as_str(),route.target_map_id),("faction_envoy",305));
    let mut snapshot = WorldSnapshot::empty(151001,0xA0000000,true,1000);
    snapshot.integrity_ok = true;
    snapshot.device_id = "u151".into();
    snapshot.screen = ScreenState::InGame;
    snapshot.map_id = Some(100);
    snapshot.pos_x = Some(177); snapshot.pos_y = Some(183);
    snapshot.hp = Some(100); snapshot.hp_max = Some(100);
    snapshot.mp = Some(100); snapshot.mp_max = Some(100);
    snapshot.gold = Some(5000); snapshot.bag_used = Some(2);
    snapshot.bag_items = vec![
        BagItemSnapshot { place:2,genre:1,count:5,name:"Kim Sáng Tán".into(),..Default::default() },
        BagItemSnapshot { place:2,genre:1,count:5,name:"Tiểu Hoàn đơn".into(),..Default::default() },
    ];
    let npc = DialogNpcSnapshot { npc_index:99,dw_id:10016,raw_kind:3,runtime_kind:Some(6),template_key:621927010,
        subworld_idx:0,state:0,name:"Chủ Dược điếm".into(),map_id:100,
        pos_x:180,pos_y:183,mps:MpsCoord { x:46080,y:93959 } };
    snapshot.nearby_npcs.push(npc.clone());
    snapshot = crate::test_support::with_clear_terrain(&snapshot);
    let terrain = snapshot.terrain.as_mut().unwrap();
    let region = terrain.regions.iter_mut().find(|r| r.rx == npc.mps.x/512 && r.ry == npc.mps.y/1024).unwrap();
    let (word,_,_,_) = indices(npc.mps,region.origin_mps).unwrap();
    region.words[word] = 1;
    let approach = npc_approach_destination(&snapshot,&npc).unwrap();
    assert!((1..=4).contains(&((approach.x_map-180).pow(2)+(approach.y_map-183).pow(2))));
    assert_eq!(is_walkable_cell(snapshot.terrain.as_ref().unwrap(),approach.mps().unwrap()),CellWalkability::Clear);
    assert!(matches!(navigate_to_npc(&snapshot,100,&npc.name,None),NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeWalkTo { .. }))));
    snapshot.pos_x = Some(approach.x_map); snapshot.pos_y = Some(approach.y_map);
    snapshot.position_mps = approach.mps();
    reset_exact_npc_retry_session("u151");
    let util = InstanceUtilityConfig { auto_buy_hp_potion:true,auto_buy_mp_potion:true,
        buy_dai_hoan_don:true,buy_dai_hoan_don_qty:20,
        auto_equip_buy_weapon:false,auto_equip_best_gear:false,..Default::default() };
    let mut guards = GuardPipeline::new();
    for i in 0..3 {
        snapshot.captured_at_ms = 1000+i*1300;
        let trigger = guards.evaluate(&snapshot,&util,Some("nv-sumon"),snapshot.captured_at_ms).unwrap();
        assert_eq!(trigger.kind,GuardKind::G3AutoBuyPotions);
        assert!(matches!(trigger.action,Some(QuestAction::NativeInteractNpc { npc_index:99,.. })));
    }
    snapshot.captured_at_ms = 4900;
    let breaker = guards.evaluate(&snapshot,&util,Some("nv-sumon"),4900).unwrap();
    assert!(breaker.reason.contains("cooldown 180s"));
    assert_eq!(guards.potion_supply_cooldown_until_ms(),184900);
    assert_eq!(guards.paused_context_depth(),0);
    assert!(guards.take_pending_incident().is_none());
    assert!(guards.evaluate(&snapshot,&util,Some("nv-sumon"),184899).is_none());
    snapshot.captured_at_ms = 184900;
    assert!(matches!(guards.evaluate(&snapshot,&util,Some("nv-sumon"),184900).unwrap().action,
        Some(QuestAction::NativeInteractNpc { .. })));

    reset_exact_npc_retry_session("u151");
    let mut stalled = GuardPipeline::new();
    for now in [1000,1100] {
        snapshot.captured_at_ms = now;
        let _ = stalled.evaluate(&snapshot,&util,Some("nv-sumon"),now);
    }
    snapshot.captured_at_ms = 6100;
    let trigger = stalled.evaluate(&snapshot,&util,Some("nv-sumon"),6100).unwrap();
    assert!(trigger.reason.contains("HP/MP tối thiểu=true"));
    assert!(stalled.evaluate(&snapshot,&util,Some("nv-sumon"),6101).is_none());
    reset_exact_npc_retry_session("u151");
    let mut oscillating = GuardPipeline::new();
    for (now,x) in [(1000,171),(1100,172),(61100,171)] {
        snapshot.captured_at_ms = now;
        snapshot.pos_x = Some(x);
        snapshot.position_mps = MapCellCoord { x_map:x,y_map:183 }.mps();
        let trigger = oscillating.evaluate(&snapshot,&util,Some("nv-sumon"),now).unwrap();
        if now == 61100 { assert!(trigger.reason.contains("quá 60s")); }
    }
}

#[test]
fn u152_native_walk_wire_preserves_checked_mps_endpoint_and_rejects_overflow() {
    use crate::missions::kht2::common::native_bridge::NativeOpRequest;
    for (x_map, y_map) in [(191, 189), (-1, -2), (0, 0)] {
        let point = MapCellCoord { x_map, y_map }.mps().unwrap();
        let wire = NativeOpRequest::NativeWalkTo { x_map, y_map }.to_wire_json();
        assert_eq!(wire["x_mps"], point.x);
        assert_eq!(wire["y_mps"], point.y);
    }
    let wire = NativeOpRequest::NativeWalkTo { x_map: i32::MAX, y_map: 189 }.to_wire_json();
    assert!(wire["x_mps"].is_null());
    assert!(wire["y_mps"].is_null());
}

#[test]
fn u149_exact_dw_id_interact_dispatch_removes_invalid_entry() {
    use crate::missions::kht2::common::native_bridge::*;
    assert_eq!(KNPC_SEND_COMMAND_RVA, 0x00948F20);
    assert_eq!(KNPC_INTERACT_COMMAND, 4);
    let op = NativeOpRequest::NativeInteractNpc { npc_id: 123, npc_index: 6, template_key: 456 };
    assert_eq!(op.to_wire_json(), serde_json::json!({"op":"interact_npc","npc_id":123,"npc_index":6,"template_key":456}));
    let bridge = include_str!("../../../../tools/kht2_native_bridge.py");
    let forbidden = ["0x0087", "7FB0"].concat();
    assert!(!bridge.contains(&forbidden));
    assert!(!include_str!("../../../../profiles/kht2/telemetry.json").contains(&forbidden));
    let before = WorldSnapshot::empty(1, 0xA0000000, true, 0);
    let mut after = before.clone();
    after.client_context_target = Some(ClientContextTarget { dw_id:123, npc_index:6, server_ack_verified:false });
    assert!(!verify_native_op_effect(&before, &after, &op));
    after.ui_shop_open = true;
    assert!(!verify_native_op_effect(&before, &after, &op));
}

#[test]
fn u144_exact_live_npc_resolves_map100_collision_and_missing_target_stays_closed() {
    use crate::missions::kht2::common::world_navigator::{navigate_to_npc, reset_exact_npc_retry_session, NavOutcome};
    use crate::plugins::StepPlan;
    let mut snapshot = WorldSnapshot::empty(144_001, 0xA0000000, true, 100_000);
    snapshot.device_id = "u144".into();
    snapshot.map_id = Some(100);
    snapshot.pos_x = Some(183); snapshot.pos_y = Some(185);
    snapshot.nearby_npcs = vec![
        DialogNpcSnapshot { npc_index:4, dw_id:123, raw_kind:3, runtime_kind:Some(6), template_key:456, subworld_idx:0, state:0,
            name:"Chủ Tiệm Nữ phục".into(), map_id:100, pos_x:183, pos_y:185, mps:MpsCoord {x:183*256,y:185*512} },
        DialogNpcSnapshot { npc_index:5, dw_id:124, raw_kind:3, runtime_kind:Some(6), template_key:457, subworld_idx:0, state:0,
            name:"Sứ giả môn phái".into(), map_id:100, pos_x:183, pos_y:185, mps:MpsCoord {x:183*256,y:185*512} },
    ];
    assert!(matches!(navigate_to_npc(&snapshot, 100, "Sứ giả môn phái", Some((183,185))),
        NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeInteractNpc { npc_index:5, npc_id:124, template_key:457 }))));
    snapshot.ui_shop_open = true;
    assert!(matches!(navigate_to_npc(&snapshot, 100, "Sứ giả môn phái", Some((183,185))),
        NavOutcome::Plan(StepPlan::Execute(QuestAction::TriggerQuestHyperlink { payload, .. })) if payload == "close_shop"));
    snapshot.ui_shop_open = false;
    for _ in 0..2 {
        snapshot.captured_at_ms += 1_300;
        assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
            NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeInteractNpc { npc_id:124, .. }))));
    }
    snapshot.captured_at_ms += 1_300;
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "NAV_EXACT_NPC_RESPONSE_MISSING"));
    snapshot.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 1);
    snapshot.dialog_text = Some("Chủ Tiệm Nữ phục: Mời xem hàng".into());
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::CloseDialog { .. })));
    snapshot.active_dialog_id = None;
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "NAV_EXACT_NPC_RESPONSE_MISSING"));
    snapshot.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 1);
    snapshot.dialog_text = Some("Ngươi muốn đến môn phái nào?".into());
    snapshot.dialog_options = vec!["Về Võ Đang".into()];
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::ArrivedDialogOpen(_)));
    snapshot.active_dialog_id = None;
    snapshot.captured_at_ms += 1_300;
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeInteractNpc { npc_id:124, .. }))));
    let mut other_device = snapshot.clone();
    other_device.device_id = "u144-other".into();
    for _ in 0..3 {
        snapshot.captured_at_ms += 1_300;
        let _ = navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185)));
        other_device.captured_at_ms += 1_300;
        let _ = navigate_to_npc(&other_device,100,"Sứ giả môn phái",Some((183,185)));
    }
    reset_exact_npc_retry_session(&snapshot.device_id);
    snapshot.captured_at_ms += 1_300;
    other_device.captured_at_ms += 1_300;
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::Execute(QuestAction::NativeInteractNpc { npc_id:124, .. }))));
    assert!(matches!(navigate_to_npc(&other_device,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "NAV_EXACT_NPC_RESPONSE_MISSING"));
    snapshot.nearby_npcs.retain(|npc| npc.dw_id == 123);
    assert!(matches!(navigate_to_npc(&snapshot,100,"Sứ giả môn phái",Some((183,185))),
        NavOutcome::Plan(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "NAV_AMBIGUOUS_NPC"));
}

#[test]
fn u148_live_lock_survives_other_damage_and_large_chase_distance() {
    use crate::missions::kht2::common::combat_and_loot::{CombatTracker, plan_combat_progress_with_tracker};
    let mut snapshot = WorldSnapshot::empty(148_002, 0xA0000000, true, 1000);
    snapshot.entities_read_ok = Some(true);
    snapshot.map_id = Some(407); snapshot.pos_x = Some(199); snapshot.pos_y = Some(206);
    snapshot.right_skill_id = Some(147);
    snapshot.target_monster_name = Some("Muỗi độc".into());
    let mob = |id, x| MonsterSnapshot { npc_id:id, npc_index:id as i32, raw_kind:0, kind:0,
        template_key:None, name:"Muỗi độc".into(), map_id:407, pos_x:x, pos_y:206, hp:100, hp_max:100 };
    snapshot.nearby_monsters = vec![mob(1,200), mob(2,201)];
    let mission = ActiveMission { mission_id:1702, step_id:None, progress_current:0, progress_target:30, hyperlink_payload:None };
    let util = InstanceUtilityConfig { auto_bind_basic_skill:false, ..Default::default() };
    let mut tracker = CombatTracker::new();
    let plan = |s: &WorldSnapshot, tracker: &mut CombatTracker|
        plan_combat_progress_with_tracker(&crate::test_support::with_clear_terrain(s), &util, &mission, "U148", tracker);
    assert!(matches!(plan(&snapshot, &mut tracker), crate::plugins::StepPlan::Execute(QuestAction::NativeSelectNpc { npc_id:1, .. })));
    snapshot.captured_at_ms += 500;
    snapshot.nearby_monsters[1].hp = 30;
    snapshot.nearby_monsters[0].pos_x = 222;
    let _ = plan(&snapshot, &mut tracker);
    assert_eq!(tracker.locked_target_id(), Some(1));
    snapshot.locked_target_npc_id = Some(1);
    snapshot.hp = Some(100); snapshot.hp_max = Some(100);
    let mut guards = crate::guards::GuardPipeline::new();
    guards.request_manual_sell();
    assert!(guards.evaluate(&snapshot, &util, Some("nv-sumon"), 1500).is_none());
    tracker.pause_watchdog_for_guard(1000);
    assert_eq!(tracker.locked_target_id(), Some(1));
    snapshot.nearby_monsters.clear();
    for read_ok in [None, Some(false), None, None] {
        snapshot.entities_read_ok = read_ok;
        snapshot.captured_at_ms += 1000;
        assert!(matches!(plan(&snapshot, &mut tracker), crate::plugins::StepPlan::WaitObserving { .. }));
        assert_eq!(tracker.locked_target_id(), Some(1));
    }
    snapshot.entities_read_ok = Some(true);
    for tick in 1..=3 {
        snapshot.captured_at_ms += 1000;
        let _ = plan(&snapshot, &mut tracker);
        assert_eq!(tracker.locked_target_id(), if tick < 3 { Some(1) } else { None });
    }
}

#[tokio::test]
async fn u146_final_dispatch_rejects_unknown_terrain_before_driver() {
    use crate::action_driver::DeviceActionDriver;
    struct Driver(std::sync::atomic::AtomicUsize);
    #[async_trait::async_trait]
    impl DeviceActionDriver for Driver {
        async fn execute_action(&self, _: &str, _: &QuestAction) -> Result<(), String> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(())
        }
    }
    let driver = Driver(std::sync::atomic::AtomicUsize::new(0));
    let mut snapshot = WorldSnapshot::empty(1, 0xA0000000, true, 0);
    snapshot.map_id = Some(100); snapshot.pos_x = Some(0); snapshot.pos_y = Some(0);
    let action = QuestAction::NativeWalkTo { x_map:1, y_map:0 };
    assert!(driver.execute_checked_action("fixture", &snapshot, &action).await.is_err());
    assert_eq!(driver.0.load(std::sync::atomic::Ordering::Relaxed), 0);
    snapshot.terrain = Some(terrain());
    assert!(driver.execute_checked_action("fixture", &snapshot, &action).await.is_err());
    snapshot.position_mps = Some(MpsCoord { x:0, y:0 });
    assert!(driver.execute_checked_action("fixture", &snapshot, &action).await.is_ok());
    snapshot.terrain.as_mut().unwrap().regions[0].words[8*32] = 7;
    assert!(driver.execute_checked_action("fixture", &snapshot, &action).await.is_err());
    assert_eq!(driver.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    snapshot.terrain.as_mut().unwrap().regions[0].words[8*32] = 0;
    snapshot.terrain.as_mut().unwrap().regions[0].words[0] = 1;
    snapshot.position_mps = Some(MpsCoord { x:64, y:0 });
    // Map display still rounds to (0,0), whose MPS origin is blocked. The live start is clear.
    assert!(driver.execute_checked_action("fixture", &snapshot, &action).await.is_ok());
    assert_eq!(driver.0.load(std::sync::atomic::Ordering::Relaxed), 2);
}
