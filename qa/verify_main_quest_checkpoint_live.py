"""Bounded real-host checkpoint verification. Does not claim quest completion."""
import hashlib
import argparse
import json
import subprocess
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-main-quest-live-20261212"
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def api(prefix, route, **params):
    url = "http://127.0.0.1:4820/api/" + prefix + "/" + route
    if params:
        url += "?" + urllib.parse.urlencode(params)
    with OPENER.open(url, timeout=10) as response:
        result = json.load(response)
    if not result["ok"]:
        raise RuntimeError(result.get("error"))
    return result["data"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quest-id", type=int, default=741)
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    started = time.time()
    report = {"scope": "REAL_HOST_OBSERVATION_CHECKPOINT_ONLY", "status": "FAIL",
              "quest_completion": "UNVERIFIED", "level76": "NOT_REACHED"}
    changed = False
    try:
        processes = subprocess.run(
            ["powershell", "-NoProfile", "-Command",
             "Get-Process | Where-Object { $_.ProcessName -match 'atfarm|AutoKHT|dnplayer' } "
             "| Select-Object ProcessName,Id,Path | ConvertTo-Json"],
            capture_output=True, text=True, check=True, creationflags=0x08000000,
        )
        rows = json.loads(processes.stdout)
        if isinstance(rows, dict):
            rows = [rows]
        assert not any("autokht" in row["ProcessName"].lower() for row in rows), "Oracle running"
        hosts = [row for row in rows if row["ProcessName"].lower() == "atfarm"]
        assert len(hosts) == 1 and Path(hosts[0]["Path"]).resolve() == (ROOT / "target/debug/atfarm.exe").resolve()
        profile = api("spec01", "profile", app_id="kht2", device_id="ld-1")
        assert not profile["enabled"], "Device already enabled"
        assert not any(task["enabled"] for task in profile["tasks"]), "Other task already enabled"
        assert profile["extensions"]["kht2_pin_profile"] == "coexist_autokht_10384"
        report["controller_isolation"] = {"processes": rows, "device_was_disabled": True,
                                          "only_task": "nv-chinhtuyen"}
        report["pin_profile"] = profile["extensions"]["kht2_pin_profile"]
        before_packs = set(api("spec03", "forensics", device_id="ld-1"))
        changed = True
        api("spec01", "toggle-task", app_id="kht2", device_id="ld-1",
            task_id="nv-chinhtuyen", enabled="true")
        api("spec01", "toggle-device", app_id="kht2", device_id="ld-1", enabled="true")
        snapshot = None
        while time.time() - started < 40:
            snapshot = api("spec02", "snapshot", device_id="ld-1")
            packs = set(api("spec03", "forensics", device_id="ld-1")) - before_packs
            if snapshot and packs and (snapshot.get("main_quest") or {}).get("checkpoint_saved_at_ms") is not None:
                break
            time.sleep(0.4)
        assert snapshot and snapshot["captured_at_ms"] >= started * 1000, "No fresh host snapshot"
        state = snapshot.get("main_quest")
        assert state and state["quest_id"] == args.quest_id, "Current quest changed; reconcile required"
        assert snapshot["sha256_verified"] and snapshot["integrity_ok"]
        assert state["checkpoint_saved_at_ms"] is not None, "Checkpoint missing"
        assert state["reason_code"] == "QUEST_OBJECTIVE_UNVERIFIED"
        assert not state["execution_ready"]
        assert args.quest_id in snapshot["pending_mission_progress"]
        assert not any(m["mission_id"] == args.quest_id for m in snapshot["active_missions"])
        report["snapshot"] = {key: snapshot.get(key) for key in (
            "captured_at_ms", "pid", "level", "map_id", "sect_id", "branch_id",
            "exp", "exp_next_level", "read_latency_ms", "main_quest")}
        matching = []
        for path in packs:
            directory = Path(path)
            incident = json.loads((directory / "incident.json").read_text(encoding="utf-8"))
            if incident["reason_code"] == state["reason_code"]:
                ring = json.loads((directory / "ring_buffer.json").read_text(encoding="utf-8"))
                matching.append((directory, ring))
        assert len(matching) == 1, "Expected one corresponding forensic receipt"
        directory, ring = matching[0]
        report["forensic_ref"] = directory.relative_to(ROOT).as_posix()
        report["recorded_game_actions"] = len(ring["recent_actions"])
        assert not ring["recent_actions"], "Unexpected game actions before unknown-state stop"
        report["status"] = "PASS_LIVE_OBSERVATION_CHECKPOINT"
    except Exception as error:
        report["error"] = str(error)
    finally:
        if changed:
            try:
                api("spec01", "toggle-device", app_id="kht2", device_id="ld-1", enabled="false")
                api("spec01", "toggle-task", app_id="kht2", device_id="ld-1",
                    task_id="nv-chinhtuyen", enabled="false")
                final_profile = api("spec01", "profile", app_id="kht2", device_id="ld-1")
                assert not final_profile["enabled"], "Device cleanup was not confirmed"
                assert not any(task["enabled"] for task in final_profile["tasks"]), \
                    "Task cleanup was not confirmed"
                report["device_disabled_after_test"] = True
            except Exception as error:
                report["cleanup_error"] = str(error)
                report["status"] = "FAIL"
        report["elapsed_seconds"] = round(time.time() - started, 3)
        report["canonical_binary_sha256"] = hashlib.sha256(
            (ROOT / "target/debug/atfarm.exe").read_bytes()).hexdigest()
        attempt = OUT / f"live-checkpoint-attempt-{time.time_ns()}.json"
        report["attempt_receipt"] = attempt.relative_to(ROOT).as_posix()
        attempt.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        (OUT / "live-checkpoint-report.json").write_text(
            json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(report["status"], report.get("error", ""))
    return int(report["status"] != "PASS_LIVE_OBSERVATION_CHECKPOINT")


if __name__ == "__main__":
    raise SystemExit(main())
