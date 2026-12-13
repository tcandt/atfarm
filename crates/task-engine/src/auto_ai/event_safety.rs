//! ============================================================================
//! MODULE NHIEM VU : Event-aware safety interrupt and recovery
//! FILE            : crates/task-engine/src/auto_ai/event_safety.rs
//! NGUON DOI CHIEU : Existing Vận Tiêu route gate; operator policy 2026-12-13
//! MOC CAP DO      : All supported quests
//! MISSION IDS     : Catalog-driven
//! RAM ANCHORS     : Pinned WorldSnapshot, exact event dialog, provider server clock
//! DIEU KIEN VAO   : Event-active, imminent or unresolved affected map
//! DIEU KIEN XONG  : Safe-map ACK, 180 seconds, training ACK and event clearance
//! DIEM LUU Y / FIX:
//!   - [2026-12-13] No PK faction selection; no Windows-clock clearance.
//!
//! ============================================================================
use crate::{data_kb::events::{self, EventCatalog, EventStatus}, plugins::StepPlan};
use atfarm_contracts::{
    quest_safety::{EventRecoveryCheckpoint, QuestSafetyTelemetry},
    InstanceUtilityConfig, PkMode, QuestAction, WorldSnapshot,
};
use crate::missions::kht2::common::world_navigator::{WorldCatalogs, plan_walk_mps};

fn safe_point(rule: &events::EventRule, map: u32) -> Option<(atfarm_contracts::MpsCoord, u32)> {
    let destination = rule.safe_destinations.iter().find(|d| d.map_id == map)?;
    let npc = WorldCatalogs::global().find_npc_on_map(map, &destination.npc_anchor)?;
    Some((atfarm_contracts::MpsCoord { x: npc.x_mps, y: npc.y_mps },
        destination.arrival_radius_mps))
}

fn at_safe_point(rule: &events::EventRule, snapshot: &WorldSnapshot) -> bool {
    let Some(map) = snapshot.map_id else { return false; };
    if !rule.safe_maps.contains(&map) { return false; }
    if rule.safe_destinations.is_empty() { return true; }
    let Some((target, radius)) = safe_point(rule, map) else { return false; };
    snapshot.position_mps.is_some_and(|p| {
        let dx = i64::from(p.x) - i64::from(target.x);
        let dy = i64::from(p.y) - i64::from(target.y);
        dx*dx + dy*dy <= i64::from(radius).pow(2)
    })
}

