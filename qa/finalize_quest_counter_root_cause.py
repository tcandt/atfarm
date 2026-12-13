"""Publish a sanitized diagnostic receipt; never upgrade history to Auto acceptance."""
import hashlib
import json
import time
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "qa/verify-quest-counter-root-cause-20261213"
LOCK = "c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de"


def read(name):
    return json.loads((OUT / name).read_text(encoding="utf-8"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    gates = read("verified-probe-gates/offline-gates.json")
    if len(gates) != 5 or any(
        gate["exit_code"] != 0 or not gate["build_inputs_unchanged"]
        or gate["cargo_lock_sha256"] != LOCK for gate in gates.values()
    ):
        raise RuntimeError("Five successful unchanged-input gates are required")
    if digest(ROOT / "Cargo.lock") != LOCK:
        raise RuntimeError("Cargo.lock changed")
    history = read("final-typed-history.json")
    retained = read("history-retention-final.json")
    retention_state = read("final-readonly.json")
    final = read("post-investigation-readonly.json")
    before = read("field-before-combat.json")
    after_kills = read("manual-system-2-readonly.json")
    third = read("manual-third-history.json")
    definitions = read("live-task-definitions.json")
    structured = read("live-task-and-structured-definitions.json")
    if not (history["pid"] == retained["pid"] == final["pid"]
            == third["pid"] == definitions["pid"] == retention_state["pid"]
            == structured["pid"]):
        raise RuntimeError("Retention observations belong to different game sessions")
    counts = [
        message["decoded_observation"]["reported_current"]
        for message in history["progress_messages"]
        if message["decoded_observation"] is not None
    ]
    if counts != [1, 2] or retained["progress_messages"]:
        raise RuntimeError("Historical 1/2 observations and later eviction not reproduced")
    if any(message["decoded_observation"]["authorizes_execution"]
           for message in history["progress_messages"]):
        raise RuntimeError("History must not authorize execution")
    if [message["decoded_observation"]["reported_current"]
        for message in third["progress_messages"]] != [3]:
        raise RuntimeError("The third manual observation is missing")
    if definitions["observations"][0]["definition"]["task_id"] != 742 or any(
        row["definition"] is None
        or row["definition"]["authorizes_execution"]
        or any(row["definition"]["primary_condition_ids"])
        or any(row["definition"]["secondary_condition_ids"])
        for row in definitions["observations"]
    ):
        raise RuntimeError("Expected zero condition IDs in live definitions")
    with urllib.request.urlopen(
        "http://127.0.0.1:4820/api/spec01/profile?device_id=ld-1", timeout=10
    ) as response:
        enabled = json.load(response)["data"]["enabled"]
    if enabled is not False:
        raise RuntimeError("Controller isolation no longer has enabled=false")
    isolation_checked_at_ms = time.time_ns() // 1_000_000
    snapshot = final["snapshots"][-1]
    quest = snapshot["main_quest"]
    objective = quest["objectives"][0]
    if quest["quest_id"] != 742 or quest["execution_ready"] \
            or objective["current"] is not None or objective["required"] != 10:
        raise RuntimeError("Final task identity or unresolved-counter state changed")
    records = final["task_source_diagnostics"]["records_hex"]
    source_rows = []
    for value in records:
        record = bytes.fromhex(value)
        integer = lambda at: int.from_bytes(record[at:at + 4], "little", signed=True)
        source_rows.append({
            "task_id": integer(0x58),
            "primary_conditions": integer(0),
            "secondary_conditions": integer(0x2c),
            "primary_condition_ids": [integer(0x5c + i * 4) for i in range(10)],
            "secondary_condition_ids": [integer(0x84 + i * 4) for i in range(10)],
        })
    changed = [
        index for index, (left, right) in enumerate(zip(
            before["ktask_readonly"], after_kills["ktask_readonly"], strict=True
        )) if left != right
    ]
    functions = {}
    static_files = [
        "counter-native-comparison.json", "chatdata-lua-producer.json",
        "chat-cache-storage.json", "chat-history-insert.json",
        "chat-history-ring.json", "chat-owned-buffers.json",
        "packed-progress-receive-candidates.json",
        "task-and-message-callers.json", "task-condition-construction.json",
        "packed-receive-destination.json",
    ]
    for name in static_files:
        for witness in read(name)["witnesses"]:
            if witness.get("coverage") == "unresolved_extent":
                continue
            if not witness["bytes_equal"]:
                raise RuntimeError("Static compatibility contradiction")
            functions[witness["entry"]] = {
                field: witness[field] for field in (
                    "entry", "bytes", "stock_sha256", "runtime_sha256", "bytes_equal"
                )
            }
    evidence_files = [
        *static_files, "final-typed-history.json", "history-retention-final.json",
        "final-readonly.json", "field-before-combat.json",
        "manual-system-2-readonly.json",
        "screenshots/manual-system-1-and-2.png",
        "screenshots/manual-system-3.png",
        "manual-third-history.json", "live-task-definitions.json",
        "resume-readonly.json", "manual-selection-readonly.json",
        "post-investigation-readonly.json",
        "live-task-and-structured-definitions.json",
        "post-validation-history.json",
        "verified-probe-gates/offline-gates.json",
    ]
    report = {
        "acceptance": "FAIL_INCOMPLETE",
        "base_commit": "4817db4",
        "scope": "Read-only root-cause investigation and QA probes; no runtime counter fix",
        "classification": {
            "gameplay": "MANUAL_QA",
            "history_reader": "VERIFIED_OBSERVATION_OF_HISTORY_ONLY",
            "pass_auto": False,
        },
        "controller_isolation": {
            "atfarm_checkbox": enabled,
            "checkbox_checked_at_ms": isolation_checked_at_ms,
            "checkbox_source": "Read-only local ATFarm profile API",
            "autokht_process_observed": False,
            "oracle_check_scope": "Absent from prior process check and current Windows app inventory",
            "pin_profile": history["pin_profile"],
            "game_process_unchanged_during_retention_trial": True,
        },
        "compatibility": {
            "stock_sha256": read(static_files[0])["stock_sha256"],
            "runtime_sha256": history["sha256"],
            "verified_function_ranges": list(functions.values()),
            "limitation": "Static byte equality does not establish live hook equivalence",
        },
        "source_observations": {
            "task_source": source_rows,
            "live_task_definitions": definitions["observations"],
            "native_condition_root_cause": (
                "Task definition has zero primary/secondary condition IDs. "
                "908650 exits on the first zero ID, so no KillerCondition is created. "
                "This does not exclude another progress source."
            ),
            "all_ktask_words_compared": len(before["ktask_readonly"]),
            "ktask_changed_indices_across_manual_kills": changed,
            "changed_word_semantics": "UNVERIFIED; none is bound to Task 742",
            "sumon_counter": "Independent packed KTask[3288] binding; cannot supply Task 742",
            "history_layout": {
                "root_rva": "0x1b1d5b4", "store_offset": "0x658",
                "vptr_rva": "0x147c5a0", "rtti": "18KWndMessageListBox",
                "array_offset": "0x78", "count_offset": "0x7c",
                "capacity_offset": "0x80",
                "record_text_offset": "0x264", "record_length_offset": "0x54",
                "observed_capacity": history["capacity"],
                "task_id": None, "objective_id": None,
                "universal_progress_binding": None,
            },
            "historical_reported_counts": counts,
            "retention_trial_reported_counts": [],
            "retention_trial_exp": retention_state["snapshots"][-1]["exp"],
            "subsequent_manual_reported_counts": [3],
            "third_kill_ktask_changed_indices": [
                index for index, (left, right) in enumerate(zip(
                    read("resume-readonly.json")["ktask_readonly"],
                    read("manual-selection-readonly.json")["ktask_readonly"],
                    strict=True,
                )) if left != right
            ],
            "retention_result": (
                "1/2 messages evicted with Task 742 active in the same process; "
                "a later manual action produced a new 3/10 history line"
            ),
            "history_probe_consistency": (
                "Current probe rejects pointer-array changes even when count/capacity stay constant. "
                "A separate post-validation live read succeeded; this does not retrospectively "
                "supply the missing contemporaneous Game/RAM/UI equality."
            ),
            "current_provider_counter": snapshot["main_quest"]["objectives"][0]["current"],
            "received_packet_task_identity": "NOT_ESTABLISHED",
            "native_candidate_9354b0": "Rejected: template says channel join, not quest progress",
            "native_candidate_9922a0": {
                "destination": "8d5c50 writes a separate tree at KPlayer+0x434c",
                "observed_tree_count": structured["separate_structured_update_tree"]["count"],
                "task_binding": None,
                "limitation": "An empty tree in this observation does not establish general semantics",
            },
        },
        "live_matrix": [
            {"game_message": f"{n}/10", "ram_history": f"{n}/10",
             "tool_ui": "UNKNOWN/10", "contemporaneous_three_way_pass": False}
            for n in (1, 2, 3)
        ] + [
            {"game_message": None, "ram_history": None, "tool_ui": None,
             "required_milestone": f"{n}/10", "contemporaneous_three_way_pass": False}
            for n in (10,)
        ],
        "final_state": {
            "level": snapshot["level"], "exp": snapshot["exp"],
            "map_id": snapshot["map_id"], "pk_mode": snapshot["pk_mode"],
            "task_id": quest["quest_id"], "progress_binding": None,
            "execution_ready": quest["execution_ready"],
            "task_completed": False, "task_turned_in": False,
            "next_task_verified": False, "level76_verified": False,
        },
        "remaining_evidence": [
            "Exact task/objective identity and lifetime for received progress",
            "Live source for counts after history eviction, map change and game relogin",
            "Contemporaneous Game = authoritative RAM = ATFarm UI at 1,2,3,10",
            "Completion and turn-in ACK, next task and Level 76",
            "Authoritative server clock and current S21/build event schedule applicability",
        ],
        "event_verification": {
            "server_clock": "UNVERIFIED", "schedule_applicability": "UNVERIFIED",
            "web_search": "No usable result returned",
            "direct_public_site_read": "https://kht2.tpl.vn/ timed out; no applicability established",
            "auto_clearance_changed": False,
        },
        "offline_gates": {
            name: {key: gate.get(key) for key in (
                "command", "exit_code", "tests_passed", "raw_log",
                "canonical_binary_sha256", "cargo_lock_sha256",
                "source_fingerprint", "build_inputs_unchanged",
            )} for name, gate in gates.items()
        },
        "local_evidence": [
            {"path": str((OUT / name).relative_to(ROOT)).replace("\\", "/"),
             "sha256": digest(OUT / name)} for name in evidence_files
        ],
        "unperformed": [
            "No injection, hooks, protection bypass, game RAM writes or native action dispatch",
            "No new fixtures or new unit tests used as live acceptance",
            "No runtime engine, UI, navigation, PK guard or execution binding changes",
            "No game/LDPlayer restart or Oracle gameplay",
        ],
        "tool_limitations": [
            "Prior screenshot helper expired; fresh Windows window selection and game capture succeeded",
            "Auto-review rejected an unverified menu-coordinate action; it was not retried or bypassed",
            "Post-build ATFarm checkbox checked through local API; ATFarm window placement not reverified",
        ],
        "repository_scope": (
            "Scoped diagnostic files only. Five gates exercised the inherited dirty "
            "integrated workspace, which is not claimed reproducible from this commit alone."
        ),
    }
    (OUT / "ACCEPTANCE_REPORT.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print("Saved sanitized FAIL_INCOMPLETE receipt; no Auto milestone credited")


if __name__ == "__main__":
    main()
