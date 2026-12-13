//! ============================================================================
//! MODULE NHIEM VU : Bounded main-quest combat validation
//! FILE            : crates/task-engine/src/goals/main_quest/combat_validation.rs
//! NGUON DOI CHIEU : NhiemVuPhuGoal root.7 FightCountMonster; shared combat guards
//! MOC CAP DO      : Current supported workflow
//! MISSION IDS     : Catalog, never inferred from numeric order
//! RAM ANCHORS     : Exact task identity, KNpc identity/HP, coherent combat MPS
//! DIEU KIEN VAO   : Explicit expiring per-device validation lease and pinned RAM
//! DIEU KIEN XONG  : Budget/identity/target boundary; no quest completion credit
//! DIEM LUU Y / FIX:
//!   - [2026-12-12] Unknown counts stay None; one controller and shared tracker.
//!
//! ============================================================================
use atfarm_contracts::{InstanceProfile, WorldSnapshot};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lease {
    quest_id: u32,
    workflow_version: u32,
    expires_at_ms: u64,
    max_attack_dispatches: u64,
}

#[derive(Default)]
pub struct CombatValidationSession {
    identity: Option<(u32, u64, u32, u32, u32)>,
    target_id: Option<u32>,
    stopped: bool,
}

impl CombatValidationSession {
    /// A lease permits a bounded primitive test, never publication of a draft
    /// workflow or an automatic turn-in based on an unknown counter.
    pub fn observe(&mut self, snapshot: &mut WorldSnapshot, profile: &InstanceProfile) {
        self.observe_with_workflow(snapshot, profile, super::execution::active_workflow(snapshot));
    }

    fn observe_with_workflow(&mut self, snapshot: &mut WorldSnapshot, profile: &InstanceProfile,
        workflow: Option<&crate::data_kb::main_workflows::MainWorkflow>)
    {
        let Some(raw) = profile.extensions.get("main_quest")
            .and_then(|value| value.get("combat_validation"))
            .filter(|value| !value.is_null()) else { return; };
        let Some(workflow) = workflow else {
            self.stopped = true;
            return;
        };
        let Some(definition) = workflow.combat_validation.as_ref() else { return; };
        let Some(mut state) = snapshot.main_quest.take() else { return; };
        if let Err(reason) = crate::data_kb::objectives::validate_combat_objective(snapshot, workflow) {
            state.state = "BLOCKED".into();
            state.reason_code = Some(reason);
            state.detail = "Combat requires an exact entity binding and a fresh unfinished RAM objective".into();
            snapshot.main_quest = Some(state);
            return;
        }
        let lease = serde_json::from_value::<Lease>(raw.clone()).ok();
        let reason = match lease {
            Some(lease) if lease.quest_id == workflow.quest_id
                && lease.workflow_version == workflow.version
                && (1..=20).contains(&lease.max_attack_dispatches)
                && snapshot.sha256_verified && snapshot.integrity_ok
                && snapshot.map_id == Some(definition.map_id)
                && snapshot.screen == atfarm_contracts::ScreenState::InGame
                && snapshot.task_sources.iter().any(|task| task.task_id == workflow.quest_id as i32)
                && snapshot.captured_at_ms < lease.expires_at_ms
                && lease.expires_at_ms - snapshot.captured_at_ms <= 120_000 =>
            {
                let identity = (snapshot.pid, snapshot.lib_base_va, definition.map_id,
                    workflow.quest_id, workflow.version);
                let initial = self.identity.get_or_insert(identity);
                if *initial != identity || self.stopped {
                    Some("QUEST_VALIDATION_RECONCILE")
                } else if snapshot.execution_audit.as_ref().is_some_and(|audit|
                    audit.combat_actions_dispatched >= lease.max_attack_dispatches)
                {
                    Some("QUEST_VALIDATION_BUDGET")
                } else {
                    let target = crate::missions::kht2::common::combat_and_loot::current_locked_target_npc_id(snapshot);
                    if let Some(id) = target {
                        self.target_id.get_or_insert(id);
                    }
                    if self.target_id.is_some_and(|id| target != Some(id)
                        || snapshot.nearby_monsters.iter().any(|mob| mob.npc_id == id && mob.hp <= 0))
                    {
                        Some("QUEST_VALIDATION_TARGET_BOUNDARY")
                    } else {
                        None
                    }
                }
            }
            _ => Some("QUEST_VALIDATION_LEASE_INVALID"),
        };
        if let Some(reason) = reason {
            self.stopped = true;
            state.state = "RECONCILE".into();
            state.reason_code = Some(reason.into());
            state.detail = "Combat validation stopped; inspect dispatch/HP evidence and reconcile objective progress".into();
        } else {
            state.state = "VALIDATING_COMBAT".into();
            state.reason_code = None;
            state.detail = "Bounded combat validation; objective count and quest completion remain unverified".into();
        }
        snapshot.main_quest = Some(state);
    }
}

pub fn target_name(snapshot: &WorldSnapshot) -> Option<&str> {
    if snapshot.pk_mode != Some(atfarm_contracts::PkMode::LuyenCong) { return None; }
    let state = snapshot.main_quest.as_ref()?;
    if state.state != "VALIDATING_COMBAT" || state.reason_code.is_some()
        || state.observed_at_ms != snapshot.captured_at_ms { return None; }
    let workflow = super::execution::active_workflow(snapshot)?;
    if state.quest_id != workflow.quest_id || state.workflow_version != workflow.version {
        return None;
    }
    let definition = workflow.combat_validation.as_ref()?;
    crate::data_kb::objectives::validate_combat_objective(snapshot, workflow).ok()?;
    workflow.objectives.iter().find(|objective| objective.objective_id == definition.objective_id)
        .map(|objective| objective.target_name.as_str())
}

