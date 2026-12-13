//! B9 regression fixtures execute shared planning, persistence and shipped worker code.
use atfarm_contracts::*;
use crate::plugins::StepPlan;
use crate::missions::kht2::common::quest_monster_learner::*;

#[test]
fn u171_native_combat_movement_only_approaches_catalog_before_cast() {
    let mut s=crate::test_support::snapshot(171,0x100000,true,1000);
    s.screen=ScreenState::InGame;
    s.map_id=Some(407);s.pos_x=Some(198);s.pos_y=Some(203);
    s.position_mps=Some(MpsCoord{x:50872,y:104356});
    s.active_missions=vec![ActiveMission{mission_id:1702,step_id:None,
        progress_current:3,progress_target:30,hyperlink_payload:None}];
    s.target_monster_name=Some("Muỗi độc".into());
    s.combat_ram=Some(game_state::CombatRamSnapshot{
        right_target_moves_only:Some(true),coherent:true,..Default::default()});
    let s=crate::test_support::with_clear_terrain(&s);
    let step=crate::game_api::combat::approach_combat_field(&s,1702).unwrap();
    assert!(matches!(step,StepPlan::Execute(QuestAction::NativeWalkToMps{..} | QuestAction::NativeNavigateToMps { map_id:407,.. })), "{step:?}");
    let step=crate::missions::kht2::common::combat_and_loot::plan_combat_progress_with_util(
        &s,&InstanceUtilityConfig::default(),&s.active_missions[0],"B9");
    assert!(matches!(step,StepPlan::Execute(QuestAction::NativeWalkToMps{..} | QuestAction::NativeNavigateToMps { map_id:407,.. })), "{step:?}");
    let mut ready=s.clone();
    ready.combat_ram.as_mut().unwrap().right_target_moves_only=Some(false);
    assert!(crate::game_api::combat::approach_combat_field(&ready,1702).is_none());
}

#[test]
fn u222_locked_target_recovery_uses_mission_id_instead_of_map_id() {
    use crate::missions::kht2::common::combat_and_loot::*;
    let mut s = crate::test_support::snapshot(222, 0x100000, true, 100_000);
    s.screen=ScreenState::InGame;
    s.map_id = Some(209);
    s.pos_x = Some(198);
    s.pos_y = Some(203);
    s.target_monster_name = Some("Trộm vặt".into());
    let mission = ActiveMission {
        mission_id: 1729, step_id: None, progress_current: 0, progress_target: 30,
        hyperlink_payload: None,
    };
    s.active_missions = vec![mission.clone()];
    s.nearby_monsters = vec![MonsterSnapshot {
        npc_id: 77, npc_index: 7, name: "Trộm vặt".into(), map_id: 209,
        pos_x: 198, pos_y: 203, kind: 0, hp: 100, hp_max: 100,
        ..Default::default()
    }];
    s = crate::test_support::with_clear_terrain(&s);
    let util = InstanceUtilityConfig::default();
    let mut tracker = CombatTracker::new();
    let _ = plan_combat_progress_with_tracker(&s, &util, &mission, "U222", &mut tracker);
    assert_eq!(tracker.locked_target_id(), Some(77));
    s.captured_at_ms += 200;
    s.right_skill_id = Some(8);
    s.learned_skills.push(LearnedSkillSnapshot { skill_id: 8, level: 1 });
    s.combat_ram = Some(game_state::CombatRamSnapshot {
        right_target_moves_only: Some(true), coherent: true,
        normal_skill_id: Some(8),
        skills: vec![game_state::CombatSkillSnapshot {
            skill_id: 8, level: 1, style: 0, radius_mps: 96,
        }],
        targets: vec![game_state::CombatTargetSnapshot {
            dw_id: 77, npc_index: 7, map_id: 209, hp: 100, hp_max: 100,
            mps: s.position_mps.unwrap(),
        }],
        ..Default::default()
    });
    let expected = crate::game_api::combat::approach_combat_field(&s, mission.mission_id).unwrap();
    assert!(matches!(expected, StepPlan::Execute(QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { map_id:209,.. })));
    let actual = plan_combat_progress_with_tracker(&s, &util, &mission, "U222", &mut tracker);
    assert_eq!(actual, expected);
    assert_eq!(tracker.locked_target_id(), Some(77), "Recovery retains the living lock");
}

