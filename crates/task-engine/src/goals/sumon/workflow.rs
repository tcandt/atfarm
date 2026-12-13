//! ============================================================================
//! MODULE NHIEM VU : RAM-driven Sumon workflow and bounded acknowledgements
//! FILE            : crates/task-engine/src/goals/sumon/workflow.rs
//! NGUON DOI CHIEU : rust_blueprint/01_batch1_core_leveling_rust.md root.2
//! MOC CAP DO      : 10+
//! MISSION IDS     : Sumon catalog, no screen coordinates
//! RAM ANCHORS     : ActiveMission, completed counter, contribution, KUiMsgSel
//! DIEU KIEN VAO   : Coherent session/character snapshot
//! DIEU KIEN XONG  : RAM acknowledgement; no timer-only success
//! DIEM LUU Y / FIX:
//!   - [2026-12-12] Reuse existing scheduler; no second loop or command queue.
//!
//! ============================================================================
use atfarm_contracts::{InstanceProfile, QuestAction, ScreenState, WorldSnapshot};
use atfarm_contracts::sumon::{SumonHistoryEntry, SumonPhase, SumonTelemetry};
use crate::plugins::StepPlan;
use super::daily::{self, DailyDecision};

#[derive(Debug, Clone, Default)]
pub struct WorkflowState {
    identity: Option<(u32, u64, Option<String>, Option<String>)>,
    started_at_ms: u64,
    phase: Option<SumonPhase>,
    pending: Option<PendingAck>,
    history: Vec<SumonHistoryEntry>,
    error: Option<String>,
    planned_detail: Option<String>,
    travel_method: Option<String>,
    acquisition: crate::game_api::item_acquisition::ItemAcquisition,
    warnings: Vec<atfarm_contracts::sumon::WorkflowWarning>,
}

#[derive(Debug, Clone)]
struct PendingAck {
    phase: SumonPhase,
    mission_id: Option<u32>,
    completed_before: Option<u32>,
    contribution_before: Option<u32>,
    since_ms: u64,
}

fn active(snapshot: &WorldSnapshot) -> Option<&atfarm_contracts::ActiveMission> {
    snapshot.active_missions.iter().find(|m|
        crate::missions::kht2::sect_quest::sumon_daily::is_sumon_mission_id(m.mission_id))
}

pub fn prerequisite_rule(s: &WorldSnapshot) -> Option<&'static crate::data_kb::prerequisites::QuestRule> {
    let m = active(s).filter(|m| m.progress_target > 0 && m.progress_current < m.progress_target)?;
    let name = super::resolver::mission_target_name(m.mission_id)?;
    let (_, map, _, _) = crate::data_kb::MonsterSpawnsCatalog::global().find_combat_target(
        m.mission_id, Some(&name), s.ktask_vars.get(&2951).copied()
            .filter(|&id| id > 0).map(|id| id as u32), s.map_id)?;
    crate::data_kb::prerequisites::rule(&name, map)
}

pub fn prerequisite_warnings(s: &WorldSnapshot) -> Vec<atfarm_contracts::sumon::WorkflowWarning> {
    prerequisite_rule(s).map(|rule| crate::data_kb::prerequisites::evaluate(s, &rule.requirements))
        .unwrap_or_default()
}

fn hunting_map(s: &WorldSnapshot) -> Option<u32> {
    let m = active(s).filter(|m| m.progress_target > 0 && m.progress_current < m.progress_target)?;
    let target = super::resolver::mission_target_name(m.mission_id);
    crate::data_kb::MonsterSpawnsCatalog::global().find_combat_target(m.mission_id, target.as_deref(),
        s.ktask_vars.get(&2951).copied().filter(|&id| id > 0).map(|id| id as u32),
        s.map_id).map(|(_, map, _, _)| map)
}

impl WorkflowState {
    pub fn awaiting_ack(&self) -> bool { self.pending.is_some() }

    fn matches_session(&self, s: &WorldSnapshot) -> bool {
        self.identity.as_ref().is_some_and(|identity|
            identity == &(s.pid, s.lib_base_va, s.role_name.clone(), s.sumon_server_day.clone()))
    }
    fn sync(&mut self, s: &WorldSnapshot) {
        let identity = (s.pid, s.lib_base_va, s.role_name.clone(), s.sumon_server_day.clone());
        if self.identity.as_ref() != Some(&identity) {
            *self = Self { identity:Some(identity), started_at_ms:s.captured_at_ms, ..Self::default() };
        }
    }

