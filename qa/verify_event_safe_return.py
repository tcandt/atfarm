"""Bounded canonical ATFarm safety-return QA. Never grants combat validation."""
import hashlib
import argparse
import json
import subprocess
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-event-awareness-20261213"
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def api(prefix, route, **params):
    url = "http://127.0.0.1:4820/api/" + prefix + "/" + route
    with OPENER.open(url + "?" + urllib.parse.urlencode(params), timeout=10) as response:
        result = json.load(response)
    if not result["ok"]:
        raise RuntimeError(result.get("error"))
    return result["data"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--duration", type=int, default=60)
    parser.add_argument("--output", default="live-safe-return.json")
    parser.add_argument("--gates", default="release-check")
    parser.add_argument("--probe", default="observed-safety.json")
    parser.add_argument("--out-dir", type=Path, default=OUT)
    args = parser.parse_args()
    if not 1 <= args.duration <= 210 or Path(args.output).name != args.output:
        raise ValueError("Bounded duration and a local output filename required")
    output = args.out_dir / args.output
    if output.exists():
        raise ValueError("Preserve prior live evidence; select a new output filename")
    report = {
        "scope": "CANONICAL_ATFARM_BOUNDED_EVENT_RETURN",
        "status": "UNVERIFIED", "pass_auto_quest": False,
        "level76_completed": False, "trace": [], "maximum_seconds": args.duration,
    }
    changed = False
    try:
        process_rows = json.loads(subprocess.check_output([
            "powershell", "-NoProfile", "-Command",
            "Get-Process | Where-Object { $_.ProcessName -match '^(atfarm|AutoKHT|AutoKiemHiepTinh|dnplayer)$' } "
            "| Select-Object ProcessName,Id,Path | ConvertTo-Json"
        ], text=True, creationflags=0x08000000))
        if isinstance(process_rows, dict):
            process_rows = [process_rows]
        if any(row["ProcessName"].lower().startswith("auto") for row in process_rows):
            raise ValueError("Reference controller must be absent")
        hosts = [row for row in process_rows if row["ProcessName"].lower() == "atfarm"]
        binary = ROOT / "target/debug/atfarm.exe"
        if len(hosts) != 1 or Path(hosts[0]["Path"]).resolve() != binary.resolve():
            raise ValueError("Expected exactly one canonical host")
        gates = json.loads((args.out_dir / args.gates / "offline-gates.json").read_text(encoding="utf-8"))
        binary_hash = hashlib.sha256(binary.read_bytes()).hexdigest()
        if not all(g["exit_code"] == 0 and g["build_inputs_unchanged"]
                   and g["canonical_binary_sha256"] == binary_hash for g in gates.values()):
            raise ValueError("Canonical binary must match all five passed gates")
        before = api("spec01", "profile", device_id="ld-1")
        if before["enabled"] or any(t["enabled"] for t in before["tasks"]):
            raise ValueError("Expected an initially disarmed device and tasks")
        if before["extensions"].get("kht2_pin_profile") != "coexist_autokht_10384":
            raise ValueError("Explicit approved pin selection required")
        if before["extensions"].get("main_quest", {}).get("combat_validation") is not None:
            raise ValueError("Combat validation must remain disabled")
        probe = json.loads((args.out_dir / args.probe).read_text(encoding="utf-8"))
        observation = probe["snapshots"][-1]
        if observation.get("quest_safety", {}).get("state") != "RETURNING_TO_SAFETY":
            raise ValueError("Expected pending safety return, not an executable quest")
        report["controller_isolation"] = {
            "oracle_absent": True, "canonical_host_count": 1,
            "initially_disarmed": True, "combat_validation_enabled": False,
        }
        report["canonical_binary_sha256"] = binary_hash
        report["pin_profile"] = "coexist_autokht_10384"
        changed = True
        api("spec01", "toggle-task", device_id="ld-1", task_id="nv-chinhtuyen", enabled="true")
        started = time.time()
        api("spec01", "toggle-device", device_id="ld-1", enabled="true")
        previous_at = None
        report["started_at_ms"] = int(started * 1000)
        while time.time() - started < args.duration:
            snapshot = api("spec02", "snapshot", device_id="ld-1")
            if snapshot and snapshot["captured_at_ms"] >= started * 1000 and snapshot["captured_at_ms"] != previous_at:
                previous_at = snapshot["captured_at_ms"]
                report["trace"].append({key: snapshot.get(key) for key in (
                    "captured_at_ms", "level", "map_id", "pk_mode", "position_mps",
                    "is_moving", "quest_safety", "main_quest", "objective_progress",
                    "execution_audit", "read_latency_ms",
                )})
                safety = snapshot.get("quest_safety") or {}
                if safety and snapshot.get("map_id") in safety.get("safe_maps", []) and safety.get("state") in (
                    "RECOVERY_COOLDOWN", "WAITING_TRAINING_ACK", "WAITING_EVENT_END", "READY"
                ):
                    report["safe_map_ack"] = snapshot["map_id"]
                    report["stop_reason"] = "SAFE_DESTINATION_OBSERVED"
                    break
                if safety.get("state") not in (None, "RETURNING_TO_SAFETY"):
                    report["stop_reason"] = safety.get("state")
                    break
            statuses = api("spec03", "task-statuses", device_id="ld-1")
            report["last_statuses"] = statuses
            if any("NEEDS_ATTENTION" in str(status).upper() for status in statuses):
                report["stop_reason"] = "ENGINE_NEEDS_ATTENTION"
                break
            time.sleep(0.25)
        report["elapsed_seconds"] = round(time.time() - started, 3)
        report["status"] = "OBSERVED_LIVE" if report["trace"] else "FAIL_NO_FRESH_SNAPSHOT"
        if "safe_map_ack" not in report:
            report["safe_return_verification"] = "FAILED_OR_UNVERIFIED"
        else:
            report["safe_return_verification"] = "SAFE_MAP_ACK_OBSERVED"
    except Exception as error:
        report["status"] = "FAIL"
        report["error"] = str(error)
    finally:
        if changed:
            try:
                api("spec01", "toggle-device", device_id="ld-1", enabled="false")
                api("spec01", "toggle-task", device_id="ld-1", task_id="nv-chinhtuyen", enabled="false")
                final = api("spec01", "profile", device_id="ld-1")
                report["disarmed_after"] = not final["enabled"] and not any(t["enabled"] for t in final["tasks"])
                if not report["disarmed_after"]:
                    raise ValueError("Controller disarm not confirmed")
            except Exception as error:
                report["cleanup_error"] = str(error)
        output.write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: report.get(k) for k in (
        "status", "stop_reason", "safe_map_ack", "disarmed_after", "error", "cleanup_error"
    )}))
    return 1 if report.get("cleanup_error") or report["status"] == "FAIL" else 0


if __name__ == "__main__":
    raise SystemExit(main())