pub fn plan(snapshot: &WorldSnapshot, profile: &InstanceProfile) -> Option<crate::plugins::StepPlan> {
    let name = target_name(snapshot)?;
    Some(crate::missions::kht2::common::combat_and_loot::plan_exact_combat_objective(
        snapshot, &atfarm_contracts::InstanceUtilityConfig::from_extensions(&profile.extensions), name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_contracts::{TaskSourceSnapshot, game_state::QuestExecutionAudit};

    fn setup() -> (WorldSnapshot, InstanceProfile) {
        let mut snapshot = crate::test_support::snapshot(742, 0x100000, true, 10_000);
        snapshot.screen = atfarm_contracts::ScreenState::InGame;
        snapshot.map_id = Some(205);
        snapshot.pk_mode = Some(atfarm_contracts::PkMode::LuyenCong);
        snapshot.active_missions.clear();
        snapshot.pending_mission_progress = vec![742];
        snapshot.task_sources = vec![TaskSourceSnapshot {
            task_id: 742, title: None, description: None, primary_grains: vec![],
            secondary_grains: vec![], killer_conditions: vec![], step_id: None,
            category: None, target: None,
        }];
        snapshot.main_quest = super::super::execution::observe(&snapshot);
        let profile = InstanceProfile {
            schema_version: 1, app_id: "kht2".into(), device_id: "lease-test".into(),
            ld_index: 1, display_name: "lease-test".into(), enabled: true, tasks: vec![],
            extensions: serde_json::json!({"main_quest": {
            "combat_validation": {
                "quest_id": 742, "workflow_version": 3, "expires_at_ms": 60_000,
                "max_attack_dispatches": 3,
            }
        }}),
        };
        (snapshot, profile)
    }

    #[test]
    fn missing_ram_counter_blocks_even_an_explicit_combat_lease() {
        let (mut snapshot, profile) = setup();
        CombatValidationSession::default().observe(&mut snapshot, &profile);
        let state = snapshot.main_quest.as_ref().unwrap();
        assert_eq!(state.state, "BLOCKED");
        assert_eq!(state.reason_code.as_deref(), Some("QUEST_OBJECTIVE_UNVERIFIED"));
        assert_eq!(state.objectives[0].current, None);
        assert!(!state.execution_ready);
        assert_eq!(target_name(&snapshot), None);
    }

    fn observe_fixture(session: &mut CombatValidationSession, snapshot: &mut WorldSnapshot,
        profile: &InstanceProfile)
    {
        let mut workflow = super::super::execution::active_workflow(snapshot).unwrap().clone();
        workflow.objectives[0].binding = Some(crate::data_kb::main_workflows::ObjectiveBinding::KillerCondition {
            condition_index: 0, event_key: 99,
        });
        snapshot.task_sources[0].killer_conditions = vec![atfarm_contracts::KillerCondition {
            task_id: 742, condition_index: 0, event_key: 99,
            current: 1, required: 10, completed: false,
        }];
        session.observe_with_workflow(snapshot, profile, Some(&workflow));
    }

    #[test]
    fn missing_wrong_version_expired_or_overlong_lease_cannot_run() {
        for change in [serde_json::json!({"workflow_version": 1}),
            serde_json::json!({"expires_at_ms": 10_000}),
            serde_json::json!({"expires_at_ms": 150_000}),
            serde_json::json!({"max_attack_dispatches": 0})]
        {
            let (mut snapshot, mut profile) = setup();
            for (key, value) in change.as_object().unwrap() {
                profile.extensions.get_mut("main_quest").unwrap()["combat_validation"][key] = value.clone();
            }
            CombatValidationSession::default().observe(&mut snapshot, &profile);
            assert!(target_name(&snapshot).is_none());
            assert!(snapshot.main_quest.as_ref().unwrap().reason_code.is_some());
        }
        let (mut snapshot, mut profile) = setup();
        profile.extensions = serde_json::json!({});
        CombatValidationSession::default().observe(&mut snapshot, &profile);
        assert_eq!(snapshot.main_quest.unwrap().state, "BLOCKED");
    }

    #[test]
    fn budget_and_session_change_latch_stop_until_new_controller_session() {
        let (mut snapshot, profile) = setup();
        let mut session = CombatValidationSession::default();
        observe_fixture(&mut session, &mut snapshot, &profile);
        snapshot.execution_audit = Some(QuestExecutionAudit {
            combat_actions_dispatched: 3, ..Default::default()
        });
        observe_fixture(&mut session, &mut snapshot, &profile);
        assert_eq!(snapshot.main_quest.as_ref().unwrap().reason_code.as_deref(),
            Some("QUEST_VALIDATION_BUDGET"));
        snapshot.execution_audit = None;
        observe_fixture(&mut session, &mut snapshot, &profile);
        assert!(target_name(&snapshot).is_none());
        let mut session = CombatValidationSession::default();
        observe_fixture(&mut session, &mut snapshot, &profile);
        snapshot.pid += 1;
        observe_fixture(&mut session, &mut snapshot, &profile);
        assert_eq!(snapshot.main_quest.unwrap().state, "RECONCILE");
    }

    #[test]
    fn validation_target_does_not_inherit_sumon_and_stale_state_cannot_authorize() {
        let (mut snapshot, profile) = setup();
        snapshot.target_monster_name = Some("Hủ thi".into());
        snapshot.active_missions.push(atfarm_contracts::ActiveMission {
            mission_id: 1714, step_id: None, progress_current: 11,
            progress_target: 30, hyperlink_payload: None,
        });
        CombatValidationSession::default().observe(&mut snapshot, &profile);
        assert!(target_name(&snapshot).is_none());
        snapshot.captured_at_ms += 1;
        assert!(target_name(&snapshot).is_none());
    }
}
