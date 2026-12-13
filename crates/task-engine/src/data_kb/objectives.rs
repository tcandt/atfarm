//! Shared objective evidence tracking. Dispatches and despawns never increment counts.
use atfarm_contracts::{
    quest_safety::{ObjectiveProgressStatus as Status, ObjectiveProgressTelemetry as Progress},
    WorldSnapshot,
};
use std::collections::BTreeMap;
use super::main_workflows::{MainWorkflow, ObjectiveBinding, ObjectiveDefinition};

/// Keep the displayed objective tied to its owner, including a suspended quest.
pub fn live_task_summary(snapshot: &WorldSnapshot) -> Option<atfarm_contracts::DeviceLiveTaskSummary> {
    let owner = crate::missions::kht2::common::combat_and_loot::current_combat_mission_id(snapshot);
    let suspended = snapshot.quest_safety.as_ref().and_then(|s| s.suspended_quest_id);
    if let Some(main) = snapshot.main_quest.as_ref().filter(|m|
        suspended == Some(m.quest_id) || owner.is_none_or(|id| id == m.quest_id))
    {
        return Some(atfarm_contracts::DeviceLiveTaskSummary {
            active_task_label: format!("{} #{}", main.title, main.quest_id),
            objective_summary: main.objectives.iter().map(|o| format!("{} ({}/{})",
                o.target_name, o.current.map_or_else(|| "UNKNOWN".into(), |n| n.to_string()),
                o.required)).collect::<Vec<_>>().join(" · "),
            live_action_text: main.detail.clone(),
        });
    }
    let id = owner?;
    let objectives: Vec<_> = snapshot.objective_progress.iter().filter(|o| o.quest_id == id).collect();
    if objectives.is_empty() { return None; }
    Some(atfarm_contracts::DeviceLiveTaskSummary {
        active_task_label: format!("NV #{id}"),
        objective_summary: objectives.iter().map(|o| format!("{} ({}/{})", o.target,
            o.observed_count.map_or_else(|| "UNKNOWN".into(), |n| n.to_string()),
            o.required_count)).collect::<Vec<_>>().join(" · "),
        live_action_text: String::new(),
    })
}

/// Re-read the exact binding from this frame; remembered/UI counts never authorize actions.
pub fn read_current(snapshot: &WorldSnapshot, quest_id: u32, objective: &ObjectiveDefinition) -> Option<u32> {
    if !snapshot.sha256_verified || !snapshot.integrity_ok { return None; }
    match objective.binding {
        Some(ObjectiveBinding::KillerCondition { condition_index, event_key }) => {
            let mut conditions = snapshot.task_sources.iter()
                .filter(|task| task.task_id == quest_id as i32)
                .flat_map(|task| &task.killer_conditions)
                .filter(|c| c.task_id == quest_id as i32
                    && c.condition_index == condition_index && c.event_key == event_key);
            let condition = conditions.next()?;
            if conditions.next().is_some() || condition.required <= 0
                || u32::try_from(condition.required).ok() != Some(objective.required_count)
                || !(0..=condition.required).contains(&condition.current)
                || condition.completed != (condition.current >= condition.required)
            { return None; }
            Some(condition.current as u32)
        }
        Some(ObjectiveBinding::Inventory { genre, detail, particular })
            if snapshot.inventory_observed_at_ms.is_some_and(|at|
                at <= snapshot.captured_at_ms && snapshot.captured_at_ms - at <= 2_000) =>
        {
            snapshot.bag_items.iter().filter(|item| item.place == 2
                && item.genre == genre && item.detail == detail && item.particular == particular
                && crate::goals::sumon::resolver::exact_name_matches(&item.name, &objective.target_name))
                .try_fold(0u32, |sum, item| sum.checked_add(item.count))
        }
        _ => None,
    }
}

