//! ============================================================================
//! MODULE NHIỆM VỤ : Theo dõi nhiều mục tiêu và reconcile Chính tuyến
//! FILE            : crates/task-engine/src/goals/main_quest/execution.rs
//! NGUỒN ĐỐI CHIẾU : rust_blueprint/01_batch1_core_leveling_rust.md; resource-targets
//! MỐC CẤP ĐỘ      : Theo catalog, không suy từ cấp quan sát
//! MISSION IDS     : Nạp từ execution-workflows.json
//! RAM ANCHORS     : TaskSourceSnapshot, KillerCondition, coherent bag scan
//! ĐIỀU KIỆN VÀO   : Task identity hiện hành trong snapshot đã pin
//! ĐIỀU KIỆN XONG  : Chỉ ghi nhận observation; chưa cấp quyền executor draft
//! ĐIỂM LƯU Ý / FIX:
//!   - [2026-12-12] Không dùng fallback 0/1 hay thứ tự UI làm tiến độ/dependency.
//!
//! ============================================================================
use crate::data_kb::main_workflows::{MainWorkflow, ObjectiveBinding, WorkflowCatalog};
use atfarm_contracts::{
    main_quest::{MainQuestExecutionSnapshot, MainQuestObjectiveProgress},
    WorldSnapshot,
};

pub fn active_workflow(snapshot: &WorldSnapshot) -> Option<&'static MainWorkflow> {
    WorkflowCatalog::global().workflows.iter().find(|workflow| {
        snapshot
            .task_sources
            .iter()
            .any(|task| task.task_id == workflow.quest_id as i32)
            || snapshot
                .active_missions
                .iter()
                .any(|task| task.mission_id == workflow.quest_id)
            || snapshot
                .pending_mission_progress
                .contains(&workflow.quest_id)
    })
}

pub fn observe(snapshot: &WorldSnapshot) -> Option<MainQuestExecutionSnapshot> {
    let workflow = active_workflow(snapshot)?;
    Some(observe_workflow(snapshot, workflow))
}

fn observe_workflow(
    snapshot: &WorldSnapshot,
    workflow: &MainWorkflow,
) -> MainQuestExecutionSnapshot {
    let objectives: Vec<_> = workflow
        .objectives
        .iter()
        .map(|definition| {
            let current = crate::data_kb::objectives::read_current(snapshot, workflow.quest_id, definition);
            MainQuestObjectiveProgress {
                objective_id: definition.objective_id.clone(),
                kind: definition.kind.clone(),
                target_name: definition.target_name.clone(),
                current,
                required: definition.required_count,
                source: current.map(|_| {
                    match definition.binding {
                        Some(ObjectiveBinding::Inventory { .. }) => "COHERENT_INVENTORY",
                        _ => "EXACT_KILLER_CONDITION",
                    }
                    .into()
                }),
            }
        })
        .collect();
    let missing = objectives
        .iter()
        .find(|objective| objective.current.is_none());
    let (state, reason, detail) = if !snapshot.sha256_verified || !snapshot.integrity_ok {
        (
            "RECONCILE",
            "QUEST_STATE_UNKNOWN",
            "Snapshot chưa xác minh SHA/identity".into(),
        )
    } else if let Some(objective) = missing {
        (
            "BLOCKED",
            "QUEST_OBJECTIVE_UNVERIFIED",
            format!(
                "Chưa xác minh bộ đếm {} ({}) cho Task {}; không dùng 0/1 thay thế",
                objective.target_name, objective.kind, workflow.quest_id
            ),
        )
    } else {
        (
            "BLOCKED",
            "QUEST_WORKFLOW_DRAFT",
            format!(
                "Task {} đã đọc các mục tiêu; workflow chưa có bằng chứng thực thi/nhận thưởng",
                workflow.quest_id
            ),
        )
    };
    MainQuestExecutionSnapshot {
        quest_id: workflow.quest_id,
        title: workflow.title.clone(),
        branch_id: workflow.branch_id.clone(),
        workflow_version: workflow.version,
        workflow_verification: workflow.verification.clone(),
        execution_ready: workflow.execution_ready,
        state: state.into(),
        reason_code: Some(reason.into()),
        detail,
        objectives,
        next_quest_id: workflow.next_quest_id,
        observed_at_ms: snapshot.captured_at_ms,
        checkpoint_saved_at_ms: None,
    }
}