fn nearest_safe_map(rule: &events::EventRule, snapshot: &WorldSnapshot) -> Option<u32> {
    let world = WorldCatalogs::global();
    rule.safe_maps.iter().copied().filter(|map|
        rule.safe_destinations.is_empty() || safe_point(rule, *map).is_some())
        .filter_map(|map| if snapshot.map_id == Some(map) { Some((0, map)) }
            else { world.find_shortest_path_for_snapshot(snapshot, map, true, &[])
                .map(|(cost, _)| (cost, map)) })
        .min().map(|(_, map)| map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_kb::events::tests::{catalog, clock};

    fn field() -> WorldSnapshot {
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.screen = atfarm_contracts::ScreenState::InGame;
        s.map_id = Some(205);
        s.pk_mode = Some(PkMode::Fight);
        s.pending_mission_progress = vec![742];
        s.main_quest = crate::goals::main_quest::execution::observe(&s);
        s
    }

    fn enter_safe_point(s: &mut WorldSnapshot) {
        s.map_id = Some(200);
        s.position_mps = safe_point(&EventCatalog::global().events[0], 200).map(|(p, _)| p);
    }

    #[test]
    fn event_starts_in_field_saves_quest_and_blocks_combat() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        clock(&mut s, "2026-12-12T09:00:00+07:00");
        session.observe_catalog(&mut s, &catalog());
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "RETURNING_TO_SAFETY");
        assert_eq!(session.checkpoint.suspended_quest_id, Some(742));
        s.pk_mode = Some(PkMode::LuyenCong);
        assert!(crate::game_api::validate_world_action(&s, &QuestAction::NativeBasicAttack).is_err());
        assert!(crate::game_api::validate_world_action(&s,
            &QuestAction::SetPkMode { mode: PkMode::LuyenCong }).is_err());
        assert_eq!(s.main_quest.as_ref().unwrap().state, "RETURNING_TO_SAFETY");
    }

    #[test]
    fn safe_arrival_waits_180_seconds_one_mode_request_ack_and_event_end() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        let c = catalog();
        clock(&mut s, "2026-12-12T09:00:00+07:00");
        session.observe_catalog(&mut s, &c);
        enter_safe_point(&mut s);
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().cooldown_remaining_seconds, Some(180));
        s.captured_at_ms += 179_000;
        clock(&mut s, "2026-12-12T09:02:59+07:00");
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().cooldown_remaining_seconds, Some(1));
        assert!(matches!(session.plan(&s, &Default::default()), Some(StepPlan::WaitObserving { .. })));
        s.captured_at_ms += 1000;
        clock(&mut s, "2026-12-12T09:03:00+07:00");
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "WAITING_TRAINING_ACK");
        assert!(matches!(session.plan(&s, &Default::default()),
            Some(StepPlan::Execute(QuestAction::SetPkMode { mode: PkMode::LuyenCong }))));
        session.observe_catalog(&mut s, &c);
        assert!(matches!(session.plan(&s, &Default::default()), Some(StepPlan::WaitObserving { .. })));
        let mut no_ack = s.clone();
        no_ack.captured_at_ms += 5000;
        assert!(matches!(session.plan(&no_ack, &Default::default()),
            Some(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "TRAINING_MODE_ACK_TIMEOUT"));
        s.pk_mode = Some(PkMode::LuyenCong);
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "WAITING_EVENT_END");
        assert!(session.plan(&s, &Default::default()).is_some());
        s.captured_at_ms += 7_020_000;
        clock(&mut s, "2026-12-12T11:00:00+07:00");
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "READY");
        assert!(session.plan(&s, &Default::default()).is_none());
    }

    #[test]
    fn disconnect_restart_and_unknown_time_cannot_skip_safe_residence() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        session.observe(&mut s);
        assert!(session.checkpoint.pending);
        enter_safe_point(&mut s);
        session.observe(&mut s);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "RECOVERY_COOLDOWN");
        assert_eq!(s.quest_safety.as_ref().unwrap().cooldown_remaining_seconds, None);
        let c = catalog();
        clock(&mut s, "2026-12-12T09:00:00+07:00");
        session.observe_catalog(&mut s, &c);
        let mut resumed = EventSafetySession::restore(session.checkpoint);
        s.captured_at_ms += 170_000;
        clock(&mut s, "2026-12-12T09:02:50+07:00");
        resumed.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().cooldown_remaining_seconds, Some(180));
        s.is_dead = true;
        resumed.observe_catalog(&mut s, &c);
        assert_eq!(resumed.checkpoint.safe_since_server_ms, None);
    }

    #[test]
    fn clock_gap_restarts_cooldown_and_new_event_retires_old_mode_request() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        let c = catalog();
        clock(&mut s, "2026-12-12T09:00:00+07:00");
        session.observe_catalog(&mut s, &c);
        enter_safe_point(&mut s);
        session.observe_catalog(&mut s, &c);
        s.server_clock = None;
        session.observe_catalog(&mut s, &c);
        assert_eq!(session.checkpoint.safe_since_server_ms, None);
        s.captured_at_ms += 180_000;
        clock(&mut s, "2026-12-12T09:03:00+07:00");
        session.observe_catalog(&mut s, &c);
        assert_eq!(s.quest_safety.as_ref().unwrap().cooldown_remaining_seconds, Some(180));
        s.captured_at_ms += 180_000;
        clock(&mut s, "2026-12-12T09:06:00+07:00");
        session.observe_catalog(&mut s, &c);
        assert!(matches!(session.plan(&s, &Default::default()),
            Some(StepPlan::Execute(QuestAction::SetPkMode { .. }))));
        s.pk_mode = Some(PkMode::LuyenCong);
        clock(&mut s, "2026-12-12T11:00:00+07:00");
        session.observe_catalog(&mut s, &c);
        assert!(!session.checkpoint.pending);
        assert_eq!(session.mode_requested_at, None);
        s.active_dialog_id = Some(9101);
        s.dialog_options = vec!["Phe bảo vệ tiêu (chiến đấu 1)".into()];
        session.observe_catalog(&mut s, &c);
        assert!(matches!(session.plan(&s, &Default::default()),
            Some(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "BLOCKED_BY_EVENT"));
    }

    #[test]
    fn safe_return_deadline_stops_without_map_ack_and_survives_movement() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        session.observe(&mut s);
        let _ = session.plan(&s, &Default::default());
        let started = s.captured_at_ms;
        let budget = EventCatalog::global().events[0].return_timeout_seconds * 1000;
        // Moving is not a safe-map acknowledgement; the total budget is bounded.
        s.is_moving = true;
        s.captured_at_ms = started + budget;
        session.observe(&mut s);
        for _ in 0..2 {
            assert!(matches!(session.plan(&s, &Default::default()),
                Some(StepPlan::EscalateUnknown { reason_code, .. })
                    if reason_code == "EVENT_SAFE_RETURN_TIMEOUT"));
            assert!(session.checkpoint.pending);
        }
        enter_safe_point(&mut s);
        session.observe(&mut s);
        assert_eq!(session.return_started_at_ms, None);
        assert!(matches!(session.plan(&s, &Default::default()),
            Some(StepPlan::WaitObserving { .. })));
    }

    #[test]
    fn city_portal_ack_does_not_replace_safe_destination_arrival() {
        let mut s = field();
        s.device_id = "safe-city-anchor".into();
        let mut session = EventSafetySession::default();
        session.observe(&mut s);
        s.map_id = Some(200);
        s.position_mps = Some(atfarm_contracts::MpsCoord { x: 50432, y: 98048 });
        session.observe(&mut s);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "RETURNING_TO_SAFETY");
        assert_eq!(session.checkpoint.safe_since_server_ms, None);
        let Some(StepPlan::Execute(action @ QuestAction::NativeNavigateToMps { map_id: 200, .. }))
            = session.plan(&s, &Default::default()) else { panic!("one city destination"); };
        crate::missions::kht2::common::world_navigator::observe_walk_dispatch(&s, &action);
        s.captured_at_ms += 200;
        assert!(matches!(session.plan(&s, &Default::default()), Some(StepPlan::WaitObserving { .. })));
        enter_safe_point(&mut s);
        session.observe(&mut s);
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "RECOVERY_COOLDOWN");
        let mut rule = EventCatalog::global().events[0].clone();
        rule.safe_maps.insert(0, 999_999);
        assert_eq!(nearest_safe_map(&rule, &s), Some(200));
        crate::missions::kht2::common::world_navigator::reset_terrain_navigation_session(&s.device_id);
    }

    #[test]
    fn unknown_server_time_has_a_deadline_and_preserves_suspended_quest() {
        let mut s = field();
        let mut session = EventSafetySession::default();
        session.observe(&mut s);
        enter_safe_point(&mut s);
        session.observe(&mut s);
        let started = s.captured_at_ms;
        assert_eq!(s.quest_safety.as_ref().unwrap().state, "RECOVERY_COOLDOWN");
        s.captured_at_ms = started + EventCatalog::global().events[0].observation_timeout_seconds * 1000;
        session.observe(&mut s);
        let safety = s.quest_safety.as_ref().unwrap();
        assert_eq!(safety.state, "NEEDS_ATTENTION");
        assert_eq!(safety.alternative_quest_id, None);
        assert_eq!(safety.suspended_quest_id, Some(742));
        assert_eq!(safety.cooldown_remaining_seconds, None);
        assert_eq!(safety.server_clock_source, None);
        assert!(matches!(session.plan(&s, &Default::default()),
            Some(StepPlan::EscalateUnknown { reason_code, .. }) if reason_code == "EVENT_ALTERNATIVE_UNAVAILABLE"));
        assert!(crate::game_api::validate_world_action(&s, &QuestAction::NativeBasicAttack).is_err());
    }

    #[test]
    fn resumed_recovery_rebinds_only_fresh_supported_quest_identity() {
        let mut s = field();
        let mut original = EventSafetySession::default();
        original.observe(&mut s);
        let checkpoint = original.checkpoint;
        enter_safe_point(&mut s);
        let mut resumed = EventSafetySession::restore(checkpoint.clone());
        resumed.observe(&mut s);
        assert_eq!(resumed.checkpoint.suspended_quest_id, Some(742));
        assert_eq!(resumed.checkpoint.safe_since_server_ms, None);
        assert_eq!(s.quest_safety.as_ref().unwrap().suspended_quest_id, Some(742));
        s.pending_mission_progress.clear();
        s.active_missions.clear();
        s.task_sources.clear();
        s.main_quest = None;
        let mut unknown_character = EventSafetySession::restore(checkpoint);
        unknown_character.observe(&mut s);
        assert_eq!(unknown_character.checkpoint.suspended_quest_id, None);
    }
}

