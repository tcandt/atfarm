//! ============================================================================
//! MODULE NHIEM VU : Combat cast prerequisites and exact native range
//! FILE            : crates/task-engine/src/missions/kht2/common/combat_readiness.rs
//! NGUON DOI CHIEU : B7 exact pool identity / SendCommand preconditions
//! MOC CAP DO      : All
//! MISSION IDS     : Shared combat pipeline
//! RAM ANCHORS     : KPlayer+430C/4310, KSkillManager descriptors, KNpc+C4/A88
//! DIEU KIEN VAO   : Pinned combat RAM available
//! DIEU KIEN XONG  : Valid learned normal weapon skill and reachable target
//! DIEM LUU Y / FIX:
//!   - [2026-12-11] Stale discovery waits for fresh identity before releasing without death credit.
//!   - [2026-12-09] B6: Passive learned skills cannot establish cast readiness.
//!   - [2026-12-09] B7: Exact pool identity survives cleared client context.
//!
//! ============================================================================
use atfarm_contracts::{WorldSnapshot, MpsCoord};
use super::weapon_manager::{find_equipped_weapon, is_item_broken};

pub fn normal_attack(snapshot: &WorldSnapshot) -> Option<u16> {
    let ram = snapshot.combat_ram.as_ref()?;
    let id = ram.normal_skill_id?;
    if find_equipped_weapon(snapshot).is_some_and(is_item_broken) {return None;}
    ram.skills.iter().find(|s| s.skill_id == id && s.level > 0
        && s.style == 0 && s.radius_mps > 0 && snapshot.has_skill(u32::from(id))).map(|s| s.skill_id)
}

pub fn radius(snapshot: &WorldSnapshot) -> Option<i32> {
    let id = normal_attack(snapshot)?;
    snapshot.combat_ram.as_ref()?.skills.iter().find(|s| s.skill_id == id).map(|s| s.radius_mps)
}

pub fn target(snapshot: &WorldSnapshot, id: u32) -> Option<MpsCoord> {
    let ram = snapshot.combat_ram.as_ref()?;
    if let Some(target) = ram.targets.iter().find(|t| t.dw_id == id
        && Some(t.map_id) == snapshot.map_id && t.hp > 0 && t.hp_max >= t.hp
        && snapshot.nearby_monsters.iter().any(|m|
            m.npc_id == id && m.npc_index == t.npc_index && m.kind == 0 && m.hp > 0)) {
        return Some(target.mps);
    }
    if ram.coherent || !ram.targets.is_empty() { return None; }
    (ram.target_id == Some(id)).then_some(ram.target_mps).flatten()
}

pub fn out_of_range(snapshot: &WorldSnapshot, id: u32) -> Option<bool> {
    let own = snapshot.position_mps?;
    let to = target(snapshot,id)?;
    let range = i64::from(radius(snapshot)?);
    let dx = i64::from(to.x)-i64::from(own.x);
    let dy = i64::from(to.y)-i64::from(own.y);
    Some(dx*dx+dy*dy > range*range)
}

