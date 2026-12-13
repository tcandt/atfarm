//! Shared event rules; published schedule is separate from live server authority.
use atfarm_contracts::WorldSnapshot;
use chrono::{Datelike, Timelike};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventWindow {
    pub start_minute: u32,
    pub end_minute: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SafeDestination {
    pub map_id: u32,
    pub npc_anchor: String,
    pub arrival_radius_mps: u32,
    pub source_evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRule {
    pub event_id: String,
    pub event_name: String,
    pub version: String,
    pub verified_server_ids: Vec<String>,
    pub verified_game_builds: Vec<String>,
    pub timezone: String,
    pub utc_offset_minutes: i32,
    pub weekdays_monday_zero: Vec<u32>,
    pub windows: Vec<EventWindow>,
    pub affected_maps: Vec<u32>,
    pub safe_maps: Vec<u32>,
    #[serde(default)]
    pub safe_destinations: Vec<SafeDestination>,
    pub pk_restrictions: String,
    pub recovery_cooldown_seconds: u64,
    pub return_timeout_seconds: u64,
    /// Tool observation budget; never evidence that the server event has ended.
    pub observation_timeout_seconds: u64,
    pub entry_lookahead_seconds: u64,
    pub verification_status: String,
    pub source_evidence: Vec<String>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventCatalog {
    pub schema_version: u32,
    pub events: Vec<EventRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventStatus { Unknown, Active, Upcoming, Inactive }

impl EventStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN", Self::Active => "ACTIVE",
            Self::Upcoming => "UPCOMING", Self::Inactive => "INACTIVE",
        }
    }
}

pub struct EventEvaluation {
    pub status: EventStatus,
    pub next_start_ms: Option<u64>,
}

impl EventCatalog {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut ids = HashSet::new();
        if catalog.schema_version != 1 || catalog.events.is_empty() {
            return Err("EVENT_CATALOG_SCHEMA_INVALID".into());
        }
        for rule in &catalog.events {
            if rule.event_id.is_empty() || !ids.insert(&rule.event_id)
                || rule.timezone.is_empty() || rule.utc_offset_minutes.unsigned_abs() > 840
                || rule.weekdays_monday_zero.is_empty()
                || rule.weekdays_monday_zero.iter().any(|&d| d > 6)
                || rule.windows.is_empty() || rule.windows.iter().any(|w|
                    w.start_minute >= w.end_minute || w.end_minute > 1440)
                || rule.windows.iter().enumerate().any(|(i, a)| rule.windows[i+1..]
                    .iter().any(|b| a.start_minute < b.end_minute && b.start_minute < a.end_minute))
                || rule.affected_maps.is_empty() || rule.safe_maps.is_empty()
                || rule.affected_maps.iter().any(|id| *id == 0 || rule.safe_maps.contains(id))
                || rule.safe_maps.contains(&0) || rule.source_evidence.is_empty()
                || rule.safe_destinations.iter().enumerate().any(|(i, d)|
                    !rule.safe_maps.contains(&d.map_id) || d.npc_anchor.trim().is_empty()
                    || !(48..=512).contains(&d.arrival_radius_mps)
                    || d.source_evidence.is_empty()
                    || rule.safe_destinations[i+1..].iter().any(|other| other.map_id == d.map_id))
                || rule.pk_restrictions != "TRAINING_ONLY_NO_EVENT_FACTION_SELECTION"
                || rule.recovery_cooldown_seconds < 180
                || rule.recovery_cooldown_seconds > 86_400
                || !(30..=900).contains(&rule.return_timeout_seconds)
                || !(5..=900).contains(&rule.observation_timeout_seconds)
                || rule.entry_lookahead_seconds > 86_400
            { return Err("EVENT_CATALOG_RULE_INVALID".into()); }
        }
        Ok(catalog)
    }

    pub fn global() -> &'static Self {
        static CATALOG: OnceLock<EventCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| Self::parse(include_str!(
            "../../../../profiles/kht2/data/EVENT_SCHEDULE_CATALOG.json"
        )).expect("validated event catalog"))
    }
}