#[derive(Default)]
pub struct EventSafetySession {
    pub checkpoint: EventRecoveryCheckpoint,
    mode_requested_at: Option<u64>,
    return_started_at_ms: Option<u64>,
    uncertainty_started_at_ms: Option<u64>,
    identity: Option<(u32, u64, Option<String>)>,
}

impl EventSafetySession {
    pub fn restore(checkpoint: EventRecoveryCheckpoint) -> Self {
        // A reconnect cannot prove continuous safe residence.
        Self { checkpoint: EventRecoveryCheckpoint {
            safe_since_server_ms: None, ..checkpoint
        }, ..Default::default() }
    }

    pub fn observe(&mut self, snapshot: &mut WorldSnapshot) {
        self.observe_catalog(snapshot, EventCatalog::global());
    }

    pub fn observe_catalog(&mut self, snapshot: &mut WorldSnapshot, catalog: &EventCatalog) {
        let identity = (snapshot.pid, snapshot.lib_base_va, snapshot.role_name.clone());
        if self.identity.as_ref() != Some(&identity) {
            self.checkpoint.safe_since_server_ms = None;
            // The device checkpoint cannot prove the previous character's task.
            self.checkpoint.suspended_quest_id = None;
            self.mode_requested_at = None;
            self.return_started_at_ms = None;
            self.uncertainty_started_at_ms = None;
            self.identity = Some(identity);
        }
        let gate = events::is_pk_event_gate(snapshot);
        let evaluations: Vec<_> = catalog.events.iter().map(|r| (r, events::evaluate(r, snapshot))).collect();
        let mut blocked: Vec<_> = evaluations.iter()
            .filter(|(_, e)| gate || e.status != EventStatus::Inactive)
            .flat_map(|(r, _)| r.affected_maps.iter().copied()).collect();
        blocked.sort_unstable();
        blocked.dedup();
        let affected = snapshot.map_id.is_some_and(|map| blocked.contains(&map));
        let triggered = evaluations.iter().find(|(r, e)| gate ||
            (e.status != EventStatus::Inactive && snapshot.map_id.is_some_and(|map| r.affected_maps.contains(&map))));
        if let Some((r, _)) = triggered {
            self.checkpoint.pending = true;
            self.checkpoint.event_id = Some(r.event_id.clone());
            self.checkpoint.suspended_quest_id = snapshot.main_quest.as_ref().map(|q| q.quest_id)
                .or_else(|| snapshot.active_missions.first().map(|m| m.mission_id));
        }
        // A restored character must bind its pending recovery to fresh quest identity.
        if self.checkpoint.pending && self.checkpoint.suspended_quest_id.is_none()
            && snapshot.sha256_verified && snapshot.integrity_ok
        {
            self.checkpoint.suspended_quest_id =
                crate::goals::main_quest::execution::observe(snapshot).map(|q| q.quest_id);
        }
        let rule = self.checkpoint.event_id.as_ref().and_then(|id| catalog.events.iter().find(|r| &r.event_id == id))
            .or_else(|| catalog.events.first()).expect("catalog validated");
        let evaluation = events::evaluate(rule, snapshot);
        let safe = snapshot.sha256_verified && snapshot.integrity_ok
            && snapshot.screen == atfarm_contracts::ScreenState::InGame
            && !snapshot.is_dead && !snapshot.is_revive_modal_open
            && at_safe_point(rule, snapshot);
        let now = events::server_now(snapshot);
        let mut remaining = None;
        if self.checkpoint.pending {
            if safe && !gate {
                if let Some(now) = now {
                    let since = self.checkpoint.safe_since_server_ms.get_or_insert(now);
                    if now < *since { *since = now; }
                    remaining = Some((rule.recovery_cooldown_seconds * 1000)
                        .saturating_sub(now - *since).div_ceil(1000));
                } else { self.checkpoint.safe_since_server_ms = None; }
            } else {
                self.checkpoint.safe_since_server_ms = None;
                self.mode_requested_at = None;
            }
        }
        let training = snapshot.pk_mode == Some(PkMode::LuyenCong);
        if !self.checkpoint.pending || safe {
            self.return_started_at_ms = None;
        }
        let state = if gate {
            "BLOCKED_BY_EVENT"
        } else if self.checkpoint.pending && !safe {
            "RETURNING_TO_SAFETY"
        } else if self.checkpoint.pending && remaining != Some(0) {
            "RECOVERY_COOLDOWN"
        } else if self.checkpoint.pending && !training {
            "WAITING_TRAINING_ACK"
        } else if self.checkpoint.pending && evaluation.status != EventStatus::Inactive {
            "WAITING_EVENT_END"
        } else {
            self.checkpoint.pending = false;
            self.checkpoint.safe_since_server_ms = None;
            self.mode_requested_at = None;
            "READY"
        };
        let unresolved = safe && self.checkpoint.pending
            && (now.is_none() || evaluation.status == EventStatus::Unknown);
        let uncertainty_expired = if unresolved {
            let started = *self.uncertainty_started_at_ms.get_or_insert(snapshot.captured_at_ms);
            snapshot.captured_at_ms < started || snapshot.captured_at_ms - started
                >= rule.observation_timeout_seconds * 1000
        } else {
            self.uncertainty_started_at_ms = None;
            false
        };
        // No workflow can be selected from a name/level alone. Current workflow
        // catalog entries are DRAFT; retain the suspended task for a later retry.
        let state = if uncertainty_expired { "NEEDS_ATTENTION" } else { state };
        let reason = match state {
            "NEEDS_ATTENTION" =>
                "EVENT_ALTERNATIVE_UNAVAILABLE: Hết hạn xác minh giờ/lịch server; chưa có workflow thay thế đủ bằng chứng. Đã lưu nhiệm vụ, dừng điều khiển.",
            "BLOCKED_BY_EVENT" | "RETURNING_TO_SAFETY" =>
                "BLOCKED_BY_EVENT: Dừng chiến đấu; trở về thành bằng tuyến đã xác minh. Không chọn phe PK.",
            "RECOVERY_COOLDOWN" if now.is_none() =>
                "SERVER_TIME_UNKNOWN: Chưa đọc được giờ server; chưa thể xác minh 180 giây ở thành.",
            "RECOVERY_COOLDOWN" => "Chờ đủ 180 giây ở thành trước khi yêu cầu Luyện công.",
            "WAITING_TRAINING_ACK" => "Chờ RAM xác nhận Luyện công; gửi yêu cầu không phải ACK.",
            "WAITING_EVENT_END" =>
                "Đang có hoạt động Vận Tiêu tại bản đồ nhiệm vụ. Tạm dừng chiến đấu và chuyển sang nhiệm vụ phù hợp khác.",
            _ => "Lịch sự kiện vẫn cần kiểm tra cho từng bản đồ và tuyến đường.",
        };
        snapshot.quest_safety = Some(QuestSafetyTelemetry {
            state: state.into(), reason: reason.into(), event_id: Some(rule.event_id.clone()),
            event_status: if gate { "ACTIVE_RAM_DIALOG" } else { evaluation.status.label() }.into(),
            next_window_server_ms: evaluation.next_start_ms,
            blocked_maps: blocked, safe_maps: rule.safe_maps.clone(),
            suspended_quest_id: self.checkpoint.pending.then_some(self.checkpoint.suspended_quest_id).flatten(),
            alternative_quest_id: None, cooldown_remaining_seconds: remaining,
            desired_mode: PkMode::LuyenCong, observed_mode: snapshot.pk_mode,
            requested_mode: self.mode_requested_at.map(|_| PkMode::LuyenCong),
            acknowledged_mode: training.then_some(PkMode::LuyenCong),
            mode_source: if snapshot.pk_mode.is_some() { "RAM_PK_MODE" } else { "UNKNOWN" }.into(),
            mode_conflict: false,
            server_clock_source: now.and_then(|_| snapshot.server_clock.as_ref().map(|c| c.source.clone())),
        });
        if affected || state != "READY" {
            if let Some(main) = &mut snapshot.main_quest {
                main.state = state.into();
                main.reason_code = Some(if uncertainty_expired { "EVENT_ALTERNATIVE_UNAVAILABLE" }
                    else if now.is_none() && !gate { "SERVER_TIME_UNKNOWN" } else { "BLOCKED_BY_EVENT" }.into());
                main.detail = reason.into();
            }
        }
    }