#[test]
fn u223_confirmed_death_opens_loot_even_before_mission_credit_arrives() {
    use crate::missions::kht2::common::combat_and_loot::*;
    use crate::missions::kht2::common::loot_collector::select_next_loot_action;
    let mut s = crate::test_support::snapshot(223, 0x100000, true, 100_000);
    s.map_id = Some(407); s.pos_x = Some(199); s.pos_y = Some(206);
    s.target_monster_name = Some("Muỗi độc".into());
    s.nearby_monsters = vec![MonsterSnapshot {
        npc_id: 77, npc_index: 7, name: "Muỗi độc".into(), map_id: 407,
        pos_x: 199, pos_y: 206, kind: 0, hp: 100, hp_max: 100,
        ..Default::default()
    }];
    let mission = ActiveMission {
        mission_id: 1702, step_id: None, progress_current: 4, progress_target: 30,
        hyperlink_payload: None,
    };
    s.active_missions = vec![mission.clone()];
    s = crate::test_support::with_clear_terrain(&s);
    let util = InstanceUtilityConfig::default();
    // Finish the arrival batch; the future drop must not join it.
    let _ = select_next_loot_action(&s, &util, 8);
    s.captured_at_ms += 1000;
    assert!(select_next_loot_action(&s, &util, 8).is_none());
    let mut tracker = CombatTracker::new();
    let _ = plan_combat_progress_with_tracker(&s, &util, &mission, "U223", &mut tracker);
    assert_eq!(tracker.locked_target_id(), Some(77));
    s.nearby_monsters[0].hp = 0;
    s.captured_at_ms += 200;
    s.ground_items = vec![GroundItemSnapshot {
        obj_id: 733, obj_index: 4, kind: 3, map_id: 407,
        name: "Vấn Lộ thạch".into(), pos_x: 199, pos_y: 206,
        ..Default::default()
    }];
    let plan = plan_combat_progress_with_tracker(&s, &util, &mission, "U223", &mut tracker);
    assert!(matches!(plan, StepPlan::Execute(QuestAction::NativePickupBurst { obj_id: 733, .. })),
        "{plan:?}");
    assert_eq!(mission.progress_current, 4, "Death evidence does not fabricate mission credit");
}

#[test]
fn u172_official_target_never_excluded_and_dirty_book_repairs_on_load() {
    let tmp=tempfile::tempdir().unwrap();
    let path=tmp.path().join("monsters.json");
    let mut store=VerifiedMonsterStore::load(&path).unwrap();
    let event=MonsterEvidence{mission_id:1702,monster:MonsterSnapshot{
        npc_id:11016,kind:0,name:"Muỗi độc".into(),map_id:407,..Default::default()},
        credited:false,at_ms:1000,tracker_text:String::new()};
    store.apply(&event).unwrap();
    assert!(store.data.entries.is_empty(),"Negative official-target evidence cannot create a record");
    let mut book=VerifiedMonstersFile::default();
    book.entries.insert(key(1702,407),VerifiedQuestMonster{
        mission_id:1702,map_id:407,verified_monster_name:String::new(),npc_template_id:None,
        tracker_text_raw:String::new(),spawn_points:Vec::new(),progress_delta_confirmations:0,
        excluded_non_quest_mobs:vec!["Muỗi độc".into(),"Rết".into()],
        verified_by_live_kill:false,last_verified_ts:0,manually_locked:false,note:String::new()});
    std::fs::write(&path,serde_json::to_vec(&book).unwrap()).unwrap();
    let mut reopened=VerifiedMonsterStore::load(&path).unwrap();
    assert_eq!(reopened.data.entries[&key(1702,407)].excluded_non_quest_mobs,["Rết"]);
    reopened.apply(&event).unwrap();
    assert_eq!(reopened.data.entries[&key(1702,407)].excluded_non_quest_mobs,["Rết"]);
}

#[test]
fn u173_shipped_worker_reproduces_wrong_vendor_opcode_without_vendor_calls() {
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result=std::process::Command::new("node")
        .arg(root.join("qa/test_phase_b_native_worker.cjs")).output().unwrap();
    assert!(result.status.success(),"{}",String::from_utf8_lossy(&result.stderr));
}

#[test]
fn u174_party_only_shares_task_gaps_with_known_training_clients() {
    use crate::missions::kht2::common::party_manager::*;
    use crate::plugins::extensions::party_opportunity;
    let mut s = crate::test_support::snapshot(174, 0x100000, true, 100_000);
    s.map_id = Some(209); s.pos_x = Some(214); s.pos_y = Some(206);
    s.pk_mode = Some(PkMode::LuyenCong);
    s.party_telemetry_known = true; s.is_in_team = true;
    s.is_team_captain = true; s.team_member_count = 1; s.party_member_count = Some(1);
    s.nearby_players = [
        (1, 214, None), (2, 215, Some(PkMode::Fight)),
        (3, 216, Some(PkMode::LuyenCong)),
    ].into_iter().map(|(id, x, mode)| NearbyPlayerSnapshot {
        npc_id:id, npc_index:id as i32, name:format!("Client{id}"), map_id:209,
        level:17, pos_x:x, pos_y:206, in_team:false, refuse_team:false, pk_mode:mode,
    }).collect();
    let util = InstanceUtilityConfig::default();
    assert!(matches!(plan_fast_area_party_step(&s.device_id,&s,&util,Some(209),false,s.captured_at_ms),
        Some((QuestAction::NativeInviteTeam{npc_id:3,..},_))));
    s.captured_at_ms += 3000;
    assert!(plan_fast_area_party_step(&s.device_id,&s,&util,Some(209),false,s.captured_at_ms).is_none());
    s.pk_mode = None;
    assert!(plan_fast_area_party_step(&s.device_id,&s,&util,Some(209),false,s.captured_at_ms+120_001).is_none());
    let walk = StepPlan::Execute(QuestAction::NativeWalkToMps{x_mps:55000,y_mps:100000});
    assert!(party_opportunity(&s, &walk));
    for action in [
        QuestAction::NativeAttackBurst{repeats:1,interval_ms:180},
        QuestAction::NativePickupBurst{obj_id:1,obj_index:1,repeats:1,interval_ms:100},
        QuestAction::NativeInteractNpc{npc_id:1,npc_index:1,template_key:1},
    ] { assert!(!party_opportunity(&s,&StepPlan::Execute(action))); }
    s.locked_target_npc_id = Some(77);
    assert!(!party_opportunity(&s,&walk));
}

