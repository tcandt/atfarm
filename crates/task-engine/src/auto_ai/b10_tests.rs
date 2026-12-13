//! B10-B verified-source regression boundaries; no live-effect claims from fixtures.
use atfarm_contracts::*;

#[test]
fn u180_engine_endpoint_preserves_floor_and_worker_uses_dynamic_option() {
    use crate::game_api::nav::engine_endpoint;
    for (x,y) in [(200*256+17,198*512+7),(201*256+31,198*512+29),(-1,-33)] {
        let p=engine_endpoint(MpsCoord{x,y});
        assert_eq!(p.x.rem_euclid(32),0);
        assert_eq!(p.y.rem_euclid(32),0);
        assert!(p.x<=x && p.y<=y && x-p.x<32 && y-p.y<32);
    }
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output=std::process::Command::new("node").arg(root.join("qa/test_phase_b_native_worker.cjs"))
        .output().unwrap();
    assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
}

#[test]
fn u181_three_option_dialog_requires_coherent_vector_and_whitelisted_teleport() {
    use crate::game_api::dialog::{bind_msgsel,sumon_accept_option};
    let mut s=crate::test_support::snapshot(181,0x100000,true,1000);
    s.entities_read_ok=Some(true);
    s.sect_id=Some(2);
    s.map_id=Some(312);
    s.dialog_text=Some("Tử Hạc chân nhân: Nhận nhiệm vụ mới?".into());
    s.active_dialog_id=Some(DIALOG_ID_MSGSEL_BASE+3);
    s.dialog_options=vec!["Đồng ý nhận nhiệm vụ".into(),
        "Đồng ý nhận và đưa đến nơi làm nhiệm vụ".into(),"Lựa chọn không rõ".into()];
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+3,1).is_err());
    s.msgsel_identity=Some(game_state::MsgSelIdentity{self_va:0x100000,page:0,uparam:15,
        option_hex:vec!["41".into(),"42".into(),"43".into()]});
    assert_eq!(sumon_accept_option(&s),Some(QuestAction::SelectDialogOption{
        dialog_id:DIALOG_ID_MSGSEL_BASE+3,option_index:0}));
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+3,0).is_ok());
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+3,1).unwrap_err().starts_with("EVENT_ROUTE_UNKNOWN"));
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+3,2).is_err());
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+3,3).is_err());
    assert!(bind_msgsel(&s,DIALOG_ID_MSGSEL_BASE+2,1).is_err());
    let mut settler=super::context::MapChangeSettler::default();
    s.map_id=Some(407);settler.observe(&s);
    s.map_id=Some(327);
    s.pos_x=Some(180);s.pos_y=Some(180);
    assert_eq!(settler.observe(&s),(true,super::context::SettleState::Waiting));
    let fresh=crate::test_support::with_clear_terrain(&s);
    assert_eq!(settler.observe(&fresh).1,super::context::SettleState::Waiting);
    assert_eq!(settler.observe(&fresh).1,super::context::SettleState::Ready);
}

#[test]
fn u183_f11_task_lookup_corroborates_names_without_unlocking_malformed_stage() {
    use crate::data_kb::f11;
    assert_eq!(f11::corroborates(1702,"Muỗi độc"),Some(true));
    assert_eq!(f11::corroborates(1702,"Rết"),Some(false));
    assert!(f11::task(538).unwrap().unresolved);
    assert_eq!(f11::corroborates(538,"Trận Pháp Cơ Quan 2"),Some(false));
    assert!(f11::task(u32::MAX).is_none());
}

#[test]
fn u185_coexist_capabilities_require_verified_session_and_keep_extended_locks() {
    use crate::core::capabilities::CapabilityRegistry;
    let coexist=game_state::KHT2_COEXIST_SHA256;
    assert!(!CapabilityRegistry::for_binary(coexist).plugin_allowed("nv-sumon"));
    assert!(!CapabilityRegistry::for_verified_session(coexist,false).plugin_allowed("nv-sumon"));
    let verified=CapabilityRegistry::for_verified_session(coexist,true);
    assert!(verified.plugin_allowed("nv-sumon"));
    assert!(!verified.allows("trade_confirm"));
    assert!(!verified.allows("extended_task_state_machines"));
    assert!(!CapabilityRegistry::for_verified_session(&"f".repeat(64),true).allows("ram_readers"));
}

