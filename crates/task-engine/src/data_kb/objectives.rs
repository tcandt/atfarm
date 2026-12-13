//! Shared objective evidence tracking. Dispatches and despawns never increment counts.
use atfarm_contracts::{
    quest_safety::{ObjectiveProgressStatus as Status, ObjectiveProgressTelemetry as Progress},
    WorldSnapshot,
};
use std::collections::BTreeMap;

type ObjectiveKey = (u32, String, String, String, u32);

fn key(value: &Progress) -> ObjectiveKey {
    (value.quest_id, value.objective_id.clone(), value.objective_type.clone(),
        value.target.clone(), value.required_count)
}

#[derive(Default)]
pub struct ObjectiveTracker {
    identity: Option<(String, u32, u64, Option<String>)>,
    confirmed: BTreeMap<ObjectiveKey, (u32, u64)>,
}

impl ObjectiveTracker {
    pub fn observe(&mut self, snapshot: &mut WorldSnapshot) {
        let identity = (snapshot.device_id.clone(), snapshot.pid, snapshot.lib_base_va, snapshot.role_name.clone());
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
                };
                self.confirm(&mut value, snapshot.captured_at_ms);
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
                value.status = Status::ObservedUi;
                value.unknown_reason = Some("UI_OBSERVATION_NOT_RUNTIME_AUTHORITY".into());
            }
            (Some(count), Some("COHERENT_INVENTORY" | "EXACT_KILLER_CONDITION"
                | "TYPED_MISSION_PROGRESS" | "EXACT_GAME_ACK")) => {
                if previous.is_some_and(|(_, before)| at_ms < before) {
                    value.observed_count = None;
                    value.status = Status::Stale;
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
                    value.status = if count >= value.required_count { Status::Complete } else { Status::Verified };
                }
            }
            _ => {
                value.observed_count = None;
                value.status = if previous.is_some() { Status::Stale }
                    else if value.observed_ui_count.is_some() { Status::ObservedUi } else { Status::NotRead };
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
        }
    }

    #[test]
    fn unknown_zero_one_complete_stale_and_conflict_are_distinct() {
        let mut tracker = ObjectiveTracker::default();
        let mut unknown = sample(None);
        tracker.confirm(&mut unknown, 100);
        assert_eq!(unknown.observed_count, None);
        assert_eq!(unknown.status, Status::NotRead);
        for (count, state) in [(0, Status::Verified), (1, Status::Verified), (10, Status::Complete)] {
            let mut value = sample(Some(count));
            tracker.confirm(&mut value, 200 + u64::from(count));
            assert_eq!(value.status, state);
            assert_eq!(value.last_confirmed_count, Some(count));
        }
        let mut stale = sample(None);
        tracker.confirm(&mut stale, 300);
        assert_eq!(stale.status, Status::Stale);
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
                assert_eq!(value.status, Status::ObservedUi);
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
            assert_eq!(value.status, Status::Verified);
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
        assert_eq!(collect.status, Status::Complete);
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
        assert_eq!(s.objective_progress[0].status, Status::Verified);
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
}