    pub fn plan(&mut self, s: &WorldSnapshot, profile: &InstanceProfile) -> StepPlan {
        self.sync(s);
        if s.screen != ScreenState::InGame || !s.integrity_ok || !s.sha256_verified {
            self.phase = Some(SumonPhase::SyncPlayer);
            return StepPlan::WaitObserving { reason:"SUMON_PLAYER_STATE_UNKNOWN".into(), wait_ms:250 };
        }
        if let Some(pending) = self.pending.clone() {
            let ack = match pending.phase {
                SumonPhase::VerifyAccept => active(s).is_some(),
                SumonPhase::VerifyReward => pending.mission_id.is_some_and(|id|
                    !s.active_missions.iter().any(|m| m.mission_id == id)
                    && !s.pending_mission_progress.contains(&id))
                    && daily::completed(s).zip(pending.completed_before)
                        .is_some_and(|(now, before)| now == before + 1)
                    && s.sect_contribution.zip(pending.contribution_before)
                        .is_some_and(|(now, before)| now > before),
                _ => false,
            };
            if ack {
                if pending.phase == SumonPhase::VerifyReward {
                    if let (Some(mission_id), Some(completed_counter)) = (pending.mission_id, daily::completed(s)) {
                        self.history.push(SumonHistoryEntry { mission_id, completed_counter,
                            confirmed_at_ms:s.captured_at_ms });
                        if self.history.len() > 10 { self.history.remove(0); }
                    }
                }
                self.pending = None;
            } else {
                self.phase = Some(pending.phase);
                if s.captured_at_ms.saturating_sub(pending.since_ms) >= 15_000 {
                    let code = if pending.phase == SumonPhase::VerifyReward {
                        "SUMON_REWARD_UNCONFIRMED"
                    } else { "SUMON_ACCEPT_UNCONFIRMED" };
                    self.error = Some(code.into());
                    return StepPlan::EscalateUnknown { reason_code:code.into(),
                        detail:"No bound RAM acknowledgement within 15 seconds; no repeat submission".into() };
                }
                return StepPlan::WaitObserving {
                    reason:format!("Sư Môn: {:?}", pending.phase), wait_ms:150,
                };
            }
        }
        match daily::decision(s) {
            DailyDecision::Completed => {
                self.phase = Some(SumonPhase::DailyCompleted);
                return StepPlan::Completed;
            }
            DailyDecision::Unknown(code) => {
                self.phase = Some(SumonPhase::SyncDailyCounter);
                self.error = Some(code.into());
                return StepPlan::YieldToHigherPriority;
            }
            DailyDecision::AcceptanceLimit => {
                self.phase = Some(SumonPhase::Paused);
                self.error = Some("SUMON_DAILY_ACCEPTANCE_LIMIT".into());
                return StepPlan::YieldToHigherPriority;
            }
            _ => self.error = None,
        }
        self.warnings = prerequisite_warnings(s);
        if let Some(rule) = prerequisite_rule(s) {
            use crate::data_kb::prerequisites::{self, Requirement};
            // Resolve unlock/combat conditions before any trip to an item supplier.
            if self.warnings.iter().any(|w|
                w.code != "REQUIRED_ITEM_MISSING")
            {
                self.phase = Some(SumonPhase::Paused);
                self.error = self.warnings.first().map(|w| w.code.clone());
                return StepPlan::YieldToHigherPriority;
            }
            for requirement in &rule.requirements {
                if let Requirement::Item { item, minimum } = requirement {
                    if let Some(entry) = prerequisites::items().iter().find(|e| &e.id == item) {
                        match self.acquisition.plan(s, profile, entry, *minimum) {
                            Ok(Some(plan)) => {
                                self.phase = Some(SumonPhase::ReadQuest);
                                return plan;
                            }
                            Ok(None) => {}
                            Err(warning) => {
                                self.error = Some(warning.code.clone());
                                self.warnings = vec![warning];
                                self.phase = Some(SumonPhase::Paused);
                                return StepPlan::YieldToHigherPriority;
                            }
                        }
                    } else {
                        self.phase = Some(SumonPhase::Paused);
                        self.error = Some("QUEST_STATE_UNKNOWN".into());
                        return StepPlan::YieldToHigherPriority;
                    }
                }
            }
        }
        let destination = hunting_map(s).or_else(|| s.sect_id.and_then(
            crate::missions::kht2::common::world_navigator::sect_id_to_map_id));
        if let Some(warning) = destination.and_then(|map|
            crate::missions::kht2::common::world_navigator::travel_warning(s, map))
        {
            let blocking = warning.blocking;
            self.warnings.push(warning);
            if blocking {
                self.phase = Some(SumonPhase::Paused);
                self.error = self.warnings.first().map(|w| w.code.clone());
                return StepPlan::YieldToHigherPriority;
            }
        }
        let plan = crate::missions::kht2::sect_quest::sumon_daily::plan_sumon_step(s, profile);
        self.planned_detail = Some(match &plan {
            StepPlan::WaitObserving { reason, .. } => reason.clone(),
            StepPlan::Execute(action) => format!("{action:?}"),
            other => format!("{other:?}"),
        });
        self.travel_method = match &plan {
            StepPlan::Execute(QuestAction::TriggerQuestHyperlink { payload, .. })
                if payload.starts_with("action_point:") => Some("NativeActionPoint".into()),
            StepPlan::Execute(QuestAction::NativeWalkTo { .. } | QuestAction::NativeWalkToMps { .. } | QuestAction::NativeNavigateToMps { .. }) =>
                Some("NativeWalk / terrain A*".into()),
            StepPlan::Execute(QuestAction::NativeUseItem { .. }) => Some("NativeUseItem".into()),
            _ => None,
        };
        self.phase = Some(if let Some(m) = active(s) {
            if m.progress_current >= m.progress_target && m.progress_target > 0 {
                SumonPhase::ReturnToSchool
            } else { SumonPhase::ExecuteQuest }
        } else { SumonPhase::NavigateToSchool });
        if let StepPlan::Execute(QuestAction::SelectDialogOption { option_index, .. }) = &plan {
            if let Some(kind) = s.dialog_options.get(usize::from(*option_index))
                .and_then(|label| crate::data_kb::sumon_dialogs::classify(label))
            {
                use crate::data_kb::sumon_dialogs::SumonDialogKind::*;
                let phase = match kind {
                    TurnIn if active(s).is_some_and(|m|
                        m.progress_target > 0 && m.progress_current >= m.progress_target) =>
                        Some(SumonPhase::VerifyReward),
                    Accept | AcceptTeleport if active(s).is_none() => Some(SumonPhase::VerifyAccept),
                    _ => None,
                };
                if let Some(phase) = phase {
                    self.pending = Some(PendingAck { phase, mission_id:active(s).map(|m| m.mission_id),
                        completed_before:daily::completed(s), contribution_before:s.sect_contribution,
                        since_ms:s.captured_at_ms });
                    self.phase = Some(if phase == SumonPhase::VerifyReward {
                        SumonPhase::SubmitQuest
                    } else { SumonPhase::AcceptQuest });
                }
            }
        }
        if let StepPlan::EscalateUnknown { reason_code, .. } = &plan {
            self.phase = Some(SumonPhase::Recovery);
            self.error = Some(reason_code.clone());
        }
        plan
    }

