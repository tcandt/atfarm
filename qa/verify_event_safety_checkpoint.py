"""Read-only comparison of the real host checkpoint and the bounded live trial."""
import argparse
import json
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--database", required=True)
    parser.add_argument("--trial", required=True)
    parser.add_argument("--device", default="ld-1")
    parser.add_argument("--output", default="checkpoint-validation.json")
    args = parser.parse_args()
    database = (ROOT / args.database).resolve(strict=True)
    trial_path = (ROOT / args.trial).resolve(strict=True)
    trial = json.loads(trial_path.read_text(encoding="utf-8"))
    last = trial["trace"][-1]
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as conn:
        conn.row_factory = sqlite3.Row
        row = conn.execute(
            "SELECT * FROM quest_execution_checkpoints WHERE device_id=? ORDER BY id DESC LIMIT 1",
            (args.device,),
        ).fetchone()
        if row is None:
            raise ValueError("No gameplay checkpoint")
        state = json.loads(row["observation_json"])["execution"]
        recovery = conn.execute(
            "SELECT checkpoint_json FROM event_safety_checkpoints WHERE device_id=?",
            (args.device,),
        ).fetchone()
        if recovery is None:
            raise ValueError("No recovery checkpoint")
        recovery = json.loads(recovery[0])
        progress = {
            r["objective_id"]: (r["current_count"], r["required_count"], r["source"])
            for r in conn.execute(
                "SELECT * FROM quest_objective_progress WHERE checkpoint_id=?", (row["id"],)
            )
        }
        checks = {
            "sqlite_integrity": conn.execute("PRAGMA integrity_check").fetchone()[0] == "ok",
            "foreign_keys": not conn.execute("PRAGMA foreign_key_check").fetchall(),
            "quest_identity_matches_trial": row["quest_id"] == last["main_quest"]["quest_id"],
            "map_ack_matches_trial": row["map_id"] == last["map_id"] == trial["safe_map_ack"],
            "workflow_version_matches_trial": row["workflow_version"] == last["main_quest"]["workflow_version"],
            "state_matches_trial": state["state"] == last["main_quest"]["state"],
            "objectives_match_trial": state["objectives"] == last["main_quest"]["objectives"],
            "objectives_match_tables": progress == {
                o["objective_id"]: (o["current"], o["required"], o["source"]) for o in state["objectives"]
            },
            "pending_recovery_preserved": recovery["pending"] is True,
            "suspended_quest_preserved": recovery["suspended_quest_id"] == row["quest_id"],
            "server_cooldown_not_fabricated": recovery["safe_since_server_ms"] is None
                if last["quest_safety"]["server_clock_source"] is None else True,
            "controller_disarmed": trial["disarmed_after"] is True,
        }
    result = {
        "scope": "READ_ONLY_LOCAL_SQLITE_VERIFICATION",
        "result": "PASS_LIVE_CHECKPOINT" if all(checks.values()) else "FAIL",
        "checkpoint_id": row["id"], "quest_id": row["quest_id"],
        "map_id": row["map_id"], "workflow_version": row["workflow_version"],
        "captured_at_ms": row["captured_at_ms"], "checks": checks,
        "evidence": args.trial, "game_actions": 0,
        "quest_completion_claimed": False,
    }
    if Path(args.output).name != args.output:
        raise ValueError("Output must be a local filename")
    output = trial_path.parent / args.output
    output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result))
    return 0 if all(checks.values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
