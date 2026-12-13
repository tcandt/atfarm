"""Publish sanitized verification receipts; leave raw observations local."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "qa/verify-quest-progress-runtime-20261213"


def read(name):
    return json.loads((OUT / name).read_text(encoding="utf-8"))


def main():
    gates = read("offline-final/offline-gates.json")
    before = read("live-provider.json")
    after = read("live-provider-after-restart.json")
    assert all(g["exit_code"] == 0 and g["build_inputs_unchanged"] for g in gates.values())
    assert before["status"] == after["status"] == "VERIFIED_OBSERVATION"
    assert before["canonical_binary_sha256"] == after["canonical_binary_sha256"]
    assert before["samples"][0]["pid"] == after["samples"][0]["pid"]
    assert before["actual_library_sha256"] == after["actual_library_sha256"]
    resumed = read("live-provider-final-map203-fresh.json")
    assert resumed["status"] == "VERIFIED_OBSERVATION"
    assert all(sample["map_id"] == 203 and sample["pk_mode"] == "LUYEN_CONG"
               for sample in resumed["samples"])
    callers = read("chat-store-callers.json")
    caller_facts = []
    for address, output in (
        ("0xba7e10", "history-caller-relative.c"),
        ("0xba91a0", "history-caller-second.c"),
    ):
        witness = next(row for row in callers["witnesses"] if row["entry"] == address)
        assert witness["bytes_equal"]
        selected = 0x10000 + int(address, 16)
        source = (OUT / output).read_text(encoding="utf-8")
        assert source.startswith(
            f"// Provider image base: 00010000; selected address: {selected:08x}\n")
        assert "func_0x00bb8900" in source
        assert witness["instructions"][0]["rva"] == address
        assert witness["instructions"][0]["mnemonic"] == "push"
        caller_facts.append({
            key: witness[key] for key in (
                "entry", "bytes", "extent_source", "bytes_equal",
                "stock_sha256", "runtime_sha256")
        } | {
            "provider_image_base": "0x10000",
            "provider_selected_address": hex(selected),
            "decompilation_sha256": hashlib.sha256(source.encode()).hexdigest(),
            "finding": "Chat formatting/distribution into the shared history store; no established quest lifetime identity",
        })
    lock_hash = hashlib.sha256((ROOT / "Cargo.lock").read_bytes()).hexdigest()
    assert lock_hash == "c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de"
    receipt = {
        "status": "FAIL_INCOMPLETE",
        "base_commit": "0902a633964496b8554f8986493ef4b45fe0e351",
        "branch": "codex/sumon-v3-prerequisites",
        "verified_scope": "Read-only MANUAL_QA runtime, UI observation and SQLite checkpoint integration",
        "pass_auto": False,
        "canonical_binary_sha256": before["canonical_binary_sha256"],
        "cargo_lock_sha256": lock_hash,
        "source_fingerprint": gates["host_build"]["source_fingerprint"],
        "controller_isolation": before["controller_isolation"],
        "pin_profile": before["pin_profile"],
        "library_sha256": before["actual_library_sha256"],
        "offline_gates": {
            name: {k: gate[k] for k in ("command", "exit_code", "elapsed_seconds", "source_fingerprint")}
            | ({"tests_passed": gate["tests_passed"]} if "tests_passed" in gate else {})
            for name, gate in gates.items()
        },
        "runtime": {
            "game_actions": 0,
            "host_restarted": True,
            "game_pid_unchanged": True,
            "game_or_emulator_restarted": False,
            "before": before["samples"],
            "after": after["samples"],
            "checkpoint_before": before["checkpoint"],
            "checkpoint_after": after["checkpoint"],
            "schema_version": after["schema_version"],
            "live_history_observation_count": 0,
            "live_history_persistence_with_nonempty_records": "UNVERIFIED",
            "latency_target_150ms": "NOT_ESTABLISHED",
        },
        "focused_static_callers": caller_facts,
        "static_limitations": [
            "The first absolute-address Ghidra output selected the wrong function and is excluded.",
            "Corrected decompilations use provider image base 0x10000 plus ELF RVA.",
            "Static caller inspection does not establish received TASK_REV identity or live progress binding.",
        ],
        "resumed_manual_qa": {
            "status": "FAIL_INCOMPLETE",
            "fresh_provider_samples": resumed["samples"],
            "controller_isolation": resumed["controller_isolation"],
            "evidence_archive_rows": resumed["evidence_archive_rows"],
            "game_or_emulator_restarted": False,
            "map_transition_observed": [200, 203],
            "new_kill_milestones": [],
            "combat_actions_executed": 0,
            "combat_selection": "AUTOMATIC_APPROVAL_REVIEW_REJECTED",
            "rejection_reason": "The clicked coordinate did not establish an unambiguous monster selection.",
            "rejected_action_retried_or_bypassed": False,
            "task742_current": None,
            "next_task": None,
            "observer_restart_reason": "MANUAL_QA_STOPPED_ON_CONTROLLER_OR_PIN_CHANGE",
            "qa_polling_limit_seconds": 5,
            "screenshots_local_only": [
                "screenshots/resumed-atfarm-map203.png",
                "screenshots/resumed-game-map203.png",
            ],
        },
        "manual_visual_observations": {
            "server_label": "S21. Kim Quy (07/11)",
            "build_label": "v10384",
            "map": "Biện Kinh",
            "task742_still_visible": True,
            "atfarm_mode_label": "MANUAL_QA",
            "atfarm_task742": "UNKNOWN/10",
            "atfarm_task1714": "11/30 VERIFIED_PROGRESS",
            "screenshots_local_only": [
                "screenshots/game-city.png", "screenshots/manual-qa-runtime.png",
                "screenshots/objective-sources.png",
            ],
        },
        "remaining": [
            "Task742 exact received-progress and acceptance-lifetime binding",
            "Contemporaneous Game/RAM/ATFarm UI 1/2/3/10 verification",
            "Nonempty live observation archive/restart verification",
            "Known-count continuity across map/task changes and relogin",
            "Task742 completion and turn-in ACK, actual next Task and Level76",
            "Verified current-server clock and S21 event-schedule applicability",
        ],
        "git_scope": (
            "Tests ran in the inherited dirty workspace. The scoped integration commit "
            "does not include all pre-existing untracked infrastructure and catalogs; "
            "these receipts do not establish a clean-checkout build."
        ),
    }
    (OUT / "ACCEPTANCE_REPORT.json").write_text(
        json.dumps(receipt, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"status": receipt["status"], "pass_auto": False,
                      "binary_sha256": receipt["canonical_binary_sha256"]}))


if __name__ == "__main__":
    main()