/// Only fresh provider time with an evidence source can drive a schedule.
pub fn server_now(snapshot: &WorldSnapshot) -> Option<u64> {
    let clock = snapshot.server_clock.as_ref()?;
    if !snapshot.sha256_verified || !snapshot.integrity_ok || clock.source.trim().is_empty()
        || clock.server_id.is_empty() || clock.game_build.is_empty()
        || clock.captured_at_ms > snapshot.captured_at_ms
        || snapshot.captured_at_ms - clock.captured_at_ms > 2_000
    { return None; }
    Some(clock.unix_ms)
}

pub fn evaluate(rule: &EventRule, snapshot: &WorldSnapshot) -> EventEvaluation {
    let unknown = || EventEvaluation { status: EventStatus::Unknown, next_start_ms: None };
    let Some(now) = server_now(snapshot) else { return unknown(); };
    let clock = snapshot.server_clock.as_ref().expect("server_now checked");
    if !rule.verified_server_ids.contains(&clock.server_id)
        || !rule.verified_game_builds.contains(&clock.game_build)
        || !matches!(rule.verification_status.as_str(), "VERIFIED_RUNTIME" | "VERIFIED_OFFICIAL")
    { return unknown(); }
    let Some(utc) = i64::try_from(now).ok().and_then(chrono::DateTime::from_timestamp_millis)
        else { return unknown(); };
    let Some(offset) = chrono::FixedOffset::east_opt(rule.utc_offset_minutes * 60)
        else { return unknown(); };
    let local = utc.with_timezone(&offset);
    let weekday = local.weekday().num_days_from_monday();
    let minute = local.hour() * 60 + local.minute();
    let active = rule.weekdays_monday_zero.contains(&weekday)
        && rule.windows.iter().any(|w| (w.start_minute..w.end_minute).contains(&minute));
    let seconds_today = u64::from(local.num_seconds_from_midnight());
    let day_start = now.saturating_sub(seconds_today * 1000 + u64::from(local.timestamp_subsec_millis()));
    let next = (0..=7).flat_map(|day| rule.windows.iter().filter_map(move |w| {
        if !rule.weekdays_monday_zero.contains(&((weekday + day) % 7)) { return None; }
        let start = day_start + u64::from(day) * 86_400_000 + u64::from(w.start_minute) * 60_000;
        (start > now).then_some(start)
    })).min();
    EventEvaluation {
        status: if active { EventStatus::Active }
            else if next.is_some_and(|t| t - now <= rule.entry_lookahead_seconds * 1000) { EventStatus::Upcoming }
            else { EventStatus::Inactive },
        next_start_ms: next,
    }
}

/// Positive RAM dialog evidence blocks entry even with no clock mapping.
pub fn is_pk_event_gate(snapshot: &WorldSnapshot) -> bool {
    if snapshot.active_dialog_id.is_none() { return false; }
    use crate::missions::kht2::common::npc_quiz_solver::normalize_quiz_text;
    let text = normalize_quiz_text(snapshot.dialog_text.as_deref().unwrap_or(""));
    (text.contains("hoạt động vận tiêu") && text.contains("trạng thái chiến đấu"))
        || snapshot.dialog_options.iter().any(|o| {
            let label = normalize_quiz_text(o);
            label.starts_with("phe bảo vệ tiêu") || label.starts_with("phe cướp tiêu")
        })
}

pub fn blocked_maps(snapshot: &WorldSnapshot) -> Vec<u32> {
    let gate = is_pk_event_gate(snapshot);
    let mut maps: Vec<_> = EventCatalog::global().events.iter()
        .filter(|r| gate || evaluate(r, snapshot).status != EventStatus::Inactive)
        .flat_map(|r| r.affected_maps.iter().copied()).collect();
    maps.sort_unstable();
    maps.dedup();
    maps
}

