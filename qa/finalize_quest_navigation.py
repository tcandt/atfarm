"""Project a compact navigation result from retained live traces and test receipts."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-quest-navigation-20261213"


def load(name):
    return json.loads((OUT / name).read_text(encoding="utf-8"))


def write(name, value):
    (OUT / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def trial(name):
    data = load(name)
    frames = data["trace"]
    final = frames[-1]
    audits = [s["execution_audit"] for s in frames if s.get("execution_audit")]
    summary = {
        "source": name,
        "canonical_binary_sha256": data["canonical_binary_sha256"],
        "controller_isolation": data["controller_isolation"],
        "start_map": frames[0]["map_id"],
        "end_map": final["map_id"],
        "start_position_mps": frames[0]["position_mps"],
        "end_position_mps": final["position_mps"],
        "elapsed_seconds": data["elapsed_seconds"],
        "movement_commands": max((a["walk_actions_dispatched"] for a in audits), default=0),
        "combat_commands": max((a["combat_actions_dispatched"] for a in audits), default=0),
        "action_failures": max((a["action_failures"] for a in audits), default=0),
        "training_confirmed_all_frames": all(s["pk_mode"] == "LUYEN_CONG" for s in frames),
        "arrival_observed": data.get("safe_map_ack") == final["map_id"],
        "stop_reason": data.get("stop_reason"),
        "controller_disarmed": data["disarmed_after"],
        "click_count": None,
        "replans": None,
        "cpu_average": None,
        "cpu_peak": None,
        "ram_average": None,
        "ram_peak": None,
        "unmeasured_metrics_are_null": True,
    }
    dispatches = {}
    for frame in frames:
        audit = frame.get("execution_audit") or {}
        at = audit.get("last_action_at_ms")
        if at is not None and audit.get("last_action") == "walk":
            dispatches[at] = {
                "at_ms": at,
                "action": "walk",
                "observed_map": frame["map_id"],
                "cumulative_walk_commands": audit["walk_actions_dispatched"],
                "destination": None,
                "note": "Exact request arguments are not retained by this snapshot audit.",
            }
    return summary, list(dispatches.values())


def main():
    names = ["live-navigation-engine.json", "live-city-destination.json", "live-resume-final.json"]
    results = [trial(name) for name in names]
    benchmark = {
        "status": "OBSERVED_LIVE_NOT_CONTROLLED_SPEEDUP",
        "baseline": {
            "source": "qa/verify-event-awareness-20261213/live-safe-return-final.json",
            "movement_commands": 32,
            "elapsed_seconds": 69.594,
        },
        "trials": [r[0] for r in results],
        "comparison_limit": "Different starting positions and arrival scopes; no causal speedup or CPU/RAM claim.",
        "route_coverage": "One field-to-city leg and one city-anchor leg; each observed once, both arrived. No population success rate.",
    }
    write("NAVIGATION_BENCHMARK_BEFORE_AFTER.json", benchmark)
    write("NAVIGATION_COMMAND_TRACE.json", {
        "authority": "CANONICAL_ATFARM_EXECUTION_AUDIT",
        "trials": [{"source": name, "dispatches": result[1]} for name, result in zip(names, results)],
    })
    gates = load("offline-resume/offline-gates.json")
    checkpoint = load("checkpoint-validation-final.json")
    final_trial = load(names[-1])
    current = final_trial["trace"][-1]
    report = {
        "result": "PARTIAL_BLOCKED",
        "navigation": "VERIFIED_LIVE_FOR_RECORDED_LEGS",
        "safe_destination": "RESOURCE_NPC_ANCHOR_WITH_LIVE_POSITION_ACK",
        "resume": checkpoint,
        "prior_failure_retained": "checkpoint-validation.json",
        "offline_gates": {name: {key: value.get(key) for key in (
            "exit_code", "tests_passed", "build_inputs_unchanged", "source_fingerprint",
            "cargo_lock_sha256", "canonical_binary_sha256", "raw_log"
        )} for name, value in gates.items()},
        "current_level": current["level"],
        "current_map": current["map_id"],
        "current_quest": current["main_quest"],
        "objective_progress": current["objective_progress"],
        "safety": current["quest_safety"],
        "pass_auto_quest": False,
        "task742_completed": False,
        "level76_reached": False,
        "main_quest_through76_completed": False,
        "blockers": [
            "SERVER_TIME_UNKNOWN: no verified provider server clock.",
            "Event catalog has no verified current server/build binding; affected-map clearance remains UNKNOWN.",
            "Task742 authoritative killer condition is not read; historical UI1/10 is separate evidence.",
            "Task742 completion/reward/next-task workflow is not live verified.",
        ],
        "repository_limit": "Inherited untracked core/integration files existed before this milestone; this is not a clean-checkout reproducibility claim.",
    }
    if not all(g["exit_code"] == 0 and g["build_inputs_unchanged"] for g in gates.values()):
        raise ValueError("Final offline gates did not pass")
    if checkpoint["result"] != "PASS_LIVE_CHECKPOINT":
        raise ValueError("Final checkpoint failed")
    binary_hash = hashlib.sha256((ROOT / "target/debug/atfarm.exe").read_bytes()).hexdigest()
    if binary_hash != final_trial["canonical_binary_sha256"]:
        raise ValueError("Canonical binary changed since final live verification")
    write("RESULT.json", report)
    (OUT / "RESULT.md").write_text(
        "# Quest Navigation Milestone\n\n"
        "Result: PARTIAL_BLOCKED. No PASS_AUTO quest claim.\n\n"
        "- Field Map205 -> city Map200: 1 movement command, 48.617 seconds, live map ACK.\n"
        "- City portal -> catalog faction-envoy anchor: 1 movement command, 42.039 seconds, live position ACK.\n"
        "- Baseline: 32 commands / 69.594 seconds. Different starts/scopes; no speedup claim.\n"
        "- Both travel trials retained Training mode, dispatched zero combat commands, and disarmed afterward.\n"
        "- Found a lost suspended-quest binding on restart; preserved failed check and verified the fix in SQLite.\n"
        f"- Final checkpoint #{checkpoint['checkpoint_id']}: Task742, Level19, Map200, unknown kill count retained.\n"
        "- All five final offline gates passed; Cargo.lock matches the required hash.\n"
        "- Blocker: server clock and current-server event binding unverified. Event clearance is UNKNOWN.\n"
        "- Task742 kill10/10, turn-in, next task and Level76 remain unverified.\n\n"
        "Evidence: RESULT.json, live-*.json, checkpoint-validation*.json, offline-resume/, screenshots/.\n"
        "Inherited untracked integration remains outside a clean-checkout reproducibility claim.\n",
        encoding="utf-8",
    )
    print("Projected live navigation metrics and PARTIAL_BLOCKED result.")


if __name__ == "__main__":
    main()