/// Approach buffer inside `radius_mps` so a moving monster does not step outside the
/// strict `out_of_range` boundary during the snapshot-to-dispatch window.
pub fn needs_closer_approach(snapshot: &WorldSnapshot, id: u32) -> Option<bool> {
    let own = snapshot.position_mps?;
    let to = target(snapshot, id)?;
    let raw_radius = radius(snapshot)?;
    let safe_range = i64::from(if raw_radius > 48 { raw_radius - 20 } else { raw_radius });
    let dx = i64::from(to.x) - i64::from(own.x);
    let dy = i64::from(to.y) - i64::from(own.y);
    Some(dx * dx + dy * dy > safe_range * safe_range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_contracts::*;
    use atfarm_contracts::game_state::{CombatRamSnapshot, CombatSkillSnapshot};
    use crate::missions::kht2::common::{
        combat_and_loot::{plan_combat_progress_with_tracker, CombatTracker},
        plugin_bootstrap::PluginBootstrapState,
    };
    use crate::plugins::StepPlan;

    fn world() -> WorldSnapshot {
        let mut s = crate::test_support::snapshot(166_001,0x10000000,true,1000);
        s.screen = ScreenState::InGame;
        s.level = Some(17);
        s.map_id = Some(202);
        s.pos_x = Some(171);
        s.pos_y = Some(193);
        s.position_mps = Some(MpsCoord{x:43941,y:98825});
        s.sect_id = Some(2);
        s.branch_id = Some(15);
        s.entities_read_ok = Some(true);
        s.skill_wheel_open = Some(true);
        s.learned_skills = vec![LearnedSkillSnapshot{skill_id:8,level:1},
            LearnedSkillSnapshot{skill_id:147,level:1}];
        s.right_skill_id = Some(147);
        s.bag_items = vec![BagItemSnapshot{n_idx:7,place:1,genre:0,detail:9,y:2,
            level_req:10,count:17,max_count:70,..Default::default()}];
        s.combat_ram = Some(CombatRamSnapshot{normal_skill_id:Some(8),doing:Some(0),
            current_skill_id:Some(147),target_id:Some(10112),
            right_target_moves_only:None,target_mps:Some(MpsCoord{x:44000,y:98825}),skills:vec![
                CombatSkillSnapshot{skill_id:8,level:1,style:0,radius_mps:96},
                CombatSkillSnapshot{skill_id:147,level:1,style:3,radius_mps:0}],cast_state:None,targets:Vec::new(),coherent:false});
        s.nearby_monsters = vec![MonsterSnapshot{npc_id:10112,npc_index:22,kind:0,
            name:"Heo rừng".into(),map_id:202,pos_x:171,pos_y:193,hp:100,hp_max:100,
            ..Default::default()}];
        s.target_monster_name = Some("Heo rừng".into());
        s.active_missions = vec![ActiveMission{mission_id:1602,step_id:None,
            progress_current:0,progress_target:30,hyperlink_payload:None}];
        crate::test_support::with_clear_terrain(&s)
    }
    fn plan(s:&WorldSnapshot,t:&mut CombatTracker) -> StepPlan {
        plan_combat_progress_with_tracker(s,&InstanceUtilityConfig::default(),
            &s.active_missions[0],"B6",t)
    }

    #[test]
    fn u160_b5_passive_bound_target_recovers_native_weapon_normal_skill() {
        let mut s = world();
        let mut tracker = CombatTracker::new();
        assert_eq!(PluginBootstrapState::pick_basic_skill(&s,&Default::default()),Some(8));
        assert_eq!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeSetShortcutSkill{
            skill_id:8,is_right:true}));
        s.right_skill_id = Some(8);
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeSelectNpc{..})));
        s.bag_items[0].count = 0;
        s.bag_items.push(BagItemSnapshot{n_idx:99,place:2,genre:0,detail:9,count:70,
            max_count:70,level_req:10,..Default::default()});
        assert_eq!(normal_attack(&s),None);
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeEquipItem{n_idx:99,..})));
        s.bag_items[0].count = 17;
        s.learned_skills.retain(|s|s.skill_id!=8);
        assert!(matches!(plan(&s,&mut tracker),StepPlan::EscalateUnknown{reason_code,..}
            if reason_code=="COMBAT_CAST_BLOCKED"));
    }

    #[test]
    fn u163_cleared_context_uses_coherent_target_and_normal_radius_fail_closed() {
        let mut s = world();
        s.right_skill_id=Some(8);
        let ram=s.combat_ram.as_mut().unwrap();
        ram.coherent=true;
        ram.target_id=None;
        ram.target_mps=None;
        ram.targets=vec![atfarm_contracts::game_state::CombatTargetSnapshot{
            dw_id:10112,npc_index:22,map_id:202,mps:MpsCoord{x:44000,y:98825},hp:100,hp_max:100}];
        assert_eq!(radius(&s),Some(96));
        assert_eq!(out_of_range(&s,10112),Some(false));
        let mut tracker=CombatTracker::new();
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeSelectNpc{..})));
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeAttackBurst{..})));
        s.combat_ram.as_mut().unwrap().targets[0].dw_id=10113;
        assert_eq!(target(&s,10112),None);
        assert!(matches!(plan(&s,&mut tracker),StepPlan::WaitObserving{..}));
        assert_eq!(tracker.locked_target_id(),Some(10112));
        s.combat_ram.as_mut().unwrap().targets[0].dw_id=10112;
        s.combat_ram.as_mut().unwrap().targets[0].hp=0;
        assert_eq!(target(&s,10112),None);
    }

    #[test]
    fn u200_stale_discovery_releases_without_death_credit_loot_or_stale_reselection() {
        let mut s = world();
        s.right_skill_id = Some(8);
        let mut tracker = CombatTracker::new();
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeSelectNpc{..})));
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeAttackBurst{..})));
        s.combat_ram.as_mut().unwrap().coherent = true;
        s.combat_ram.as_mut().unwrap().targets.clear();
        for tick in 1..=3 {
            s.captured_at_ms += 150;
            assert!(matches!(plan(&s,&mut tracker),StepPlan::WaitObserving{..}));
            assert_eq!(tracker.locked_target_id(),if tick < 3 {Some(10112)} else {None});
        }
        let release = tracker.take_release_event().unwrap();
        assert_eq!((release.npc_id,release.hp_last,release.reason),(10112,100,"target_unavailable"));
        assert!(!tracker.is_blacklisted(10112,s.captured_at_ms));
        assert!(!matches!(plan(&s,&mut tracker),StepPlan::Execute(
            QuestAction::NativeSelectNpc{..} | QuestAction::NativeAttackBurst{..}
            | QuestAction::NativePickupObj{..} | QuestAction::NativePickupBurst{..})));
    }

    #[test]
    fn u161_mode2_lock_uses_mps_range_and_preserves_no_damage_fail_closed() {
        let mut s = world();
        s.right_skill_id = Some(8);
        let mut tracker = CombatTracker::new();
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeSelectNpc{..})));
        // Same displayed map cell, but outside the actual 96MPS attack radius.
        s.combat_ram.as_mut().unwrap().target_mps = Some(MpsCoord{x:44120,y:98825});
        assert_eq!(out_of_range(&s,10112),Some(true));
        assert!(matches!(plan(&s,&mut tracker),StepPlan::Execute(QuestAction::NativeWalkToMps{..})));
        s.combat_ram.as_mut().unwrap().target_mps = Some(MpsCoord{x:44000,y:98825});
        assert_eq!(out_of_range(&s,10112),Some(false));
        for _ in 0..3 {
            s.captured_at_ms += 1500;
            let step = plan(&s,&mut tracker);
            assert!(matches!(step,StepPlan::Execute(QuestAction::NativeAttackBurst{repeats:1,..})));
        }
        s.captured_at_ms += 5100;
        let step = plan(&s,&mut tracker);
        assert!(matches!(step,StepPlan::Execute(QuestAction::NativeWalkTo{..}
            | QuestAction::NativeWalkToMps{..} | QuestAction::NativeNavigateToMps { .. })),"{step:?}");
        assert_eq!(tracker.locked_target_id(),None);
        assert!(tracker.is_blacklisted(10112,s.captured_at_ms));
    }
}
