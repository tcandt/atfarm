"""Derive acceptance evidence from executed gates and observations, never fixture gameplay."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-event-awareness-20261213"


def load(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def main():
    gates = load(OUT / "final-check/offline-gates.json")
    probe = load(OUT / "observed-safety.json")
    snapshot = probe["snapshots"][-1]
    browser = load(OUT / "browser-validation.json")
    checkpoint = load(OUT / "checkpoint-validation.json")
    live_path = OUT / "live-safe-return-final.json"
    live = load(live_path) if live_path.exists() else None
    live_receipt = None
    if live:
        live_receipt = {key: value for key, value in live.items() if key != "trace"}
        live_receipt["trace_samples"] = len(live.get("trace", []))
        live_receipt["evidence_path"] = live_path.relative_to(ROOT).as_posix()
        live_receipt["evidence_sha256"] = hashlib.sha256(live_path.read_bytes()).hexdigest()
    log_path = OUT / "final-check/cargo_test.log"
    log = log_path.read_text(encoding="utf-8", errors="replace")
    scenarios = [
        ("event_starts_outside_town", "event_starts_in_field_saves_quest_and_blocks_combat"),
        ("event_starts_during_quest", "event_starts_in_field_saves_quest_and_blocks_combat"),
        ("affected_route_transit", "affected_destination_and_transit_are_blocked_but_safe_exit_remains"),
        ("safe_town_before_180_seconds", "safe_arrival_waits_180_seconds_one_mode_request_ack_and_event_end"),
        ("training_ack_absent_after_cooldown", "safe_arrival_waits_180_seconds_one_mode_request_ack_and_event_end"),
        ("training_ack_event_still_active", "safe_arrival_waits_180_seconds_one_mode_request_ack_and_event_end"),
        ("event_ends", "safe_arrival_waits_180_seconds_one_mode_request_ack_and_event_end"),
        ("quest_count_unknown_zero_one_ten", "unknown_zero_one_complete_stale_and_conflict_are_distinct"),
        ("independent_objectives", "same_name_two_objectives_and_collection_remain_independent"),
        ("two_authoritative_sources_disagree", "exact_killer_and_packed_counter_disagreement_blocks_the_same_task"),
        ("disconnect_cannot_skip_cooldown", "disconnect_restart_and_unknown_time_cannot_skip_safe_residence"),
        ("persist_and_reopen_atfarm", "event_checkpoint_survives_reopen_and_isolates_devices"),
        ("clock_gap_restarts_cooldown", "clock_gap_restarts_cooldown_and_new_event_retires_old_mode_request"),
        ("teleport_cannot_bypass_event_gate", "final_dispatch_cannot_bypass_event_routes_with_hyperlinks_or_teleports"),
        ("npc_support_quest_not_kill", "npc_support_quest_never_becomes_a_sumon_kill_objective"),
        ("bounded_safe_return", "safe_return_deadline_stops_without_map_ack_and_survives_movement"),
    ]
    cases = []
    for scenario, test in scenarios:
        evidence = next((line for line in log.splitlines()
                         if line.startswith("test ") and f"::{test} ... ok" in line), None)
        cases.append({
            "scenario": scenario, "test": test,
            "result": "PASS_OFFLINE" if evidence else "NOT_VERIFIED",
            "evidence": evidence, "raw_log": log_path.relative_to(ROOT).as_posix(),
            "live_result": "NOT_TESTED",
        })
    cases.extend([
        {"scenario": "eligible_alternative_quest", "result": "NOT_IMPLEMENTED",
         "reason": "Registry contains no execution-ready alternative workflow"},
        {"scenario": "no_alternative_quest", "result": "PARTIAL",
         "reason": "Recovery waits; alternative route selection is not implemented"},
    ])
    all_gates = len(gates) == 5 and all(g["exit_code"] == 0 and g["build_inputs_unchanged"]
                                       for g in gates.values())
    lock = hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest()
    binary = hashlib.sha256((ROOT / "target/debug/atfarm.exe").read_bytes()).hexdigest()
    report = {
        "schema_version": 1,
        "acceptance": "PARTIAL_BLOCKED",
        "full_scope_acceptance": "FAIL_INCOMPLETE",
        "offline_gates": "PASS_OFFLINE" if all_gates else "FAILED",
        "rust_tests_passed": gates["cargo_test"].get("tests_passed"),
        "frontend_tests_passed": gates["desktop_test"].get("tests_passed"),
        "canonical_binary_sha256": binary, "cargo_lock_sha256": lock,
        "expected_lock_unchanged": lock == "c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de",
        "browser_checks_passed": sum(bool(c["passed"]) for c in browser["checks"]),
        "read_only_provider": {
            "captured_at_ms": snapshot["captured_at_ms"],
            "level": snapshot.get("level"), "map_id": snapshot.get("map_id"),
            "pk_mode": snapshot.get("pk_mode"), "pin_profile": probe["pin_profile"],
            "game_sha256": probe["sha256"], "game_actions": probe["game_actions"],
            "active_quest_id": snapshot.get("main_quest", {}).get("quest_id"),
            "objective_progress": snapshot.get("objective_progress"),
            "server_clock": snapshot.get("server_clock"),
            "quest_safety": snapshot.get("quest_safety"),
        },
        "live_safe_return": live_receipt,
        "current_runtime_safety": live["trace"][-1] if live and live.get("trace") else None,
        "checkpoint_validation": checkpoint,
        "cases": cases,
        "official_schedule_verification": "VERIFIED_OFFICIAL",
        "official_schedule_evidence": "qa/verify-event-awareness-20261213/official-schedule-evidence.json",
        "server_schedule_binding": "UNVERIFIED",
        "pass_auto_main_quest": False, "level76_reached": False,
        "main_quest_scope_through76_completed": False,
        "performance_benchmark": {
            "cpu_average": None, "cpu_peak": None, "ram_average": None,
            "ram_peak": None, "performance_improvement_claimed": False,
        },
        "known_limits": [
            "No authoritative Task742 counter binding",
            "No verified server clock or server/build schedule binding",
            "No execution-ready alternative quest in current registry",
            "Native in-flight combat cancellation not verified",
            "Only one PK observation source; independent conflict resolution unavailable",
            "BUY/CRAFT/TALK/ESCORT/USE_ITEM/completion bindings remain unavailable",
            "Event catalog update requires rebuilding ATFarm",
        ],
        "commit_scope": "New components and review artifacts only; inherited dirty integration files remain in workspace",
    }
    (OUT / "ACCEPTANCE_REPORT.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    text = f"""# Event Awareness Acceptance