#[test]
fn u186_walk_dispatch_accepts_engine_receipt_but_refuses_wrong_opcode_or_thread() {
    use crate::missions::kht2::common::native_bridge::{NativeOpRequest, NativeOpReceipt};
    let op=NativeOpRequest::NativeWalkToMps{x_mps:51200,y_mps:101376};
    let mut r=NativeOpReceipt{ok:true,dispatched_on_main_thread:true,uoper:0x34,detail:String::new()};
    assert!(op.accepts_walk_receipt(&r));
    r.uoper=3;assert!(op.accepts_walk_receipt(&r));
    r.uoper=0x1F;assert!(!op.accepts_walk_receipt(&r));
    r.uoper=0x34;r.dispatched_on_main_thread=false;assert!(!op.accepts_walk_receipt(&r));
}

#[test]
fn u189_sumon_cross_map_mounts_horse_then_dispatches_native_action_point() {
    use crate::missions::kht2::common::world_navigator::reset_mount_travel_state;
    use crate::missions::kht2::sect_quest::sumon_daily::{plan_sumon_step, reset_sumon_device_state};
    use crate::plugins::StepPlan;

    let dev = "ld-u189";
    reset_sumon_device_state(dev);
    reset_mount_travel_state(dev);
    let mut snap = crate::test_support::snapshot(189_001, 0xcaa4_4000, true, 100_000);
    snap.device_id = dev.into();
    snap.screen = ScreenState::InGame;
    snap.level = Some(18);
    snap.sect_id = Some(2);
    snap.branch_id = Some(15);
    snap.map_id = Some(304);
    snap.pos_x = Some(197);
    snap.pos_y = Some(175);
    snap.is_mounted = false;
    snap.bag_items.push(BagItemSnapshot {
        slot: 15, n_idx: 15, place: 1, dw_id: 5460385,
        genre: 0, detail: 105, particular: 2, count: 64, max_count: 100,
        x: 0, y: 10, level_req: 1, magic_type: 0, quality_tier: 1,
        sect_flag: 0, is_unidentified: false, name: "Hoàng Ký".into(), repair: None,
    });
    snap.active_missions = vec![ActiveMission {
        mission_id: 1731, step_id: None, progress_current: 2, progress_target: 30, hyperlink_payload: None,
    }];
    let prof = InstanceProfile {
        schema_version: 1, app_id: "kht2".into(), device_id: dev.into(),
        ld_index: 1, display_name: "LDPlayer-1".into(), enabled: true,
        tasks: vec![], extensions: serde_json::json!({}),
    };
    // 1. Mounts equipped horse first before cross-map ActionPoint travel
    assert_eq!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
        StepPlan::Execute(QuestAction::ToggleHorse));
    // 2. Once mounted -> dispatches native ActionPoint for quest 1731 ("Liệp Hộ,talk")
    snap.is_mounted = true;
    snap.captured_at_ms += 300;
    assert_eq!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
        StepPlan::Execute(QuestAction::TriggerQuestHyperlink {
            mission_id: 1731,
            payload: "action_point:Liệp Hộ,talk".into(),
        }));
    // 3. While moving -> WaitObserving cleanly
    snap.is_moving = true;
    snap.captured_at_ms += 500;
    assert!(matches!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
        StepPlan::WaitObserving { .. }));
}

