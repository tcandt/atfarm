"""Read-only persistence evidence; never resumes automation or restarts the game."""
import argparse
import json
import sqlite3
import subprocess
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-quest-target-progress-20261213"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("stage", choices=("before", "after"))
    args = parser.parse_args()
    database = ROOT / "artifacts/runtime-data/atfarm.db"
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True) as conn:
        conn.row_factory = sqlite3.Row
        row = conn.execute(
            "SELECT id,quest_id,workflow_version,captured_at_ms,level,map_id,state "
            "FROM quest_execution_checkpoints WHERE device_id=? ORDER BY id DESC LIMIT 1",
            ("ld-1",),
        ).fetchone()
        checkpoint = dict(row)
        objectives = [dict(r) for r in conn.execute(
            "SELECT objective_id,current_count,required_count,source "
            "FROM quest_objective_progress WHERE checkpoint_id=? ORDER BY objective_id",
            (checkpoint["id"],),
        )]
        recovery = json.loads(conn.execute(
            "SELECT checkpoint_json FROM event_safety_checkpoints WHERE device_id=?",
            ("ld-1",),
        ).fetchone()[0])
    pid = subprocess.check_output(
        ["C:/LDPlayer/LDPlayer9/adb.exe", "-s", "emulator-5556", "shell",
         "pidof com.tepaylink.kiemhieptinh2mobile"],
        text=True, timeout=10, creationflags=0x08000000,
    ).strip()
    report = {
        "stage": args.stage, "observed_at_ms": int(time.time() * 1000),
        "database_access": "read_only", "game_pid": pid,
        "checkpoint": checkpoint, "objectives": objectives, "event_recovery": recovery,
    }
    if args.stage == "after":
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open("http://127.0.0.1:4820/api/spec01/profile?device_id=ld-1", timeout=10) as response:
            payload = json.load(response)
        assert payload["ok"]
        profile = payload["data"]
        report["device_enabled"] = profile["enabled"]
        report["enabled_task_count"] = sum(bool(t["enabled"]) for t in profile["tasks"])
        report["pin_profile"] = profile["extensions"]["kht2_pin_profile"]
        before = json.loads((OUT / "restart-before.json").read_text(encoding="utf-8"))
        assert all(report[k] == before[k] for k in (
            "game_pid", "checkpoint", "objectives", "event_recovery"))
        assert not report["device_enabled"] and report["enabled_task_count"] == 0
        assert checkpoint["quest_id"] == 742
        assert objectives[0]["current_count"] is None
        assert recovery["pending"] and recovery["suspended_quest_id"] == 742
        report["status"] = "PASS_CHECKPOINT_RESTART_ONLY"
        report["map_change_live"] = "NOT_RUN"
        report["relogin_live"] = "NOT_RUN"
    (OUT / f"restart-{args.stage}.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=True))


if __name__ == "__main__":
    main()
