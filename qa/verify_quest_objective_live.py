"""Real canonical-host trial: preserve unknown progress and bound event uncertainty."""
import hashlib
import json
import subprocess
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-quest-target-progress-20261213"
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def api(prefix, route, **params):
    url = f"http://127.0.0.1:4820/api/{prefix}/{route}?" + urllib.parse.urlencode(params)
    with OPENER.open(url, timeout=10) as response:
        result = json.load(response)
    if not result["ok"]:
        raise RuntimeError(result.get("error"))
    return result["data"]


def main():
    report = {"mode": "EXCLUSIVE_ATFARM_VERIFICATION",
              "quest_completion": "UNVERIFIED", "level76": "UNVERIFIED", "trace": []}
    armed = False
    try:
        rows = json.loads(subprocess.check_output(
            ["powershell", "-NoProfile", "-Command",
             "Get-Process | Where-Object { $_.ProcessName -match 'atfarm|AutoKHT|dnplayer' } "
             "| Select-Object ProcessName,Id,Path | ConvertTo-Json"],
            text=True, creationflags=0x08000000))
        if isinstance(rows, dict):
            rows = [rows]
        assert not any("autokht" in row["ProcessName"].lower() for row in rows), "Oracle running"
        hosts = [row for row in rows if row["ProcessName"].lower() == "atfarm"]
        assert len(hosts) == 1 and Path(hosts[0]["Path"]).resolve() == (ROOT / "target/debug/atfarm.exe").resolve()
        report["canonical_binary_sha256"] = hashlib.sha256((ROOT / "target/debug/atfarm.exe").read_bytes()).hexdigest()
        profile = api("spec01", "profile", device_id="ld-1")
        assert not profile["enabled"] and not any(t["enabled"] for t in profile["tasks"])
        assert profile["extensions"]["kht2_pin_profile"] == "coexist_autokht_10384"
        report["controller_isolation"] = {"oracle_running": False, "only_task": "nv-chinhtuyen",
                                          "host_pid": hosts[0]["Id"],
                                          "emulator_pids": [r["Id"] for r in rows if r["ProcessName"] == "dnplayer"]}
        report["pin_profile"] = profile["extensions"]["kht2_pin_profile"]
        started = time.monotonic()
        after_ms = int(time.time() * 1000)
        armed = True
        api("spec01", "toggle-task", device_id="ld-1", task_id="nv-chinhtuyen", enabled="true")
        api("spec01", "toggle-device", device_id="ld-1", enabled="true")
        seen = None
        while time.monotonic() - started < 55:
            snapshot = api("spec02", "snapshot", device_id="ld-1")
            if snapshot and snapshot["captured_at_ms"] >= after_ms and snapshot["captured_at_ms"] != seen:
                seen = snapshot["captured_at_ms"]
                report["trace"].append({k: snapshot.get(k) for k in (
                    "captured_at_ms", "pid", "map_id", "position_mps", "level", "pk_mode",
                    "sha256_verified", "integrity_ok", "main_quest", "objective_progress",
                    "quest_safety", "execution_audit", "live_task_summary")})
                safety = snapshot.get("quest_safety") or {}
                if safety.get("state") == "NEEDS_ATTENTION":
                    report["stop_reason"] = (snapshot.get("main_quest") or {}).get("reason_code")
                    # Give the runner one tick to publish its forensic/status receipt.
                    time.sleep(0.6)
                    break
            statuses = api("spec03", "task-statuses", device_id="ld-1")
            if any(str(row.get("status", "")).upper() == "NEEDS_ATTENTION" for row in statuses):
                report["early_stop_statuses"] = statuses
                break
            time.sleep(0.25)
        report["elapsed_seconds"] = round(time.monotonic() - started, 3)
        report["task_statuses"] = api("spec03", "task-statuses", device_id="ld-1")
        trace = report["trace"]
        assert trace, "No fresh host observations"
        assert all(s["sha256_verified"] and s["integrity_ok"] for s in trace)
        assert all(s["pk_mode"] == "LUYEN_CONG" for s in trace), "Training ACK lost"
        assert all(s["main_quest"]["quest_id"] == 742 for s in trace)
        assert all(s["main_quest"]["objectives"][0]["current"] is None for s in trace)
        assert all("#742" in s["live_task_summary"]["active_task_label"] for s in trace)
        assert all("UNKNOWN/10" in s["live_task_summary"]["objective_summary"] for s in trace)
        assert all("11/30" not in s["live_task_summary"]["objective_summary"] for s in trace)
        assert all((s.get("execution_audit") or {}).get("combat_actions_dispatched", 0) == 0 for s in trace)
        assert trace[-1].get("quest_safety"), "Runner did not reach event observation; inspect host logs"
        assert trace[-1]["quest_safety"]["state"] == "NEEDS_ATTENTION", "No bounded uncertainty stop"
        assert report["stop_reason"] == "EVENT_ALTERNATIVE_UNAVAILABLE"
        report["status"] = "PASS_LIVE_SAFETY_ONLY"
    except Exception as error:
        report["status"] = "FAIL"
        report["error"] = str(error)
    finally:
        if armed:
            try:
                api("spec01", "toggle-device", device_id="ld-1", enabled="false")
                api("spec01", "toggle-task", device_id="ld-1", task_id="nv-chinhtuyen", enabled="false")
                final = api("spec01", "profile", device_id="ld-1")
                report["disarmed_after"] = not final["enabled"] and not any(t["enabled"] for t in final["tasks"])
                assert report["disarmed_after"]
            except Exception as error:
                report["cleanup_error"] = str(error)
        (OUT / "live-safety-trial.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({k: report.get(k) for k in ("status", "stop_reason", "elapsed_seconds", "error", "disarmed_after")}))


if __name__ == "__main__":
    main()
