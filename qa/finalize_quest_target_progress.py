"""Summarize sanitized results, leaving raw RAM, logs and screenshots local."""
import hashlib
import json
import shutil
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-quest-target-progress-20261213"


def load(name):
    return json.loads((OUT / name).read_text(encoding="utf-8"))


def main():
    gates = load("final-gates/offline-gates.json")
    trial = load("live-safety-trial.json")
    restart = load("restart-after.json")
    sources = load("task-source-records.json")
    assert len(gates) == 5
    assert all(g["exit_code"] == 0 and g["build_inputs_unchanged"] for g in gates.values())
    binary = hashlib.sha256((ROOT / "target/debug/atfarm.exe").read_bytes()).hexdigest()
    lock = hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest()
    assert lock == "c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de"
    assert trial["canonical_binary_sha256"] == binary
    assert all(g["canonical_binary_sha256"] == binary for g in gates.values())
    assert trial["status"] == "PASS_LIVE_SAFETY_ONLY" and trial["disarmed_after"]
    assert restart["status"] == "PASS_CHECKPOINT_RESTART_ONLY"
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    with opener.open("http://127.0.0.1:4820/api/spec25/ui-evidence", timeout=10) as response:
        ui = json.load(response)["data"]
    with opener.open("http://127.0.0.1:4820/api/spec01/profile?device_id=ld-1", timeout=10) as response:
        current_profile = json.load(response)["data"]
    row = ui["state"]["row_text"]
    details = ui["state"]["info_text"]
    assert "#742" in row and "UNKNOWN/10" in row and "11/30" not in row
    assert "Quái mục tiêu" not in details
    screenshot_dir = OUT / "screenshots"
    screenshot_dir.mkdir(exist_ok=True)
    for surface in ("atfarm", "ldplayer"):
        shutil.copy2(
            ROOT / f"qa/verify-phase-b/b9/screenshots/quest-target-progress-release-{surface}.png",
            screenshot_dir / f"final-{surface}.png")
    trace = trial["trace"]
    report = {
        "acceptance": "FAIL_INCOMPLETE",
        "base_commit": "fd11fb1",
        "quest": {
            "task_id": 742, "group": "Nhiệm vụ Thế giới", "title": "Nhiệm vụ Khấu Chuẩn",
            "giver": "Xa Thái Quân", "objective_id": "kill-con-do", "kind": "KILL",
            "target": "Côn đồ", "catalog_template_id": 46, "runtime_template_key": 225986018,
            "required_count": 10, "current_count": None, "completion_state": "UNVERIFIED",
            "item_objective": None, "progress_binding": None, "next_quest_id": None,
            "workflow_version": 3, "workflow_verification": "DRAFT", "execution_ready": False,
        },
        "authority": {
            "definitions": "profiles/kht2/kb/f11_tasks.json:task_id=742",
            "entities": [
                "profiles/kht2/kb/npcs_catalog.json:template_id=46",
                "qa/verify-main-quest-live-20261212/task742-route-status.json",
            ],
            "raw_task_source_condition_counts": [
                {"task_id": r["task_id"], "conditions": len(r["conditions"])} for r in sources["records"]
            ],
            "unknown_chain": "Task742 -> kill-con-do -> template46/key225986018 -> NULL/10 -> UNVERIFIED",
            "neighbor_resource_task": {
                "task_id": 743, "requirement": "5 Côn đồ khẩu cung",
                "item_id": None, "transition_from_742": "UNVERIFIED",
            },
            "oracle": "Existing static source only; FightCountMonster config.tbData is not a verified game counter",
        },
        "offline_gates": {
            name: {k: g.get(k) for k in (
                "command", "exit_code", "tests_passed", "raw_log", "source_fingerprint")}
            for name, g in gates.items()
        },
        "canonical_binary_sha256": binary,
        "cargo_lock_sha256": lock,
        "live": {
            "result": trial["status"], "elapsed_seconds": trial["elapsed_seconds"],
            "pin_profile": trial["pin_profile"], "controller_isolation": trial["controller_isolation"],
            "stop_reason": trial["stop_reason"], "fresh_frames": len(trace),
            "training_confirmed_every_frame": all(s["pk_mode"] == "LUYEN_CONG" for s in trace),
            "combat_dispatches": max((s.get("execution_audit") or {}).get("combat_actions_dispatched", 0)
                                     for s in trace),
            "loot_dispatches": max((s.get("execution_audit") or {}).get("loot_actions_dispatched", 0)
                                   for s in trace),
            "observed_level": trace[-1]["level"], "observed_map": trace[-1]["map_id"],
            "server_clock": "UNVERIFIED", "event_server_build_applicability": "UNVERIFIED",
            "alternative_quest": "NO_VERIFIED_EXECUTABLE_WORKFLOW",
            "automation_disabled_after": trial["disarmed_after"],
        },
        "ui": {
            "row_owner": 742, "row_current_count": None,
            "cross_quest_11_of_30_removed": True, "unscoped_target_label_removed": True,
            "evidence_at_ms": ui["captured_at_ms"],
            "visual_check": "Manually inspected final ATFarm and LDPlayer PNGs; QA only",
        },
        "restart": restart,
        "profile_at_report": {
            "device_enabled": current_profile["enabled"],
            "enabled_task_ids": [t["task_id"] for t in current_profile["tasks"] if t["enabled"]],
            "note": "UI toggles changed after the controlled trial; preserve the newer operator state",
        },
        "unmet_live_acceptance": [
            "Game 1/10 == RAM 1/10 == UI 1/10",
            "Game 2/10 == RAM 2/10 == UI 2/10",
            "Game 10/10 == RAM 10/10 == UI 10/10",
            "Task742 completion and turn-in ACK",
            "Next task identity and workflow ACK",
            "Counter continuity across map change and game relogin",
            "Progression to Level76",
        ],
        "repository_scope": (
            "The workspace already contained extensive tracked and untracked integration. "
            "Only directly edited quest/telemetry modules, contracts, tests and sanitized QA "
            "artifacts are committed. Other inherited changes remain. The tested integrated "
            "workspace is not claimed to be reproducible from this milestone commit alone."
        ),
    }
    (OUT / "ACCEPTANCE_REPORT.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({
        "acceptance": report["acceptance"], "rust_tests": gates["cargo_test"]["tests_passed"],
        "frontend_tests": gates["desktop_test"]["tests_passed"], "binary_sha256": binary,
        "live": report["live"], "ui": report["ui"],
    }, ensure_ascii=True))


if __name__ == "__main__":
    main()
