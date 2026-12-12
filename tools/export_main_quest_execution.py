"""Export sanitized observations from the host SQLite store into the existing roadmap."""
import argparse
import json
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/research/main-quest-lv1-76/CURRENT_QUEST_EXECUTION.json"


def export(database, device_id):
    database = Path(database).resolve(strict=True)
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as conn:
        conn.row_factory = sqlite3.Row
        row = conn.execute(
            """SELECT c.*,w.verification,w.execution_ready
               FROM quest_execution_checkpoints c JOIN quest_workflows w
               ON w.quest_id=c.quest_id AND w.version=c.workflow_version
               WHERE c.device_id=? ORDER BY c.id DESC LIMIT 1""", (device_id,)
        ).fetchone()
        if row is None:
            raise ValueError("No checkpoint observed for this device")
        observation = json.loads(row["observation_json"])
        state = observation["execution"]
        if state["quest_id"] != row["quest_id"]:
            raise ValueError("Checkpoint identity conflict")
        objectives = [
            dict(item) for item in conn.execute(
                """SELECT objective_id,current_count,required_count,source
                   FROM quest_objective_progress WHERE checkpoint_id=?""", (row["id"],)
            )
        ]
        by_id = {item["objective_id"]: item for item in objectives}
        for item in state["objectives"]:
            stored = by_id.pop(item["objective_id"])
            if (item["current"], item["required"], item["source"]) != (
                stored["current_count"], stored["required_count"], stored["source"]
            ):
                raise ValueError("Objective table differs from checkpoint")
        if by_id:
            raise ValueError("Unexpected objective rows")
        state["checkpoint_saved_at_ms"] = row["captured_at_ms"]
        state["observed_at_ms"] = row["captured_at_ms"]
        event = conn.execute(
            "SELECT event_kind FROM quest_execution_events WHERE checkpoint_id=?", (row["id"],)
        ).fetchone()
        return {
            "schema_version": 1, "mode": "OBSERVATION_CHECKPOINT",
            "level": row["level"], "map_id": row["map_id"],
            "execution": state, "checkpoint_event": event[0] if event else None,
            "durable_character_binding_verified": row["character_key"] is not None,
            "gameplay_completion_verified": False,
            "next_quest_transition_verified": False,
            "source": {
                "database": database.relative_to(ROOT).as_posix(),
                "checkpoint_id": row["id"], "evidence_ref": row["evidence_ref"],
            },
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--database", required=True)
    parser.add_argument("--device", default="ld-1")
    args = parser.parse_args()
    result = export(args.database, args.device)
    OUT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Exported observed checkpoint #{result['source']['checkpoint_id']}; gameplay completion unverified")


if __name__ == "__main__":
    main()