fn pending_kill<'a>(snapshot: &WorldSnapshot, workflow: &'a MainWorkflow)
    -> Result<&'a ObjectiveDefinition, String>
{
    if snapshot.pk_mode != Some(atfarm_contracts::PkMode::LuyenCong) {
        return Err("TRAINING_MODE_REQUIRED".into());
    }
    let mut kills = workflow.objectives.iter().filter(|o| o.kind == "KILL")
        .map(|o| read_current(snapshot, workflow.quest_id, o).map(|n| (o, n))
            .ok_or_else(|| "QUEST_OBJECTIVE_UNVERIFIED".to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    kills.retain(|(o, n)| *n < o.required_count);
    if kills.len() != 1 {
        return Err(if kills.is_empty() { "QUEST_OBJECTIVE_COMPLETE" }
            else { "QUEST_OBJECTIVE_AMBIGUOUS" }.into());
    }
    let objective = kills[0].0;
    if objective.combat_entity.is_none() { return Err("QUEST_TARGET_ID_UNVERIFIED".into()); }
    Ok(objective)
}

pub fn validate_combat_objective(snapshot: &WorldSnapshot, workflow: &MainWorkflow) -> Result<(), String> {
    pending_kill(snapshot, workflow).map(|_| ())
}

/// Final dispatch check applies even when an old lock or another quest supplied the name.
pub fn validate_quest_target(snapshot: &WorldSnapshot, id: u32, index: Option<i32>) -> Result<(), String> {
    let Some(workflow) = workflow_for_action(snapshot)? else { return Ok(()); };
    validate_bound_target(snapshot, workflow, id, index)
}

fn workflow_for_action(snapshot: &WorldSnapshot) -> Result<Option<&'static MainWorkflow>, String> {
    let catalog = super::main_workflows::WorkflowCatalog::global();
    if let Some(id) = crate::missions::kht2::common::combat_and_loot::current_combat_mission_id(snapshot) {
        // Observing a paused world quest does not make it owner of Sư Môn's lock.
        // Other goal owners retain their existing primitive checks.
        return Ok(catalog.find(id));
    }
    let candidates: Vec<_> = catalog.workflows.iter().filter(|workflow|
        snapshot.task_sources.iter().any(|t| t.task_id == workflow.quest_id as i32)
            || snapshot.active_missions.iter().any(|t| t.mission_id == workflow.quest_id)
            || snapshot.pending_mission_progress.contains(&workflow.quest_id)).collect();
    if candidates.len() > 1 { return Err("QUEST_OBJECTIVE_AMBIGUOUS".into()); }
    Ok(candidates.first().copied())
}

fn validate_bound_target(snapshot: &WorldSnapshot, workflow: &MainWorkflow, id: u32, index: Option<i32>)
    -> Result<(), String>
{
    let objective = pending_kill(snapshot, workflow)?;
    let entity = objective.combat_entity.as_ref().ok_or("QUEST_TARGET_ID_UNVERIFIED")?;
    snapshot.nearby_monsters.iter().find(|m| m.npc_id == id && id != 0
        && m.npc_index > 0 && index.is_none_or(|i| i == m.npc_index)
        && m.kind == 0 && m.hp > 0 && Some(m.map_id) == snapshot.map_id
        && m.template_key == Some(entity.template_key)
        && crate::goals::sumon::resolver::exact_name_matches(&m.name, &objective.target_name))
        .map(|_| ()).ok_or_else(|| "QUEST_TARGET_ID_MISMATCH".into())
}

/// Main-quest pickup is restricted to an unfinished, typed item objective.
pub fn validate_quest_pickup(snapshot: &WorldSnapshot, id: u32, index: i32) -> Result<(), String> {
    let Some(workflow) = workflow_for_action(snapshot)? else { return Ok(()); };
    let item = snapshot.ground_items.iter().find(|item| item.obj_id == id && id != 0
        && item.obj_index == index && index > 0 && Some(item.map_id) == snapshot.map_id
        && item.kind != 5).ok_or("QUEST_ITEM_ID_MISMATCH")?;
    let matches = workflow.objectives.iter().filter(|o| o.kind == "COLLECT").filter(|o| {
        let Some(ObjectiveBinding::Inventory { genre, detail, particular }) = o.binding else { return false; };
        item.genre == genre && item.detail == detail && item.particular == particular
            && crate::goals::sumon::resolver::exact_name_matches(&item.name, &o.target_name)
            && read_current(snapshot, workflow.quest_id, o).is_some_and(|n| n < o.required_count)
    }).count();
    if matches == 1 { Ok(()) } else { Err("QUEST_ITEM_NOT_REQUIRED".into()) }
}

type ObjectiveKey = (u32, String, String, String, u32);
type TrackerIdentity = (String, u32, u64, Option<u32>, Option<String>);

fn key(value: &Progress) -> ObjectiveKey {
    (value.quest_id, value.objective_id.clone(), value.objective_type.clone(),
        value.target.clone(), value.required_count)
}

fn annotate_observations(snapshot: &WorldSnapshot, value: &mut Progress) {
    if value.objective_type != "KILL" || !snapshot.sha256_verified || !snapshot.integrity_ok {
        return;
    }
    // Label/count similarity is only a search aid. It cannot create a task or
    // acceptance-epoch binding, choose the last line, or override a RAM counter.
    value.observation_refs = snapshot.quest_progress_observations.iter()
        .filter(|o| o.source == "PINNED_GAME_HISTORY"
            && snapshot.captured_at_ms.checked_sub(o.captured_at_ms).is_some_and(|age| age <= 2_000)
            && o.reported_required == value.required_count
            && o.reported_current <= o.reported_required
            && crate::goals::sumon::resolver::exact_name_matches(&o.target, &value.target))
        .map(|o| o.evidence_id.clone()).collect();
    if !value.observation_refs.is_empty() && value.status == Status::Unknown {
        value.status = Status::UnboundProgress;
        value.unknown_reason = Some("HISTORY_TASK_AND_ACCEPTANCE_EPOCH_UNBOUND".into());
    }
}

#[derive(Default)]
pub struct ObjectiveTracker {
    identity: Option<TrackerIdentity>,
    confirmed: BTreeMap<ObjectiveKey, (u32, u64)>,
}

impl ObjectiveTracker {
    pub fn observe(&mut self, snapshot: &mut WorldSnapshot) {
        if !snapshot.sha256_verified || !snapshot.integrity_ok {
            self.identity = None;
            self.confirmed.clear();
            snapshot.objective_progress.clear();
            return;
        }
        let identity = (snapshot.device_id.clone(), snapshot.pid, snapshot.lib_base_va,
            snapshot.self_npc_id, snapshot.role_name.clone());
        if self.identity.as_ref() != Some(&identity) {
            self.confirmed.clear();
            self.identity = Some(identity);
        }
        let mut progress = Vec::new();
        if let Some(main) = &snapshot.main_quest {
            for o in &main.objectives {
                let mut value = Progress {
                    quest_id: main.quest_id, objective_id: o.objective_id.clone(),
                    objective_type: o.kind.clone(), target: o.target_name.clone(),
                    required_count: o.required, observed_count: o.current,
                    last_confirmed_count: None, observed_ui_count: None,
                    status: Status::Unknown, evidence_source: o.source.clone(),
                    updated_at_ms: None, unknown_reason: None,
                    observation_refs: Vec::new(),
                };
                self.confirm(&mut value, snapshot.captured_at_ms);
                annotate_observations(snapshot, &mut value);
                progress.push(value);
            }
        }
        // Existing Sư Môn typed decoder remains the single authority for its counters.
        for mission in &snapshot.active_missions {
            if snapshot.main_quest.as_ref().is_some_and(|m| m.quest_id == mission.mission_id) { continue; }
            if !crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(mission.mission_id) {
                continue;
            }
            let Some(target) = super::MonsterSpawnsCatalog::global().quest_target_label(mission.mission_id) else { continue; };
            let count = super::progress::mission_progress(snapshot, mission.mission_id);
            let mut value = Progress {
                quest_id: mission.mission_id, objective_id: "kill".into(),
                objective_type: "KILL".into(), target: target.to_string(),
                required_count: count.map_or(mission.progress_target, |(_, n)| n),
                observed_count: count.map(|(n, _)| n), last_confirmed_count: None,
                observed_ui_count: None, status: Status::Unknown,
                evidence_source: count.map(|_| "TYPED_MISSION_PROGRESS".into()),
                updated_at_ms: None, unknown_reason: None,
                observation_refs: Vec::new(),
            };
            self.confirm(&mut value, snapshot.captured_at_ms);
            if super::progress::mission_progress_conflict(snapshot, mission.mission_id) {
                value.observed_count = None;
                value.status = Status::Conflict;
                value.unknown_reason = Some("AUTHORITATIVE_SOURCES_DISAGREE".into());
            }
            progress.push(value);
        }
        let active: Vec<_> = progress.iter().map(key).collect();
        self.confirmed.retain(|key, _| active.contains(key));
        if let Some(main) = &mut snapshot.main_quest {
            for objective in &mut main.objectives {
                if let Some(o) = progress.iter().find(|o|
                    o.quest_id == main.quest_id && o.objective_id == objective.objective_id)
                {
                    objective.current = o.observed_count;
                    if o.status == Status::Conflict {
                        main.state = "RECONCILE".into();
                        main.reason_code = Some("QUEST_PROGRESS_CONFLICT".into());
                        main.detail = "Nguồn tiến độ mâu thuẫn; chưa cho phép thực thi".into();
                    }
                }
            }
        }
        snapshot.objective_progress = progress;
    }

    /// Supports all objective kinds. The caller supplies a counter only from an
    /// exact authoritative binding; UI observations remain a separate channel.
    pub(crate) fn confirm(&mut self, value: &mut Progress, at_ms: u64) {
        let key = key(value);
        let previous = self.confirmed.get(&key).copied();
        value.last_confirmed_count = previous.map(|p| p.0);
        value.updated_at_ms = previous.map(|p| p.1);
        if value.required_count == 0 || !matches!(value.objective_type.as_str(),
            "KILL" | "COLLECT" | "BUY" | "CRAFT" | "TALK" | "ESCORT" | "USE_ITEM" | "QUEST_COMPLETION")
        {
            value.observed_count = None;
            value.status = Status::Unknown;
            value.unknown_reason = Some("OBJECTIVE_BINDING_UNSUPPORTED".into());
            return;
        }
        match (value.observed_count, value.evidence_source.as_deref()) {
            (Some(_), Some("OBSERVED_UI" | "MANUAL_QA")) => {
                value.observed_ui_count = value.observed_count.take();
                value.status = Status::ObservedProgress;
                value.unknown_reason = Some("UI_OBSERVATION_NOT_RUNTIME_AUTHORITY".into());
            }
            (Some(count), Some("COHERENT_INVENTORY" | "EXACT_KILLER_CONDITION"
                | "TYPED_MISSION_PROGRESS" | "EXACT_GAME_ACK")) => {
                if previous.is_some_and(|(_, before)| at_ms < before) {
                    value.observed_count = None;
                    value.status = Status::StaleProgress;
                    value.unknown_reason = Some("OUT_OF_ORDER_OBSERVATION".into());
                } else if value.objective_type != "COLLECT"
                    && (count > value.required_count || previous.is_some_and(|(n, _)| count < n))
                {
                    value.observed_count = None;
                    value.status = Status::Conflict;
                    value.unknown_reason = Some("COUNTER_CONFLICT_RECONCILE_REQUIRED".into());
                } else {
                    self.confirmed.insert(key, (count, at_ms));
                    value.last_confirmed_count = Some(count);
                    value.updated_at_ms = Some(at_ms);
                    value.status = Status::VerifiedProgress;
                }
            }
            _ => {
                value.observed_count = None;
                value.status = if previous.is_some() { Status::StaleProgress }
                    else if value.observed_ui_count.is_some() { Status::ObservedProgress } else { Status::Unknown };
                value.unknown_reason = Some("AUTHORITATIVE_COUNTER_NOT_READ".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(count: Option<u32>) -> Progress {
        Progress {
            quest_id: 742, objective_id: "kill".into(), objective_type: "KILL".into(),
            target: "Côn đồ".into(), required_count: 10, observed_count: count,
            last_confirmed_count: None, observed_ui_count: None, status: Status::Unknown,
            evidence_source: Some("EXACT_KILLER_CONDITION".into()),
            updated_at_ms: None, unknown_reason: None,
            observation_refs: Vec::new(),
        }
    }

    fn bound_fixture() -> (WorldSnapshot, MainWorkflow) {
        let mut snapshot = crate::test_support::snapshot(742, 0x100000, true, 10_000);
        snapshot.map_id = Some(205);
        snapshot.pk_mode = Some(atfarm_contracts::PkMode::LuyenCong);
        let mut workflow = super::super::main_workflows::WorkflowCatalog::global().find(742).unwrap().clone();
        workflow.objectives[0].binding = Some(ObjectiveBinding::KillerCondition { condition_index: 2, event_key: 99 });
        snapshot.task_sources = vec![atfarm_contracts::TaskSourceSnapshot {
            task_id: 742, title: None, description: None, primary_grains: vec![], secondary_grains: vec![],
            step_id: None, category: None, target: None,
            killer_conditions: vec![atfarm_contracts::KillerCondition {
                task_id: 742, condition_index: 2, event_key: 99, required: 10, current: 1, completed: false,
            }],
        }];
        snapshot.nearby_monsters = vec![atfarm_contracts::MonsterSnapshot {
            npc_id: 44, npc_index: 7, kind: 0, template_key: Some(225986018), name: "Côn đồ".into(),
            map_id: 205, hp: 115, hp_max: 115, ..Default::default()
        }];
        (snapshot, workflow)
    }

    #[test]
    fn main_summary_never_borrows_another_quests_counter_or_target_name() {
        let (mut s, _) = bound_fixture();
        s.main_quest = crate::goals::main_quest::execution::observe(&s);
        s.target_monster_name = Some("Hủ thi".into());
        s.objective_progress = vec![sample(Some(11))];
        s.objective_progress[0].quest_id = 1714;
        s.objective_progress[0].target = "Hủ thi".into();
        s.objective_progress[0].required_count = 30;
        let summary = live_task_summary(&s).unwrap();
        assert!(summary.active_task_label.contains("#742"));
        assert!(summary.objective_summary.contains("UNKNOWN/10"));
        assert!(!summary.objective_summary.contains("Hủ thi"));
        assert!(!summary.objective_summary.contains("11/30"));
    }

    #[test]
    fn typed_counter_reads_one_two_ten_and_stops_on_completion_without_incrementing() {
        let (mut s, workflow) = bound_fixture();
        for count in [1, 2, 10] {
            let c = &mut s.task_sources[0].killer_conditions[0];
            c.current = count;
            c.completed = count == 10;
            assert_eq!(read_current(&s, 742, &workflow.objectives[0]), Some(count as u32));
            assert_eq!(validate_bound_target(&s, &workflow, 44, Some(7)).is_ok(), count < 10);
        }
        s.map_id = Some(200);
        assert_eq!(read_current(&s, 742, &workflow.objectives[0]), Some(10));
        s.task_sources.clear();
        assert_eq!(read_current(&s, 742, &workflow.objectives[0]), None);
        assert!(validate_bound_target(&s, &workflow, 44, Some(7)).is_err());
    }

    #[test]
    fn same_name_wrong_template_players_carts_and_reused_slots_are_rejected() {
        let (s, workflow) = bound_fixture();
        assert!(validate_bound_target(&s, &workflow, 44, Some(7)).is_ok());
        for change in 0..8 {
            let mut bad = s.clone();
            let mob = &mut bad.nearby_monsters[0];
            match change {
                0 => mob.template_key = Some(999),
                1 => mob.template_key = None,
                2 => mob.kind = 5,
                3 => mob.kind = 6,
                4 => mob.npc_id = 45,
                5 => mob.npc_index = 8,
                6 => mob.map_id = 200,
                _ => mob.name = "Tiêu xa".into(),
            }
            assert!(validate_bound_target(&bad, &workflow, 44, Some(7)).is_err(), "{change}");
        }
        assert!(validate_quest_target(&s, 44, Some(7)).is_err(), "real catalog has no verified counter binding");
    }

    #[test]
    fn task_condition_event_required_and_completion_must_agree() {
        let (s, workflow) = bound_fixture();
        for change in 0..7 {
            let mut bad = s.clone();
            let c = &mut bad.task_sources[0].killer_conditions[0];
            match change {
                0 => c.task_id = 743,
                1 => c.condition_index = 3,
                2 => c.event_key = 100,
                3 => c.required = 11,
                4 => c.current = -1,
                5 => c.completed = true,
                _ => {
                    let duplicate = c.clone();
                    bad.task_sources[0].killer_conditions.push(duplicate);
                }
            }
            assert_eq!(read_current(&bad, 742, &workflow.objectives[0]), None, "{change}");
        }
    }

    #[test]
    fn collection_requires_exact_item_tuple_fresh_inventory_and_unfinished_count() {
        let (mut s, _) = bound_fixture();
        s.task_sources[0].task_id = 741;
        s.inventory_observed_at_ms = Some(s.captured_at_ms);
        s.ground_items = vec![atfarm_contracts::GroundItemSnapshot {
            obj_id: 101, obj_index: 4, kind: 2, genre: 2, detail: 1, particular: 12,
            name: "Thiêu tửu".into(), map_id: 205, ..Default::default()
        }];
        assert!(validate_quest_pickup(&s, 101, 4).is_ok());
        s.ground_items[0].particular = 13;
        assert!(validate_quest_pickup(&s, 101, 4).is_err());
        s.ground_items[0].particular = 12;
        s.inventory_observed_at_ms = None;
        assert!(validate_quest_pickup(&s, 101, 4).is_err());
        s.inventory_observed_at_ms = Some(s.captured_at_ms);
        s.bag_items = vec![atfarm_contracts::BagItemSnapshot {
            genre: 2, detail: 1, particular: 12, place: 2, count: 10, name: "Thiêu tửu".into(), ..Default::default()
        }];
        assert!(validate_quest_pickup(&s, 101, 4).is_err());
        s.task_sources[0].task_id = 742;
        assert!(validate_quest_pickup(&s, 101, 4).is_err(), "kill-only task accepts no quest drops");
    }

    #[test]
    fn unknown_zero_one_complete_stale_and_conflict_are_distinct() {
        let mut tracker = ObjectiveTracker::default();
        let mut unknown = sample(None);
        tracker.confirm(&mut unknown, 100);
        assert_eq!(unknown.observed_count, None);
        assert_eq!(unknown.status, Status::Unknown);
        for (count, state) in [(0, Status::VerifiedProgress), (1, Status::VerifiedProgress), (10, Status::VerifiedProgress)] {
            let mut value = sample(Some(count));
            tracker.confirm(&mut value, 200 + u64::from(count));
            assert_eq!(value.status, state);
            assert_eq!(value.last_confirmed_count, Some(count));
        }
        let mut stale = sample(None);
        tracker.confirm(&mut stale, 300);
        assert_eq!(stale.status, Status::StaleProgress);
        assert_eq!(stale.observed_count, None);
        assert_eq!(stale.last_confirmed_count, Some(10));
        let mut conflict = sample(Some(1));
        tracker.confirm(&mut conflict, 400);
        assert_eq!(conflict.status, Status::Conflict);
        assert_eq!(conflict.observed_count, None);
        assert_eq!(conflict.last_confirmed_count, Some(10));
    }

    #[test]
    fn ui_observation_and_attack_dispatch_never_grant_counter_authority() {
        let mut tracker = ObjectiveTracker::default();
        for source in ["OBSERVED_UI", "MANUAL_QA", "ATTACK_DISPATCH", "NPC_DESPAWN", ""] {
            let mut value = sample(Some(1));
            value.evidence_source = Some(source.into());
            tracker.confirm(&mut value, 100);
            assert_eq!(value.last_confirmed_count, None);
            assert_eq!(value.observed_count, None);
            if source == "OBSERVED_UI" || source == "MANUAL_QA" {
                assert_eq!(value.observed_ui_count, Some(1));
                assert_eq!(value.status, Status::ObservedProgress);
            }
        }
    }

    #[test]
    fn different_quest_objective_target_and_requirement_never_share_progress() {
        let mut tracker = ObjectiveTracker::default();
        let mut first = sample(Some(8));
        tracker.confirm(&mut first, 100);
        for change in 0..4 {
            let mut other = sample(None);
            match change {
                0 => other.quest_id = 741,
                1 => other.objective_id = "second".into(),
                2 => other.target = "Lưu Manh".into(),
                _ => other.required_count = 20,
            }
            tracker.confirm(&mut other, 200);
            assert_eq!(other.last_confirmed_count, None);
        }
    }

    #[test]
    fn same_name_two_objectives_and_collection_remain_independent() {
        let mut tracker = ObjectiveTracker::default();
        for kind in ["KILL", "COLLECT", "BUY", "CRAFT", "TALK", "ESCORT", "USE_ITEM", "QUEST_COMPLETION"] {
            let mut value = sample(Some(1));
            value.objective_type = kind.into();
            tracker.confirm(&mut value, 100);
            assert_eq!(value.status, Status::VerifiedProgress);
            let mut other = value.clone();
            other.objective_id = "other".into();
            other.observed_count = None;
            tracker.confirm(&mut other, 200);
            assert_eq!(other.last_confirmed_count, None);
        }
        let mut collect = sample(Some(34));
        collect.quest_id = 741;
        collect.objective_type = "COLLECT".into();
        collect.target = "Thiêu tửu".into();
        collect.evidence_source = Some("COHERENT_INVENTORY".into());
        tracker.confirm(&mut collect, 300);
        assert_eq!(collect.status, Status::VerifiedProgress);
    }

    #[test]
    fn character_switch_drops_cached_confirmations() {
        let mut tracker = ObjectiveTracker::default();
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.role_name = Some("fixture-a".into());
        tracker.observe(&mut s);
        let mut value = sample(Some(1));
        tracker.confirm(&mut value, s.captured_at_ms);
        s.role_name = Some("fixture-b".into());
        tracker.observe(&mut s);
        value.observed_count = None;
        tracker.confirm(&mut value, s.captured_at_ms + 1);
        assert_eq!(value.last_confirmed_count, None);
        value.observed_count = Some(2);
        tracker.confirm(&mut value, s.captured_at_ms + 2);
        s.self_npc_id = Some(55);
        tracker.observe(&mut s);
        value.observed_count = None;
        tracker.confirm(&mut value, s.captured_at_ms + 3);
        assert_eq!(value.last_confirmed_count, None);
        value.observed_count = Some(3);
        tracker.confirm(&mut value, s.captured_at_ms + 4);
        s.integrity_ok = false;
        tracker.observe(&mut s);
        value.observed_count = None;
        tracker.confirm(&mut value, s.captured_at_ms + 5);
        assert_eq!(value.last_confirmed_count, None);
    }

    #[test]
    fn exact_killer_and_packed_counter_disagreement_blocks_the_same_task() {
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.active_missions = vec![atfarm_contracts::ActiveMission {
            mission_id: 1702, step_id: None, progress_current: 0,
            progress_target: 30, hyperlink_payload: None,
        }];
        s.ktask_vars.insert(2968, 1702);
        s.ktask_vars.insert(3288, 1 << 16 | 30 << 8 | 1);
        s.task_sources = vec![atfarm_contracts::TaskSourceSnapshot {
            task_id: 1702, title: None, description: None, primary_grains: vec![],
            secondary_grains: vec![], step_id: None, category: None, target: None,
            killer_conditions: vec![atfarm_contracts::KillerCondition {
                task_id: 1702, condition_index: 0, event_key: 99,
                required: 30, current: 2, completed: false,
            }],
        }];
        assert_eq!(super::super::progress::mission_progress(&s, 1702), None);
        let mut tracker = ObjectiveTracker::default();
        tracker.observe(&mut s);
        assert_eq!(s.objective_progress[0].status, Status::Conflict);
        assert_eq!(s.objective_progress[0].observed_count, None);
        s.task_sources[0].killer_conditions[0].current = 1;
        tracker.observe(&mut s);
        assert_eq!(s.objective_progress[0].status, Status::VerifiedProgress);
        assert_eq!(s.objective_progress[0].observed_count, Some(1));
    }

    #[test]
    fn npc_support_quest_never_becomes_a_sumon_kill_objective() {
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.active_missions = vec![atfarm_contracts::ActiveMission {
            mission_id: 756, step_id: None, progress_current: 0,
            progress_target: 1, hyperlink_payload: None,
        }];
        s.main_quest = None;
        ObjectiveTracker::default().observe(&mut s);
        assert!(s.objective_progress.is_empty());
    }

    #[test]
    fn history_is_candidate_evidence_and_never_selects_latest_or_max_counter() {
        use atfarm_contracts::quest_safety::QuestProgressObservation;
        let (mut s, _) = bound_fixture();
        s.main_quest = crate::goals::main_quest::execution::observe(&s);
        s.quest_progress_observations = [1, 10, 3].into_iter().map(|n| QuestProgressObservation {
            evidence_id: format!("test-history-{n}"), source: "PINNED_GAME_HISTORY".into(),
            target: "Côn đồ".into(), reported_current: n, reported_required: 10,
            captured_at_ms: s.captured_at_ms, received_at_ms: None, quest_id: None,
            objective_id: None, target_template_key: None, quest_epoch: None,
        }).collect();
        let mut tracker = ObjectiveTracker::default();
        tracker.observe(&mut s);
        let o = &s.objective_progress[0];
        assert_eq!(o.status, Status::UnboundProgress);
        assert_eq!(o.observation_refs.len(), 3);
        assert_eq!((o.observed_count, o.observed_ui_count, o.last_confirmed_count), (None, None, None));
        assert_eq!(s.main_quest.as_ref().unwrap().objectives[0].current, None);
        assert!(!s.main_quest.as_ref().unwrap().execution_ready);
        assert!(validate_quest_target(&s, 44, Some(7)).is_err());
        s.captured_at_ms += 2_001;
        tracker.observe(&mut s);
        assert!(s.objective_progress[0].observation_refs.is_empty());
        for observation in &mut s.quest_progress_observations {
            observation.captured_at_ms = s.captured_at_ms;
        }
        s.map_id = Some(200);
        tracker.observe(&mut s);
        assert_eq!(s.objective_progress[0].observed_count, None);
        s.quest_progress_observations.clear(); // Eviction is not a reset to zero.
        tracker.observe(&mut s);
        assert_eq!(s.objective_progress[0].status, Status::Unknown);
        assert_eq!(s.objective_progress[0].last_confirmed_count, None);
        s.main_quest.as_mut().unwrap().quest_id = 743;
        tracker.observe(&mut s);
        assert!(s.objective_progress[0].observation_refs.is_empty());
    }
}