    pub fn telemetry(&self, s: &WorldSnapshot) -> SumonTelemetry {
        if self.identity.is_some() && !self.matches_session(s) {
            return Self::default().telemetry(s);
        }
        let m = active(s);
        let d = daily::decision(s);
        let phase = if s.screen != ScreenState::InGame { SumonPhase::SyncPlayer }
            else if self.pending.is_some() { self.pending.as_ref().unwrap().phase }
            else if m.is_some() {
                self.phase.unwrap_or(SumonPhase::ReadQuest)
            } else { match d {
                DailyDecision::Completed => SumonPhase::DailyCompleted,
                DailyDecision::Unknown(_) => SumonPhase::SyncDailyCounter,
                DailyDecision::AcceptanceLimit => SumonPhase::Paused,
                _ => self.phase.unwrap_or(SumonPhase::CheckActiveQuest),
            }};
        let mut warnings = prerequisite_warnings(s);
        if warnings.is_empty() && self.matches_session(s) { warnings = self.warnings.clone(); }
        let error_code = daily::acceptance_error(s).map(str::to_string).or_else(|| warnings.iter().find(|w|w.blocking).map(|w| w.code.clone()))
            .or_else(|| self.error.clone());
        let return_to = s.sect_id.and_then(|id| {
            crate::missions::kht2::common::world_navigator::sect_id_to_map_id(id).map(|map| {
                let (_, name) = crate::missions::kht2::sect_quest::sumon_daily::sect_sumon_map_and_master(id,s.branch_id);
                (map, name.to_string())
            })
        });
        let map_class = s.map_id.map(|id| {
            use crate::missions::kht2::common::universal_quest_resolver::*;
            if is_sect_hunting_map(id) {
                if return_to.as_ref().is_some_and(|(map, _)| *map == id) { "OWN_SCHOOL" } else { "OTHER_SCHOOL" }
            } else if is_capital_city_safe_map(id) { "CITY" }
            else if crate::data_kb::MonsterSpawnsCatalog::global().spawns.iter().any(|sp| sp.map_id == id) { "HUNTING" }
            else if crate::data_kb::WorldCatalogs::global().routes.iter().any(|r| r.source_map_id == id) { "INTERMEDIATE" }
            else { "UNKNOWN" }
        }).unwrap_or("UNKNOWN").to_string();
        let mapping = m.and_then(|m| crate::data_kb::quest_targets::mapping(m.mission_id));
        let destination_map = match m {
            Some(m) if m.progress_target > 1 && m.progress_current < m.progress_target => {
                let target = super::resolver::mission_target_name(m.mission_id);
                crate::data_kb::MonsterSpawnsCatalog::global().find_combat_target(
                    m.mission_id, target.as_deref(),
                    s.ktask_vars.get(&2951).copied().filter(|&id| id > 0).map(|id| id as u32),
                    s.map_id,
                ).map(|(_, map, _, _)| map)
            }
            _ => return_to.as_ref().map(|(map, _)| *map),
        };
        let phase = if warnings.iter().any(|w| w.blocking) { SumonPhase::Paused } else { phase };
        SumonTelemetry {
            phase, status_text:if phase == SumonPhase::DailyCompleted { "HOÀN THÀNH SƯ MÔN HÔM NAY 10/10".into() }
                else { error_code.clone().or_else(|| self.planned_detail.clone())
                    .unwrap_or_else(|| format!("{phase:?}")) },
            mission_id:m.map(|m| m.mission_id),
            description_label:m.and_then(|m| mapping.map(|r| r.description_label.clone())
                .or_else(|| crate::data_kb::f11::task(m.mission_id).and_then(|t| t.labels.first().cloned()))),
            actual_target_name:m.and_then(|m| super::resolver::mission_target_name(m.mission_id)),
            target_verification:mapping.map_or("CATALOG", |r| r.verification_status.as_str()).into(),
            current_count:m.map(|m| m.progress_current), required_count:m.map(|m| m.progress_target),
            accepted_today:s.sumon_daily_accepted, completed_today:daily::completed(s),
            remaining_accepts:s.sumon_daily_accepted.filter(|&v| v<=10).map(|v|10-v),
            server_day:s.sumon_server_day.clone(), reset_at_ms:s.sumon_reset_at_ms,
            reward_confirmed:if self.pending.as_ref().is_some_and(|p| p.phase == SumonPhase::VerifyReward)
                || self.history.is_empty() { None } else { Some(true) },
            return_npc:return_to.as_ref().map(|(_,npc)| npc.clone()),
            destination_map, map_class,
            travel_method:self.travel_method.clone(), elapsed_ms:self.identity.as_ref().map(|_| s.captured_at_ms.saturating_sub(self.started_at_ms)),
            retry_count:crate::missions::kht2::sect_quest::sumon_daily::get_sumon_device_state(&s.device_id).ap_travel_attempts,
            error_code, warnings, history:self.history.clone(),
        }
    }
}