pub fn blocking_plan(snapshot: &WorldSnapshot) -> Option<crate::plugins::StepPlan> {
    let state = observe(snapshot)?;
    Some(crate::plugins::StepPlan::EscalateUnknown {
        reason_code: state.reason_code?,
        detail: state.detail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use atfarm_contracts::{ActiveMission, BagItemSnapshot};

    fn snapshot() -> WorldSnapshot {
        let mut s = crate::test_support::snapshot(741, 0x100000, true, 10_000);
        s.active_missions = vec![ActiveMission {
            mission_id: 741,
            step_id: None,
            progress_current: 0,
            progress_target: 1,
            hyperlink_payload: None,
        }];
        s.inventory_observed_at_ms = Some(s.captured_at_ms);
        s.bag_items = vec![BagItemSnapshot {
            genre: 2,
            detail: 1,
            particular: 12,
            place: 2,
            name: "Thiêu tửu".into(),
            count: 34,
            ..Default::default()
        }];
        s
    }

    #[test]
    fn independent_objectives_never_use_fallback_or_ui_stage_as_kill_count() {
        let mut s = snapshot();
        s.ktask_vars.insert(110, 3);
        let state = observe(&s).unwrap();
        assert_eq!(state.objectives[0].current, None);
        assert_eq!(state.objectives[1].current, Some(34));
        assert!(!state.execution_ready);
        assert_eq!(state.next_quest_id, Some(742));
        assert_eq!(
            state.reason_code.as_deref(),
            Some("QUEST_OBJECTIVE_UNVERIFIED")
        );
    }

    #[test]
    fn stale_partial_or_equipped_inventory_cannot_satisfy_collection() {
        let mut s = snapshot();
        s.inventory_observed_at_ms = None;
        assert_eq!(observe(&s).unwrap().objectives[1].current, None);
        s.inventory_observed_at_ms = Some(1);
        assert_eq!(observe(&s).unwrap().objectives[1].current, None);
        s.inventory_observed_at_ms = Some(s.captured_at_ms);
        s.bag_items[0].place = 1;
        assert_eq!(observe(&s).unwrap().objectives[1].current, Some(0));
    }

    #[test]
    fn next_observed_quest_keeps_unknown_kills_separate_from_legacy_progress() {
        let mut s = snapshot();
        s.task_sources.clear();
        s.active_missions.clear();
        s.pending_mission_progress = vec![742];
        let state = observe(&s).unwrap();
        assert_eq!(state.quest_id, 742);
        assert_eq!(state.objectives.len(), 1);
        assert_eq!(state.objectives[0].target_name, "Côn đồ");
        assert_eq!(state.objectives[0].required, 10);
        assert_eq!(state.objectives[0].current, None);
        assert_eq!(state.next_quest_id, None);
        assert!(!state.execution_ready);
    }

    #[test]
    fn pending_task_is_still_owned_after_provider_removes_fake_progress() {
        let mut s = snapshot();
        s.active_missions.clear();
        s.pending_mission_progress = vec![741];
        assert!(blocking_plan(&s).is_some());
        s.pending_mission_progress.clear();
        assert!(observe(&s).is_none());
    }

    #[test]
    fn catalog_rejects_duplicate_ids_and_unproved_executor_enablement() {
        let mut catalog = WorkflowCatalog::global().clone();
        catalog.workflows.push(catalog.workflows[0].clone());
        assert!(WorkflowCatalog::parse(&serde_json::to_string(&catalog).unwrap()).is_err());
        catalog.workflows.pop();
        catalog.workflows[0].execution_ready = true;
        assert!(WorkflowCatalog::parse(&serde_json::to_string(&catalog).unwrap()).is_err());
    }

    #[test]
    fn counter_binding_requires_one_exact_condition_and_trusted_snapshot() {
        let mut s = snapshot();
        let mut workflow = WorkflowCatalog::global().workflows[0].clone();
        workflow.objectives[0].binding = Some(ObjectiveBinding::KillerCondition {
            condition_index: 2,
            event_key: 99,
        });
        let condition = atfarm_contracts::KillerCondition {
            task_id: 741,
            condition_index: 2,
            event_key: 99,
            required: 20,
            current: 7,
            completed: false,
        };
        s.task_sources.push(atfarm_contracts::TaskSourceSnapshot {
            task_id: 741,
            killer_conditions: vec![condition.clone()],
            title: None,
            description: None,
            primary_grains: vec![],
            secondary_grains: vec![],
            step_id: None,
            category: None,
            target: None,
        });
        assert_eq!(
            observe_workflow(&s, &workflow).objectives[0].current,
            Some(7)
        );
        s.task_sources[0].killer_conditions[0].event_key = 98;
        assert_eq!(observe_workflow(&s, &workflow).objectives[0].current, None);
        s.task_sources[0].killer_conditions = vec![condition.clone(), condition];
        assert_eq!(observe_workflow(&s, &workflow).objectives[0].current, None);
        s.integrity_ok = false;
        let state = observe_workflow(&s, &workflow);
        assert_eq!(state.state, "RECONCILE");
        assert!(state.objectives.iter().all(|o| o.current.is_none()));
    }
}