#[test]
fn u190_sumon_missing_action_point_location_routes_via_sect_envoy_to_master_teleport() {
    use crate::missions::kht2::common::world_navigator::reset_mount_travel_state;
    use crate::missions::kht2::sect_quest::sumon_daily::{plan_sumon_step, reset_sumon_device_state};
    use crate::plugins::StepPlan;

    let dev = "ld-u190";
    reset_sumon_device_state(dev);
    reset_mount_travel_state(dev);
    let mut snap = crate::test_support::snapshot(190_001, 0xcaa4_4000, true, 200_000);
    snap.device_id = dev.into();
    snap.screen = ScreenState::InGame;
    snap.level = Some(18);
    snap.sect_id = Some(2);
    snap.branch_id = Some(15);
    snap.map_id = Some(300); // Thành Đô (capital city)
    snap.pos_x = Some(210);
    snap.pos_y = Some(220);
    // Task 1613 ("Cá sấu,talk") has NO entry in monster_spawns.spawns
    assert!(!crate::data_kb::f11::action_point_has_known_location("Cá sấu,talk"));
    snap.active_missions = vec![ActiveMission {
        mission_id: 1613, step_id: None, progress_current: 0, progress_target: 30, hyperlink_payload: None,
    }];
    let prof = InstanceProfile {
        schema_version: 1, app_id: "kht2".into(), device_id: dev.into(),
        ld_index: 1, display_name: "LDPlayer-1".into(), enabled: true,
        tasks: vec![], extensions: serde_json::json!({}),
    };
    // Must walk toward Sứ giả môn phái in Thành Đô to return to sect (never stall on missing ActionPoint)
    let step = plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof);
    assert!(matches!(step, StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. })),
        "Expected walk toward Sứ giả môn phái for unknown-location Su Mon quest, got {step:?}");
    // Unknown teleport destination cannot bypass the shared event entry gate.
    snap.map_id = Some(312);
    snap.active_dialog_id = Some(DIALOG_ID_MSGSEL_BASE + 3);
    snap.dialog_text = Some("Tử Hạc chân nhân: Tìm Bần đạo có việc gì?".into());
    snap.dialog_options = vec![
        "Nhiệm vụ sư môn đã hoàn thành".into(),
        "Đưa ta đến nơi làm nhiệm vụ".into(),
        "Hủy nhiệm vụ".into(),
    ];
    assert!(matches!(plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
        StepPlan::EscalateUnknown { .. }));
}

#[test]
fn u191_terrain_find_path_avoids_blocked_engine_aligned_endpoint() {
    use crate::core::terrain::{find_path, is_navigation_segment_clear, is_walkable_cell, TerrainRouteMemory};
    // Build a 1-region terrain where target cell (cx=4, cy=4) has shape=2 (u+v>=33 clear):
    // center (u=16, v=16) has 16+16=32 (blocked) or shape=2 with (u=0,v=0) blocked while (16,17) clear.
    // Specifically: shape=2, raw_type=1 => word = (2<<4)|1 = 0x21.
    // At (u=16, v=16) 32<33 blocked; wait: shape=5 (u+v<32) has (0,0) clear, whereas shape=3 (u<v)
    // has (0,0) blocked (0<0 is false!) and (15,16) clear; or place cell (cx=3,cy=4) clear with center (16,16),
    // and make (cx=4,cy=4) have word=0x31 (shape=3: u<v clear; (0,0) blocked, (15,16) clear).
    // Even simpler: use word=0x21 (shape=2: u+v>=33) on (cx=4,cy=4) -> center (16,16) is blocked;
    // use word=0x41 (shape=4: u>v) -> (0,0) is blocked (0>0 false), while (17,16) is clear.
    // Put a clear cell at (cx=2,cy=2) and (cx=4,cy=2) with (cx=3,cy=2) clear,
    // and set (cx=4,cy=2) word=0x00, (cx=3,cy=1) blocked, etc.
    let mut words = vec![0u32; 512];
    // Make cell (cx=4, cy=2) have shape=2 (u+v >= 33 clear, so (16,17) clear but engine_endpoint (0,0) blocked!)
    words[4 * 32 + 2] = 0x21;
    let terrain = TerrainSnapshot {
        map_id: 304,
        consistent: true,
        center_rx: 0,
        center_ry: 0,
        regions: vec![TerrainRegion {
            rx: 0, ry: 0, region_ptr: 0x400000,
            origin_mps: MpsCoord { x: 0, y: 0 },
            provenance: TerrainProvenance::RamLive,
            words,
            occupancy_first: Some(vec![0u8; 512]),
            occupancy_second: Some(vec![0u8; 512]),
        }],
    };
    let from = MpsCoord { x: 48, y: 80 };
    let target = MpsCoord { x: 4 * 32 + 20, y: 2 * 32 + 20 }; // inside clear triangle of (4,2), but (4*32, 2*32) is blocked!
    assert_eq!(is_walkable_cell(&terrain, target), CellWalkability::Clear);
    assert_ne!(is_walkable_cell(&terrain, crate::game_api::nav::engine_endpoint(target)), CellWalkability::Clear);
    let path = find_path(&terrain, from, target, &TerrainRouteMemory::default()).expect("must find safe waypoint");
    let dx = i64::from(path.waypoint.x) - i64::from(from.x);
    let dy = i64::from(path.waypoint.y) - i64::from(from.y);
    if dx * dx + dy * dy > 32 * 32 {
        let aligned = crate::game_api::nav::engine_endpoint(path.waypoint);
        assert_eq!(is_walkable_cell(&terrain, aligned), CellWalkability::Clear);
        assert!(is_navigation_segment_clear(&terrain, from, aligned));
    }
}

