"""Export a sanitized read-only safety observation without replacing gameplay checkpoints."""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def export(probe_path, live_trial=False):
    path = Path(probe_path).resolve(strict=True)
    probe = json.loads(path.read_text(encoding="utf-8"))
    if live_trial:
        if (probe.get("scope") != "CANONICAL_ATFARM_BOUNDED_EVENT_RETURN"
                or not probe.get("disarmed_after") or not probe.get("trace")):
            raise ValueError("Expected a bounded canonical-host trace with confirmed disarm")
        snapshot = probe["trace"][-1]
    else:
        if probe.get("game_actions") != 0 or probe.get("mode") != "read_only_observation":
            raise ValueError("Expected an explicitly read-only production probe")
        snapshot = probe["snapshots"][-1]
    return {
        "schema_version": 1,
        "mode": "LIVE_RUNTIME_SAFETY_OBSERVATION" if live_trial else "READ_ONLY_PROVIDER_OBSERVATION",
        "captured_at_ms": snapshot["captured_at_ms"],
        "level": snapshot.get("level"),
        "map_id": snapshot.get("map_id"),
        "pk_mode": snapshot.get("pk_mode"),
        "server_clock": snapshot.get("server_clock"),
        "quest_safety": snapshot.get("quest_safety"),
        "objective_progress": snapshot.get("objective_progress", []),
        "main_quest": snapshot.get("main_quest"),
        "game_actions": None if live_trial else 0,
        "execution_audit": snapshot.get("execution_audit") if live_trial else None,
        "checkpoint_saved": bool(live_trial and snapshot.get("main_quest", {}).get("checkpoint_saved_at_ms")),
        "safe_map_ack": probe.get("safe_map_ack") if live_trial else None,
        "disarmed_after": probe.get("disarmed_after") if live_trial else None,
        "pass_auto": False,
        "pin_profile": probe["pin_profile"],
        "source": {
            "path": path.relative_to(ROOT).as_posix(),
            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
        },
        "operator_ui_observations": [{
            "quest_id": 742, "objective_id": "kill-con-do",
            "target": "Côn đồ", "required_count": 10, "observed_ui_count": 1,
            "observed_at_ms": None, "status": "USER_REPORTED_UI",
            "source": "operator request and supplied gameplay image",
            "runtime_authority": False,
            "note": "Historical observation; not proof of the current count.",
        }],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    inputs = parser.add_mutually_exclusive_group(required=True)
    inputs.add_argument("--probe")
    inputs.add_argument("--live-trial")
    args = parser.parse_args()
    result = export(args.live_trial or args.probe, live_trial=bool(args.live_trial))
    output = ROOT / "docs/research/main-quest-lv1-76/CURRENT_QUEST_SAFETY.json"
    output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Exported {result['mode']}; SQLite unchanged; PASS_AUTO main quest=false")


if __name__ == "__main__":
    main()