/// Check structured destinations again at dispatch, including callers outside MoveTo.
pub fn validate_navigation_action(
    snapshot: &WorldSnapshot,
    action: &atfarm_contracts::QuestAction,
) -> Result<(), String> {
    use atfarm_contracts::QuestAction;
    use crate::missions::kht2::common::{
        npc_quiz_solver::normalize_quiz_text,
        universal_quest_resolver::parse_action_point_coords,
    };
    let blocked = blocked_maps(snapshot);
    if blocked.is_empty() { return Ok(()); }
    match action {
        QuestAction::TriggerQuestHyperlink { payload, .. } => {
            if let Some(arg) = payload.strip_prefix("action_point:") {
                let (destination, _, _) = parse_action_point_coords(&format!("<ActionPoint={arg}>"))
                    .ok_or("EVENT_ROUTE_UNKNOWN: action point destination is unbound")?;
                if blocked.contains(&destination) {
                    return Err("BLOCKED_BY_EVENT: action point enters a restricted map".into());
                }
                // Cross-map hyperlinks delegate their route to the client; a different
                // graph route is not proof that the client avoids restricted transit.
                if snapshot.map_id != Some(destination) {
                    return Err("EVENT_ROUTE_UNKNOWN: use reviewed per-map navigation".into());
                }
            } else if matches!(payload.as_str(), "hyperlink_left" | "hyperlink_right") {
                return Err("EVENT_ROUTE_UNKNOWN: tracker hyperlink destination is unbound".into());
            }
        }
        QuestAction::SelectDialogOption { option_index, .. } => {
            let Some(label) = snapshot.dialog_options.get(usize::from(*option_index)) else {
                return Err("EVENT_ROUTE_UNKNOWN: dialog selection is out of bounds".into());
            };
            let catalogs = super::WorldCatalogs::global();
            if catalogs.routes.iter().any(|edge| blocked.contains(&edge.target_map_id)
                && normalize_quiz_text(label) == normalize_quiz_text(&edge.target_map_name))
            {
                return Err("BLOCKED_BY_EVENT: dialog destination is restricted".into());
            }
            if matches!(super::sumon_dialogs::classify(label),
                Some(super::sumon_dialogs::SumonDialogKind::AcceptTeleport
                    | super::sumon_dialogs::SumonDialogKind::Teleport))
            {
                return Err("EVENT_ROUTE_UNKNOWN: quest teleport destination needs verification".into());
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use atfarm_contracts::quest_safety::ServerClockObservation;

    pub(crate) fn catalog() -> EventCatalog {
        let mut catalog = EventCatalog::global().clone();
        let r = &mut catalog.events[0];
        r.verification_status = "VERIFIED_RUNTIME".into();
        r.verified_server_ids = vec!["offline-fixture-server".into()];
        r.verified_game_builds = vec!["offline-fixture-build".into()];
        catalog
    }

    pub(crate) fn clock(s: &mut WorldSnapshot, text: &str) {
        s.server_clock = Some(ServerClockObservation {
            unix_ms: chrono::DateTime::parse_from_rfc3339(text).unwrap().timestamp_millis() as u64,
            captured_at_ms: s.captured_at_ms, server_id: "offline-fixture-server".into(),
            game_build: "offline-fixture-build".into(), source: "OFFLINE_FIXTURE".into(),
        });
    }

    #[test]
    fn weekend_windows_timezone_and_half_open_boundaries() {
        let rule = &catalog().events[0];
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        for (date, expected) in [
            ("2026-12-11T09:00:00+07:00", EventStatus::Inactive),
            ("2026-12-12T08:54:59+07:00", EventStatus::Inactive),
            ("2026-12-12T08:55:00+07:00", EventStatus::Upcoming),
            ("2026-12-12T09:00:00+07:00", EventStatus::Active),
            ("2026-12-12T03:59:59Z", EventStatus::Active),
            ("2026-12-12T11:00:00+07:00", EventStatus::Inactive),
            ("2026-12-12T13:00:00+07:00", EventStatus::Active),
            ("2026-12-12T17:00:00+07:00", EventStatus::Inactive),
            ("2026-12-13T21:00:00+07:00", EventStatus::Active),
            ("2026-12-13T23:00:00+07:00", EventStatus::Inactive),
            ("2026-12-14T09:00:00+07:00", EventStatus::Inactive),
        ] {
            clock(&mut s, date);
            assert_eq!(evaluate(rule, &s).status, expected, "{date}");
            assert!(evaluate(rule, &s).next_start_ms.unwrap() > server_now(&s).unwrap());
        }
    }

    #[test]
    fn missing_stale_future_or_wrong_server_clock_never_grants_clearance() {
        let catalog = catalog();
        let rule = &catalog.events[0];
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        assert_eq!(evaluate(rule, &s).status, EventStatus::Unknown);
        clock(&mut s, "2026-12-14T09:00:00+07:00");
        for change in 0..6 {
            let mut bad = s.clone();
            match change {
                0 => bad.server_clock.as_mut().unwrap().server_id = "other".into(),
                1 => bad.server_clock.as_mut().unwrap().game_build = "other".into(),
                2 => bad.server_clock.as_mut().unwrap().captured_at_ms = 1,
                3 => bad.server_clock.as_mut().unwrap().captured_at_ms += 1,
                4 => bad.integrity_ok = false,
                _ => bad.server_clock.as_mut().unwrap().source.clear(),
            }
            assert_eq!(evaluate(rule, &bad).status, EventStatus::Unknown);
        }
        assert_eq!(evaluate(&EventCatalog::global().events[0], &s).status, EventStatus::Unknown);
    }

    #[test]
    fn catalog_rejects_overlap_untrusted_pk_policy_and_invalid_time() {
        for mutation in 0..5 {
            let mut c = catalog();
            match mutation {
                0 => c.events[0].windows.push(EventWindow { start_minute: 550, end_minute: 560 }),
                1 => c.events[0].safe_maps.push(205),
                2 => c.events[0].utc_offset_minutes = i32::MIN,
                3 => c.events[0].recovery_cooldown_seconds = 179,
                _ => c.events[0].pk_restrictions = "ALLOW_PK".into(),
            }
            assert!(EventCatalog::parse(&serde_json::to_string(&c).unwrap()).is_err());
        }
    }

    #[test]
    fn affected_destination_and_transit_are_blocked_but_safe_exit_remains() {
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.map_id = Some(200);
        s.level = Some(19);
        s.cash = Some(0);
        let routes = crate::data_kb::WorldCatalogs::global();
        assert!(routes.find_shortest_path_for_snapshot(&s, 604, false, &[]).is_none());
        s.map_id = Some(205);
        assert!(routes.find_shortest_path_for_snapshot(&s, 200, false, &[]).is_some());
        s.active_dialog_id = Some(9103);
        s.dialog_options = vec!["Phe bảo vệ tiêu (chiến đấu 1)".into()];
        assert!(is_pk_event_gate(&s));
        assert!(crate::game_api::validate_world_action(&s,
            &atfarm_contracts::QuestAction::SelectDialogOption { dialog_id: 9103, option_index: 0 }).is_err());
        assert!(crate::game_api::dialog::bind_msgsel(&s, 9103, 0).is_err());
    }

    #[test]
    fn final_dispatch_cannot_bypass_event_routes_with_hyperlinks_or_teleports() {
        use atfarm_contracts::QuestAction;
        let mut s = crate::test_support::snapshot(1, 4096, true, 10_000);
        s.map_id = Some(200);
        for payload in ["action_point:205,100,100", "action_point:350,100,100",
            "action_point:invalid", "hyperlink_right"]
        {
            assert!(crate::game_api::validate_world_action(&s,
                &QuestAction::TriggerQuestHyperlink { mission_id: 742, payload: payload.into() }).is_err());
        }
        assert!(validate_navigation_action(&s, &QuestAction::TriggerQuestHyperlink {
            mission_id: 741, payload: "action_point:200,100,100".into(),
        }).is_ok());
        let target = super::super::WorldCatalogs::global().routes.iter()
            .find(|e| e.target_map_id == 205).unwrap().target_map_name.clone();
        s.dialog_options = vec![target];
        assert!(validate_navigation_action(&s, &QuestAction::SelectDialogOption {
            dialog_id: 9101, option_index: 0,
        }).is_err());
    }
}