    pub fn plan(&mut self, snapshot: &WorldSnapshot, util: &InstanceUtilityConfig) -> Option<StepPlan> {
        let telemetry = snapshot.quest_safety.as_ref()?;
        if telemetry.state == "READY" { return None; }
        if telemetry.state == "NEEDS_ATTENTION" {
            return Some(StepPlan::EscalateUnknown {
                reason_code: "EVENT_ALTERNATIVE_UNAVAILABLE".into(), detail: telemetry.reason.clone(),
            });
        }
        if telemetry.state == "BLOCKED_BY_EVENT" {
            return Some(StepPlan::EscalateUnknown {
                reason_code: "BLOCKED_BY_EVENT".into(), detail: telemetry.reason.clone(),
            });
        }
        if telemetry.state == "RETURNING_TO_SAFETY" {
            let Some(rule) = EventCatalog::global().events.iter()
                .find(|r| Some(&r.event_id) == telemetry.event_id.as_ref()) else {
                return Some(StepPlan::EscalateUnknown {
                    reason_code: "EVENT_SAFE_ROUTE_UNAVAILABLE".into(),
                    detail: "Không tìm thấy chính sách phục hồi cho sự kiện hiện tại.".into(),
                });
            };
            let started = *self.return_started_at_ms.get_or_insert(snapshot.captured_at_ms);
            if snapshot.captured_at_ms < started
                || snapshot.captured_at_ms - started >= rule.return_timeout_seconds * 1000
            {
                return Some(StepPlan::EscalateUnknown {
                    reason_code: "EVENT_SAFE_RETURN_TIMEOUT".into(),
                    detail: "Chưa có ACK về thành trong thời hạn; lưu checkpoint và dừng điều khiển để kiểm tra tuyến.".into(),
                });
            }
            let Some(map) = nearest_safe_map(rule, snapshot) else {
                return Some(StepPlan::EscalateUnknown {
                    reason_code: "EVENT_SAFE_MAP_UNKNOWN".into(), detail: telemetry.reason.clone(),
                });
            };
            if snapshot.map_id == Some(map) {
                let Some((target, _)) = safe_point(rule, map) else {
                    return Some(StepPlan::EscalateUnknown {
                        reason_code: "EVENT_SAFE_DESTINATION_UNKNOWN".into(),
                        detail: "Thiếu điểm đến trong thành có nguồn catalog.".into(),
                    });
                };
                return Some(plan_walk_mps(snapshot, target));
            }
            return Some(match crate::game_api::nav::move_to(snapshot, map, "Xa phu", None, Some(util)) {
                crate::game_api::nav::NavOutcome::Plan(plan) => plan,
                crate::game_api::nav::NavOutcome::ArrivedDialogOpen(_) => StepPlan::WaitObserving {
                    reason: "Chờ RAM xác nhận bản đồ an toàn".into(), wait_ms: 200,
                },
                crate::game_api::nav::NavOutcome::NoRoute(detail) => StepPlan::EscalateUnknown {
                    reason_code: "EVENT_SAFE_ROUTE_UNAVAILABLE".into(), detail,
                },
            });
        }
        if telemetry.state == "WAITING_TRAINING_ACK" && snapshot.pk_mode.is_some() {
            if let Some(at) = self.mode_requested_at {
                if snapshot.captured_at_ms.saturating_sub(at) >= 5_000 {
                    return Some(StepPlan::EscalateUnknown {
                        reason_code: "TRAINING_MODE_ACK_TIMEOUT".into(),
                        detail: "Chưa có ACK Luyện công; không gửi lại yêu cầu".into(),
                    });
                }
            } else {
                self.mode_requested_at = Some(snapshot.captured_at_ms);
                return Some(StepPlan::Execute(QuestAction::SetPkMode { mode: PkMode::LuyenCong }));
            }
        }
        Some(StepPlan::WaitObserving { reason: telemetry.reason.clone(), wait_ms: 200 })
    }
}