#[test]
fn u192_exact_monster_name_rejects_ho_for_liep_ho_and_mounts_mid_travel() {
    use crate::missions::kht2::common::universal_quest_resolver::{
        match_item_name, match_target_monster_name,
    };
    use crate::missions::kht2::common::world_navigator::reset_mount_travel_state;
    use crate::missions::kht2::sect_quest::sumon_daily::{plan_sumon_step, reset_sumon_device_state};
    use crate::plugins::StepPlan;

    // 1. Strict exact monster matching: "Hổ" ("ho") must NEVER match "Liệp Hộ" ("liep ho"),
    //    and Boss "Hổ vương" must NEVER match normal "Hổ".
    assert!(!match_target_monster_name("Hổ", "Liệp Hộ"));
    assert!(!match_target_monster_name("Liệp Hộ", "Hổ"));
    assert!(!match_target_monster_name("Hổ vương", "Hổ"));
    assert!(match_target_monster_name("Liệp Hộ", "Liệp Hộ"));
    assert!(match_target_monster_name("Liệp Hộ", "liep ho"));
    assert!(match_item_name("Đại Hoàn đơn (Khóa)", "Đại Hoàn đơn"));
    assert!(!match_item_name("Đơn", "Đại Hoàn đơn"));

    // 2. Even if already moving after portal crossing, equipped horse must still mount up!
    let dev = "ld-u192";
    reset_sumon_device_state(dev);
    reset_mount_travel_state(dev);
    let mut snap = crate::test_support::snapshot(192_001, 0xcaa4_4000, true, 300_000);
    snap.device_id = dev.into();
    snap.screen = ScreenState::InGame;
    snap.level = Some(18);
    snap.sect_id = Some(2);
    snap.branch_id = Some(15);
    snap.map_id = Some(300);
    snap.pos_x = Some(204);
    snap.pos_y = Some(232);
    snap.is_moving = true;
    snap.is_mounted = false;
    snap.bag_items.push(BagItemSnapshot {
        slot: 15, n_idx: 15, place: 1, dw_id: 5460385,
        genre: 0, detail: 105, particular: 2, count: 64, max_count: 100,
        x: 0, y: 10, level_req: 1, magic_type: 0, quality_tier: 1,
        sect_flag: 0, is_unidentified: false, name: "Hoàng Ký".into(), repair: None,
    });
    snap.active_missions = vec![ActiveMission {
        mission_id: 1731, step_id: None, progress_current: 2, progress_target: 30, hyperlink_payload: None,
    }];
    let prof = InstanceProfile {
        schema_version: 1, app_id: "kht2".into(), device_id: dev.into(),
        ld_index: 1, display_name: "LDPlayer-1".into(), enabled: true,
        tasks: vec![], extensions: serde_json::json!({}),
    };
    assert_eq!(
        plan_sumon_step(&crate::test_support::with_clear_terrain(&snap), &prof),
        StepPlan::Execute(QuestAction::ToggleHorse)
    );
}

