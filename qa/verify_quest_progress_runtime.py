"""Observe the canonical host and its SQLite checkpoints without game actions."""
import argparse
import hashlib
import json
import sqlite3
import subprocess
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))
PIN = "e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e"


def api(prefix, route, **params):
    url = f"http://127.0.0.1:4820/api/{prefix}/{route}?" + urllib.parse.urlencode(params)
    with OPENER.open(url, timeout=10) as response:
        result = json.load(response)
    if not result["ok"]:
        raise RuntimeError(result.get("error"))
    return result["data"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("Output exists; preserve earlier observations")
    report = {
        "mode": "MANUAL_QA", "game_actions": 0,
        "pass_auto": False, "task742_completion": "UNVERIFIED",
        "level76": "UNVERIFIED", "samples": [],
    }
    try:
        processes = json.loads(subprocess.check_output([
            "powershell", "-NoProfile", "-Command",
            "Get-CimInstance Win32_Process -Filter \"Name = 'atfarm.exe' OR Name = 'AutoKHT.exe'\" "
            "| Select-Object Name,ProcessId,ExecutablePath | ConvertTo-Json"
        ], text=True, creationflags=0x08000000))
        if isinstance(processes, dict):
            processes = [processes]
        assert not any(p["Name"].lower() == "autokht.exe" for p in processes), "Oracle is running"
        hosts = [p for p in processes if p["Name"].lower() == "atfarm.exe"]
        executable = ROOT / "target/debug/atfarm.exe"
        assert len(hosts) == 1 and Path(hosts[0]["ExecutablePath"]).resolve() == executable.resolve()
        report["canonical_binary_sha256"] = hashlib.sha256(executable.read_bytes()).hexdigest()
        report["controller_isolation"] = {"oracle_running": False, "auto_device_enabled": False}
        last_at = 0
        for _ in range(3):
            profile = api("spec01", "profile", device_id="ld-1")
            assert not profile["enabled"], "AUTO_DEVICE_ENABLED"
            assert profile["extensions"]["kht2_pin_profile"] == "coexist_autokht_10384", "PIN_PROFILE_CHANGED"
            snapshot = api("spec02", "snapshot", device_id="ld-1")
            deadline = time.monotonic() + 5
            while snapshot["captured_at_ms"] <= last_at and time.monotonic() < deadline:
                time.sleep(0.25)
                snapshot = api("spec02", "snapshot", device_id="ld-1")
            runtime = api("spec02", "telemetry", device_id="ld-1", app_id="kht2")
            assert runtime["runtime"]["attached"] and runtime["runtime"]["sha256_verified"], "PROVIDER_DETACHED"
            assert runtime["runtime"]["sha256_actual"] == PIN, "RUNTIME_PIN_MISMATCH"
            assert 0 <= int(time.time() * 1000) - snapshot["captured_at_ms"] < 10_000, "STALE_HOST_SNAPSHOT"
            assert snapshot.get("observation_mode") == "MANUAL_QA", "MANUAL_QA_OBSERVER_NOT_ACTIVE"
            assert snapshot["sha256_verified"] and snapshot["integrity_ok"], "SNAPSHOT_INTEGRITY_FAILED"
            assert snapshot["captured_at_ms"] > last_at, "SNAPSHOT_DID_NOT_ADVANCE"
            last_at = snapshot["captured_at_ms"]
            assert snapshot["main_quest"]["quest_id"] == 742
            assert not snapshot["main_quest"]["execution_ready"]
            assert snapshot["main_quest"]["objectives"][0]["current"] is None
            assert snapshot["quest_history_read_error"] is None
            for observation in snapshot["quest_progress_observations"]:
                assert observation["source"] == "PINNED_GAME_HISTORY"
                assert all(observation.get(k) is None for k in (
                    "quest_id", "objective_id", "target_template_key", "quest_epoch", "received_at_ms"))
            report["samples"].append({k: snapshot.get(k) for k in (
                "captured_at_ms", "observation_mode", "pid", "map_id", "level", "pk_mode",
                "sha256_verified", "integrity_ok", "read_latency_ms", "main_quest",
                "objective_progress", "quest_history_read_at_ms", "quest_history_read_error",
                "quest_progress_observations", "quest_safety", "live_task_summary",
            )})
            report["telemetry_response_keys"] = sorted(runtime)
            time.sleep(1.25)
        with sqlite3.connect((ROOT / "artifacts/runtime-data/atfarm.db").as_uri() + "?mode=ro",
                             uri=True) as connection:
            row = connection.execute(
                "SELECT id,quest_id,state,evidence_ref,character_key FROM quest_execution_checkpoints "
                "WHERE device_id=? AND session_key LIKE 'manual-qa:%' ORDER BY id DESC LIMIT 1",
                ("ld-1",)).fetchone()
            assert row and row[1] == 742 and row[3] == "MANUAL_QA_READ_ONLY_PROVIDER" and row[4] is None
            objectives = connection.execute(
                "SELECT objective_id,current_count,required_count,source "
                "FROM quest_objective_progress WHERE checkpoint_id=?", (row[0],)).fetchall()
            assert objectives == [("kill-con-do", None, 10, None)]
            report["checkpoint"] = {
                "quest_id": row[1], "state": row[2], "evidence_ref": row[3],
                "character_key": row[4], "objectives": objectives,
            }
            report["evidence_archive_rows"] = connection.execute(
                "SELECT count(*) FROM quest_progress_evidence WHERE device_id=?", ("ld-1",)).fetchone()[0]
            report["schema_version"] = connection.execute(
                "SELECT MAX(version) FROM schema_migrations").fetchone()[0]
        report["status"] = "VERIFIED_OBSERVATION"
        report["scope"] = "Live read-only provider/checkpoint integration only"
        report["pin_profile"] = "coexist_autokht_10384"
        report["expected_library_sha256"] = PIN
        report["actual_library_sha256"] = runtime["runtime"]["sha256_actual"]
    except Exception as error:
        report["status"] = "FAIL"
        report["error"] = str(error)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({k: report.get(k) for k in ("status", "scope", "error")}))
    return int(report["status"] == "FAIL")


if __name__ == "__main__":
    raise SystemExit(main())