Overall: **PARTIAL_BLOCKED**. Main quest Level 76 is not accepted.
Full requested scope: **FAIL_INCOMPLETE**.

- Five offline gates: {report['offline_gates']}.
- Rust: {report['rust_tests_passed']} passed. Frontend: {report['frontend_tests_passed']} passed.
- Browser: {report['browser_checks_passed']} assertions passed on the existing six-tab roadmap.
- Cargo.lock SHA-256: `{lock}`.
- Canonical atfarm.exe SHA-256: `{binary}`.

Latest pinned observation: Level {snapshot.get('level')}, Map {snapshot.get('map_id')},
Task {snapshot.get('main_quest', {}).get('quest_id')}, PK {snapshot.get('pk_mode')}.
Task 742 authoritative count remains UNKNOWN. Historical operator UI 1/10 stays
separate. Read-only probe game actions: {probe['game_actions']}.

Live safe-return result: {live.get('status') if live else 'NOT_TESTED'}.
Safe map acknowledgement: {live.get('safe_map_ack') if live else None}.
See `live-safe-return-final.json` for actual actions, failure and cleanup.
No automatic quest completion is claimed.
This resumed return began after the earlier 60-second attempt; it is not a
controlled before/after navigation benchmark.
Latest engine recovery state: {live['trace'][-1].get('quest_safety', {}).get('state') if live and live.get('trace') else 'NOT_OBSERVED'}.
SQLite checkpoint verification: {checkpoint['result']} (checkpoint #{checkpoint['checkpoint_id']}).
The isolated read-only probe does not restore the engine recovery session;
its derived safety state cannot replace the durable gameplay checkpoint.

Implemented and tested offline: shared event catalog, route/faction guards,
safe-return/cooldown/training-ACK state machine, persistent recovery checkpoint,
objective authority/staleness/conflict handling, shared desktop telemetry.

The official ten-faction guide was successfully retrieved after earlier failed
attempts. It confirms weekend windows and the two affected maps. Server/build
applicability and server time remain unverified; the guide does not grant live
event clearance. Safe return has a configured 180-second total timeout.

Blockers: authoritative server time and server/build event applicability;
Task 742 progress mapping and combat/turn-in verification; executable alternative
workflows. Native in-flight combat cancellation, independent PK-source conflict
resolution and the remaining objective bindings are incomplete.

No CPU/RAM improvement or PASS_AUTO main quest is claimed.
Raw gate logs are in `final-check/`; earlier gate attempts are retained
in `offline/`, `offline-final/` and `validated/`.

The repository already contained extensive uncommitted source integration.
The milestone commit scopes new components and review artifacts; it does not
absorb that inherited work or claim to reproduce the integrated binary alone.
"""
    (OUT / "ACCEPTANCE_REPORT.md").write_text(text, encoding="utf-8")
    print(json.dumps({k: report[k] for k in (
        "acceptance", "offline_gates", "rust_tests_passed", "frontend_tests_passed",
        "browser_checks_passed"
    )}))


if __name__ == "__main__":
    main()