#[test]
fn u193_terrain_escapes_shared_npc_source_cell_but_still_blocks_second_occupancy() {
    use crate::core::terrain::{find_path, TerrainRouteMemory};
    let mut occ1 = vec![0u8; 512];
    let mut occ2 = vec![0u8; 512];
    // Source at cell (cx=3, cy=4): player + mob sharing source cell => occ1 == 2, occ2 == 0.
    occ1[3 + 4 * 16] = 2;
    let mut terrain = TerrainSnapshot {
        map_id: 218,
        consistent: true,
        center_rx: 0,
        center_ry: 0,
        regions: vec![TerrainRegion {
            rx: 0, ry: 0, region_ptr: 0x400000,
            origin_mps: MpsCoord { x: 0, y: 0 },
            provenance: TerrainProvenance::RamLive,
            words: vec![0u32; 512],
            occupancy_first: Some(occ1),
            occupancy_second: Some(occ2.clone()),
        }],
    };
    let from = MpsCoord { x: 3 * 32 + 1, y: 4 * 32 + 2 };
    let target = MpsCoord { x: 8 * 32 + 16, y: 4 * 32 + 16 };
    let path = find_path(&terrain, from, target, &TerrainRouteMemory::default())
        .expect("player must escape source cell even when another NPC shares occupancy_first");
    assert_ne!(path.waypoint, from);
    // Solid second-occupancy on source cell must still stay fail-closed.
    occ2[3 + 4 * 16] = 1;
    terrain.regions[0].occupancy_second = Some(occ2);
    assert!(find_path(&terrain, from, target, &TerrainRouteMemory::default()).is_none());
}

#[test]
fn u194_wall_corner_escapes_cleanly_and_return_runs_on_foot_when_attacked_then_remounts() {
    use crate::core::terrain::{find_path, TerrainRouteMemory};
    use crate::missions::kht2::common::world_navigator::{
        navigate_to_npc_with_util, reset_mount_travel_state, reset_terrain_navigation_session,
        NavOutcome,
    };
    use crate::plugins::StepPlan;

    // 1. Replicate live corner geometry (wall North & West of player, open East & South):
    //    `find_path` must produce a real >= 32-MPS escape step rather than a 2..14 MPS micro-step.
    let mut words = vec![0u32; 512];
    for cx in 0..=4usize {
        for cy in 2..=4usize {
            words[cx * 32 + cy] = 0x11; // solid wall North of player
        }
    }
    words[3 * 32 + 5] = 0x11; // solid wall West of player at (cx=4, cy=5)
    let terrain = TerrainSnapshot {
        map_id: 218,
        consistent: true,
        center_rx: 0,
        center_ry: 0,
        regions: vec![TerrainRegion {
            rx: 0, ry: 0, region_ptr: 0x400000,
            origin_mps: MpsCoord { x: 0, y: 0 },
            provenance: TerrainProvenance::RamLive,
            words,
            occupancy_first: Some(vec![0u8; 512]),
            occupancy_second: Some(vec![0u8; 512]),
        }],
    };
    let from = MpsCoord { x: 4 * 32 + 4, y: 5 * 32 + 24 };
    let target = MpsCoord { x: 2 * 32 + 16, y: 32 + 16 }; // behind the North-West wall
    let path = find_path(&terrain, from, target, &TerrainRouteMemory::default())
        .expect("corner escape must find >= 32 MPS walkable detour");
    let step_dist = (i64::from(path.waypoint.x) - i64::from(from.x))
        .abs()
        .max((i64::from(path.waypoint.y) - i64::from(from.y)).abs());
    assert!(step_dist >= 32, "must not stall on <32-MPS micro-step, got {:?}", path.waypoint);

    // 2. Return to sect with equipped horse: if attacked on wild map (`in_combat == true`),
    //    do NOT stall trying to mount — walk on foot toward portal/safe city; once in safe city
    //    (`Map 300`, `!in_combat`), immediately mount horse to continue back to sect.
    let dev = "ld-u194";
    reset_mount_travel_state(dev);
    reset_terrain_navigation_session(dev);
    let mut snap = crate::test_support::snapshot(194_001, 0xcaa4_4000, true, 500_000);
    snap.device_id = dev.into();
    snap.screen = ScreenState::InGame;
    snap.level = Some(18);
    snap.sect_id = Some(2); // Thiếu Lâm (sect_map = 204)
    snap.map_id = Some(218); // Linh Bảo Sơn (combat map)
    snap.pos_x = Some(228);
    snap.pos_y = Some(204);
    snap.in_combat = true;
    snap.is_mounted = false;
    snap.bag_items.push(BagItemSnapshot {
        slot: 15, n_idx: 15, place: 1, dw_id: 5460385,
        genre: 0, detail: 105, particular: 2, count: 64, max_count: 100,
        x: 0, y: 10, level_req: 1, magic_type: 0, quality_tier: 1,
        sect_flag: 0, is_unidentified: false, name: "Hoàng Ký".into(), repair: None,
    });
    let on_foot = navigate_to_npc_with_util(
        &crate::test_support::with_clear_terrain(&snap),
        204,
        "Huyền Từ Phương Trượng",
        None,
        None,
    );
    assert!(
        matches!(
            on_foot,
            NavOutcome::Plan(StepPlan::Execute(
                QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }
            ))
        ),
        "under attack on combat map must walk on foot toward exit/safe city, got {on_foot:?}"
    );

    // Arrived in safe city (Map 300 Thành Đô), out of combat -> immediately mount horse!
    snap.map_id = Some(300);
    snap.pos_x = Some(210);
    snap.pos_y = Some(230);
    snap.in_combat = false;
    snap.captured_at_ms = 505_000;
    let remount = navigate_to_npc_with_util(
        &crate::test_support::with_clear_terrain(&snap),
        204,
        "Huyền Từ Phương Trượng",
        None,
        None,
    );
    assert_eq!(
        remount,
        NavOutcome::Plan(StepPlan::Execute(QuestAction::ToggleHorse)),
        "after reaching safe city out of combat must mount horse before continuing to sect"
    );
}