pub fn telemetry(s: &WorldSnapshot) -> SumonTelemetry {
    let state = crate::missions::kht2::sect_quest::sumon_daily::get_sumon_device_state(&s.device_id);
    state.workflow.telemetry(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot() -> WorldSnapshot {
        let mut s = crate::test_support::snapshot(260, 0x100000, true, 1000);
        s.screen = ScreenState::InGame;
        s.role_name = Some("fixture-character".into());
        s.sect_id = Some(2);
        s.map_id = Some(312);
        s.sumon_daily_completed = Some(9);
        s.sumon_daily_accepted = Some(10);
        s.sect_contribution = Some(18);
        s
    }
    fn profile() -> InstanceProfile {
        InstanceProfile { schema_version:InstanceProfile::CURRENT_SCHEMA_VERSION,
            app_id:"kht2".into(), device_id:"workflow-fixture".into(), ld_index:1,
            display_name:"fixture".into(), enabled:true, tasks:vec![], extensions:serde_json::json!({}) }
    }
    #[test]
    fn reward_requires_bound_disappearance_counter_and_contribution_ack() {
        let mut s = snapshot();
        let mut state = WorkflowState::default();
        state.sync(&s);
        state.pending = Some(PendingAck { phase:SumonPhase::VerifyReward,
            mission_id:Some(1714), completed_before:Some(9),
            contribution_before:Some(18), since_ms:1000 });
        s.sumon_daily_completed = Some(10);
        assert!(matches!(state.plan(&s,&profile()), StepPlan::WaitObserving { .. }));
        assert!(state.history.is_empty());
        s.sect_contribution = Some(20);
        assert_eq!(state.plan(&s,&profile()), StepPlan::Completed);
        assert_eq!(state.history.len(),1);
        assert_eq!(state.telemetry(&s).phase, SumonPhase::DailyCompleted);
        assert_eq!(state.telemetry(&s).reward_confirmed,Some(true));
        assert_eq!(state.plan(&s,&profile()), StepPlan::Completed);
        assert_eq!(state.history.len(),1);
        s.role_name = Some("different-character".into());
        assert!(state.telemetry(&s).history.is_empty());
    }
    #[test]
    fn acceptance_timeout_never_repeats_click_and_reconnect_clears_pending() {
        let mut s = snapshot();
        let mut state = WorkflowState::default();
        state.sync(&s);
        state.pending = Some(PendingAck { phase:SumonPhase::VerifyAccept,
            mission_id:None, completed_before:Some(9), contribution_before:Some(18), since_ms:1000 });
        s.captured_at_ms=16_001;
        assert!(matches!(state.plan(&s,&profile()),StepPlan::EscalateUnknown { reason_code,.. }
            if reason_code == "SUMON_ACCEPT_UNCONFIRMED"));
        s.pid += 1;
        assert_eq!(state.plan(&s,&profile()),StepPlan::YieldToHigherPriority);
        assert!(!state.awaiting_ack());
        assert_eq!(state.telemetry(&s).map_class,"OWN_SCHOOL");
        s.map_id=Some(303);
        assert_eq!(state.telemetry(&s).map_class,"OTHER_SCHOOL");
        s.map_id=Some(100);
        assert_eq!(state.telemetry(&s).map_class,"CITY");
        s.map_id=Some(u32::MAX);
        assert_eq!(state.telemetry(&s).map_class,"UNKNOWN");
    }

    #[test]
    fn action_point_fast_ticks_exhaust_two_attempts_without_fabricating_progress() {
        use crate::missions::kht2::sect_quest::sumon_daily::{
            get_sumon_device_state, reset_sumon_device_state, plan_sumon_step,
        };
        let mut s = snapshot();
        s.device_id = "sumon-ap-fast-ticks".into();
        s.map_id = Some(300);
        s.pos_x = Some(209);
        s.pos_y = Some(218);
        s.sumon_daily_completed = Some(1);
        s.active_missions.push(atfarm_contracts::ActiveMission {
            mission_id:1714, step_id:None, progress_current:11, progress_target:30,
            hyperlink_payload:None,
        });
        let mut p = profile();
        p.device_id = s.device_id.clone();
        reset_sumon_device_state(&s.device_id);
        let initial = s.captured_at_ms;
        let mut dispatches = 0;
        for elapsed in (0..=7_000).step_by(250) {
            s.captured_at_ms = initial + elapsed;
            let plan = plan_sumon_step(&crate::test_support::with_clear_terrain(&s), &p);
            if matches!(plan, StepPlan::Execute(QuestAction::TriggerQuestHyperlink { ref payload, .. })
                if payload.starts_with("action_point:")) {
                dispatches += 1;
            }
        }
        let state = get_sumon_device_state(&s.device_id);
        assert_eq!(dispatches, 2);
        assert_eq!(state.ap_travel_last_progress_ms, initial);
        assert!(state.ap_travel_exhausted, "Fast polling must reach the route fallback");
        assert_eq!(s.active_missions[0].progress_current, 11);
        reset_sumon_device_state(&s.device_id);
    }

    #[test]
    fn telemetry_destination_tracks_hunt_then_return_without_fabricating_unknown_map() {
        let mut s = snapshot();
        s.map_id = Some(350);
        s.active_missions = vec![atfarm_contracts::ActiveMission {
            mission_id:1714, step_id:None, progress_current:11, progress_target:30,
            hyperlink_payload:None,
        }];
        let state = WorkflowState::default();
        assert_eq!(state.telemetry(&s).destination_map, Some(306));
        s.active_missions[0].progress_current = 30;
        assert_eq!(state.telemetry(&s).destination_map, Some(312));
        s.active_missions.clear();
        s.sect_id = None;
        assert_eq!(state.telemetry(&s).destination_map, None);
    }
}