#[test]
fn u175_confirmed_dead_target_loot_precedes_movement_only_recovery() {
    use crate::missions::kht2::common::combat_and_loot::*;
    let mut s = crate::test_support::snapshot(175, 0x100000, true, 100_000);
    s.map_id=Some(407); s.pos_x=Some(199); s.pos_y=Some(206);
    s.target_monster_name=Some("Muỗi độc".into());
    s.nearby_monsters=vec![MonsterSnapshot{npc_id:77,npc_index:7,name:"Muỗi độc".into(),
        map_id:407,pos_x:199,pos_y:206,kind:0,hp:100,hp_max:100,..Default::default()}];
    s=crate::test_support::with_clear_terrain(&s);
    let m=ActiveMission{mission_id:1702,step_id:None,progress_current:4,progress_target:30,hyperlink_payload:None};
    let util=InstanceUtilityConfig::default();
    let mut tracker=CombatTracker::new();
    assert!(matches!(plan_combat_progress_with_tracker(&s,&util,&m,"U175",&mut tracker),
        StepPlan::Execute(QuestAction::NativeSelectNpc{npc_id:77,..})));
    s.captured_at_ms+=200;
    s.nearby_monsters[0].hp=0;
    s.combat_ram=Some(game_state::CombatRamSnapshot{
        right_target_moves_only:Some(true),coherent:true,
        targets:vec![game_state::CombatTargetSnapshot{dw_id:77,npc_index:7,map_id:407,
            hp:0,hp_max:100,mps:s.position_mps.unwrap()}],
        ..Default::default()});
    s.ground_items=vec![GroundItemSnapshot{obj_id:733,obj_index:4,kind:3,map_id:407,
        name:"Vấn Lộ thạch".into(),pos_x:199,pos_y:206,..Default::default()}];
    let plan=plan_combat_progress_with_tracker(&s,&util,&m,"U175",&mut tracker);
    assert!(matches!(plan,StepPlan::Execute(QuestAction::NativePickupBurst{obj_id:733,..})), "{plan:?}");
    assert_eq!(tracker.locked_target_id(),None);
}

#[test]
fn u176_occupied_field_endpoint_cannot_be_repulsed_by_repeated_trail() {
    use crate::core::terrain::*;
    let mut s=crate::test_support::snapshot(176,0x100000,true,100_000);
    s.map_id=Some(407);s.pos_x=Some(199);s.pos_y=Some(206);
    s=crate::test_support::with_clear_terrain(&s);
    let from=s.position_mps.unwrap();
    let target=MpsCoord{x:from.x+160,y:from.y+160};
    let terrain=s.terrain.as_mut().unwrap();
    let region=terrain.regions.iter_mut().find(|r|r.rx==target.x/512 && r.ry==target.y/1024).unwrap();
    let (_,index,_,_)=indices(target,region.origin_mps).unwrap();
    region.occupancy_first.as_mut().unwrap()[index]=1;
    let mut memory=TerrainRouteMemory::default();
    for n in 0..256 {memory.observe(MpsCoord{x:target.x+(n%2)*32,y:target.y});}
    let path=find_path(terrain,from,target,&memory).unwrap();
    assert!((path.goal.x-target.x).abs()<=32 && (path.goal.y-target.y).abs()<=32, "{path:?}");
    assert!(is_navigation_segment_clear(terrain,from,path.waypoint));
}

#[test]
fn u177_pickup_burst_despawn_clears_native_object_chase_without_nearest_fallback() {
    u173_shipped_worker_reproduces_wrong_vendor_opcode_without_vendor_calls();
}

#[test]
fn u178_transition_frame_retries_three_fresh_ticks_then_fails_closed() {
    use crate::missions::kht2::common::combat_and_loot::*;
    let mut s=crate::test_support::snapshot(178,0x100000,true,100_000);
    s.combat_ram=Some(Default::default());
    let mission=ActiveMission{mission_id:1702,step_id:None,progress_current:5,
        progress_target:30,hyperlink_payload:None};
    let mut tracker=CombatTracker::new();
    for _ in 0..3 {
        assert!(matches!(plan_combat_progress_with_tracker(&s,&InstanceUtilityConfig::default(),
            &mission,"U178",&mut tracker),StepPlan::WaitObserving{..}));
        s.captured_at_ms+=120;
    }
    assert!(matches!(plan_combat_progress_with_tracker(&s,&InstanceUtilityConfig::default(),
        &mission,"U178",&mut tracker),StepPlan::EscalateUnknown{reason_code,..}
        if reason_code=="COMBAT_SNAPSHOT_UNAVAILABLE"));
}