#[test]
fn u195_low_hp_uses_level_suitable_potion_and_skips_when_unavailable_to_keep_fighting() {
    use crate::guards::GuardPipeline;

    let mut snap = crate::test_support::snapshot(195_001, 0xcaa4_4000, true, 600_000);
    snap.device_id = "ld-u195".into();
    snap.screen = ScreenState::InGame;
    snap.level = Some(18);
    snap.sect_id = Some(2); // Thiếu Lâm (204)
    snap.map_id = Some(218); // Linh Bảo Sơn
    snap.pos_x = Some(227);
    snap.pos_y = Some(204);
    snap.hp = Some(600);
    snap.hp_max = Some(1975); // 30% <= 35%
    snap.in_combat = true;
    snap.bag_used = Some(20);
    // 1. Only a Lv.40 potion in bag for a Lv.18 character -> unsuitable -> skip without aborting combat!
    snap.bag_items = vec![BagItemSnapshot {
        slot: 1,
        n_idx: 21,
        place: 2,
        genre: 2,
        detail: 0,
        particular: 1,
        count: 5,
        level_req: 40,
        name: "Bạch Vân tán".into(),
        ..Default::default()
    }];
    let snap_unsuitable = crate::test_support::with_clear_terrain(&snap);

    let util = InstanceUtilityConfig {
        emergency_potion_enabled: true,
        auto_use_hp_potion: true,
        hp_potion_threshold_pct: 50,
        auto_buy_hp_potion: false,
        use_return_charm: false,
        ..InstanceUtilityConfig::default()
    };
    let mut guards = GuardPipeline::new();
    assert!(
        guards.evaluate(&snap_unsuitable, &util, Some("nv-sumon"), 600_000).is_none(),
        "when no suitable HP potion is available, G1 must skip and continue fighting normally (0 retreat/NudgeMove)"
    );

    // 2. Add a suitable Lv.1 HP potion -> G1 drinks it cleanly via NativeUseItem!
    snap.bag_items.push(BagItemSnapshot {
        slot: 2,
        n_idx: 22,
        place: 2,
        genre: 2,
        detail: 0,
        particular: 2,
        count: 10,
        level_req: 1,
        name: "Kim Sáng Tán".into(),
        ..Default::default()
    });
    let snap_suitable = crate::test_support::with_clear_terrain(&snap);
    let trig = guards
        .evaluate(&snap_suitable, &util, Some("nv-sumon"), 602_000)
        .expect("suitable HP potion must be used when HP < threshold");
    assert_eq!(trig.kind, GuardKind::G1EmergencyPotion);
    assert_eq!(trig.action, Some(QuestAction::NativeUseItem { n_idx: 22 }));

    // 3. Even if potion hits 2-attempt no-effect backoff at 30% HP, G1 skips instead of aborting combat!
    let _ = guards.evaluate(&snap_suitable, &util, Some("nv-sumon"), 604_000);
    let after_backoff = guards.evaluate(&snap_suitable, &util, Some("nv-sumon"), 606_000);
    assert!(
        after_backoff.is_none(),
        "backed-off HP potion must NOT abort combat or emit NudgeMove/ReturnToTown, got {after_backoff:?}"
    );
}
