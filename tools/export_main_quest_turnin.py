"""Import a bounded live QA turn-in into the existing research graph, never runtime approval."""
import argparse
import hashlib
import json
import sqlite3
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/research/main-quest-lv1-76"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def export(before_path, after_path, quest_id, next_id, native_path, dialog_paths):
    before_doc, after_doc = read(before_path), read(after_path)
    before, after = before_doc["snapshots"][-1], after_doc["snapshots"][-1]
    for doc in (before_doc, after_doc):
        assert doc["mode"] == "read_only_observation"
        assert len(doc["snapshots"]) >= 3
        assert all(s["integrity_ok"] and s["sha256_verified"] for s in doc["snapshots"])
    assert before_doc["pid"] == after_doc["pid"]
    assert before_doc["sha256"] == after_doc["sha256"]
    assert before["role_name"] == after["role_name"]
    assert before["captured_at_ms"] < after["captured_at_ms"]
    assert quest_id in [t["task_id"] for t in before["task_sources"]]
    assert next_id not in [t["task_id"] for t in before["task_sources"]]
    assert all(quest_id not in [t["task_id"] for t in s["task_sources"]]
               and next_id in [t["task_id"] for t in s["task_sources"]]
               for s in after_doc["snapshots"])
    assert after["exp"] > before["exp"] and before["level"] == after["level"]
    changes = []
    for old in before["bag_items"]:
        new = next((i for i in after["bag_items"] if
                    (i["genre"], i["detail"], i["particular"], i["name"]) ==
                    (old["genre"], old["detail"], old["particular"], old["name"])), None)
        if old["place"] == 2 and new and old["count"] != new["count"]:
            changes.append({"name": old["name"], "before": old["count"], "after": new["count"],
                            "genre": old["genre"], "detail": old["detail"],
                            "particular": old["particular"]})
    native = read(native_path)
    receipt = native["receipt"]["Ok"]
    assert receipt["ok"] and receipt["dispatched_on_main_thread"] and receipt["uoper"] == 0x15
    assert native["operation"]["op"] == "native_answer_msg_sel"
    assert native["before"]["pid"] == before["pid"]
    speaker = native["before"]["dialog_text"].split(":", 1)[0]
    npcs = [n for n in native["before"]["nearby_npcs"]
            if n["name"] == speaker and n["runtime_kind"] == 6]
    assert len(npcs) == 1
    pages = [native["before"], native["after"][-1]]
    for path in dialog_paths:
        doc = read(path)
        assert doc["pid"] == before_doc["pid"] and doc["sha256"] == before_doc["sha256"]
        pages.append(doc["snapshots"][-1])
    assert all(s["captured_at_ms"] >= before["captured_at_ms"] for s in pages)
    refs = []
    for path in dict.fromkeys((before_path, after_path, native_path, *dialog_paths)):
        refs.append({"path": path.relative_to(ROOT).as_posix(),
                     "sha256": hashlib.sha256(path.read_bytes()).hexdigest()})
    source_id = f"live-task{quest_id}-turnin"
    transition = {
        "quest_id": quest_id, "next_quest_id": next_id, "verification": "VERIFIED_RUNTIME",
        "scope": "Observed task replacement, inventory consumption and EXP; not universal prerequisite",
        "attribution": "MANUAL_QA_WITH_ONE_PRODUCTION_NATIVE_MENU_ANSWER",
        "full_atfarm_autonomous_pass": False,
        "observed_level": after["level"], "minimum_unlock_level": None,
        "observed_at_ms": after["captured_at_ms"], "map_id": after["map_id"],
        "return_npc": {"name": npcs[0]["name"], "map_id": npcs[0]["map_id"],
                       "template_key": npcs[0]["template_key"]},
        "dialog_sequence": [{"dialog_id": p["active_dialog_id"],
                             "text": p["dialog_text"], "options": p["dialog_options"]}
                            for p in pages],
        "exp_before": before["exp"], "exp_after": after["exp"],
        "inventory_changes": changes, "kill_counter_current": None,
        "controller_isolation": "ATFarm device/tasks disabled; no AutoKHT process observed",
        "pin_profile": after_doc["pin_profile"], "binary_sha256": after_doc["sha256"],
        "source_refs": refs, "evidence_id": source_id, "execution_ready": False,
    }
    path = OUT / "OBSERVED_QUEST_TRANSITIONS.json"
    observed = read(path) if path.exists() else {"schema_version": 1, "records": []}
    observed["records"] = [r for r in observed["records"] if r["quest_id"] != quest_id] + [transition]
    write(path, observed)
    source = {
        "source_id": source_id, "kind": "live_qa_observation",
        "locator": path.relative_to(ROOT).as_posix(),
        "claim_scope": transition["scope"] + "; mixed QA attribution, not autonomous ATFarm acceptance",
        "sha256": hashlib.sha256(path.read_bytes()).hexdigest(), "verification": "VERIFIED_RUNTIME",
    }
    sources = read(OUT / "SOURCE_EVIDENCE.json")
    sources["records"] = [r for r in sources["records"] if r["source_id"] != source_id] + [source]
    write(OUT / "SOURCE_EVIDENCE.json", sources)
    edge = {
        "edge_id": f"observed:task:{quest_id}:task:{next_id}",
        "source": f"task:{quest_id}", "target": f"task:{next_id}",
        "relation": "SEQUENTIAL", "assertion": "observed_quest_transition",
        "is_executable_dependency": False, "verification": "VERIFIED_RUNTIME",
        "evidence_ids": [source_id],
    }
    graph = read(OUT / "QUEST_DEPENDENCY_GRAPH.json")
    graph["records"] = [r for r in graph["records"] if r["edge_id"] != edge["edge_id"]] + [edge]
    write(OUT / "QUEST_DEPENDENCY_GRAPH.json", graph)
    coverage = read(OUT / "COVERAGE_REPORT.json")
    coverage["counts"]["runtime_completed_quests"] = len(observed["records"])
    coverage["counts"]["observed_quest_transition_edges"] = len(observed["records"])
    coverage["runtime_completion_coverage"]["known"] = len(observed["records"])
    coverage["verification_scope"] = "Resource facts plus individually scoped live QA observations; autonomous execution remains unverified."
    write(OUT / "COVERAGE_REPORT.json", coverage)
    with sqlite3.connect(OUT / "QUEST_DATABASE.sqlite") as db:
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("INSERT INTO evidence VALUES (?,?) ON CONFLICT(source_id) DO UPDATE SET payload=excluded.payload",
                   (source_id, json.dumps(source, ensure_ascii=False)))
        db.execute("INSERT INTO edges VALUES (?,?,?,?,?,?) ON CONFLICT(edge_id) DO UPDATE SET payload=excluded.payload",
                   (edge["edge_id"], edge["source"], edge["target"], edge["relation"], 0,
                    json.dumps(edge, ensure_ascii=False)))
        db.execute("""CREATE TABLE IF NOT EXISTS observed_quest_transitions(
            quest_id INTEGER PRIMARY KEY REFERENCES quests(quest_id),
            next_quest_id INTEGER NOT NULL REFERENCES quests(quest_id),
            evidence_id TEXT NOT NULL REFERENCES evidence(source_id), payload TEXT NOT NULL)""")
        db.execute("INSERT INTO observed_quest_transitions VALUES (?,?,?,?) ON CONFLICT(quest_id) DO UPDATE SET next_quest_id=excluded.next_quest_id,evidence_id=excluded.evidence_id,payload=excluded.payload",
                   (quest_id, next_id, source_id, json.dumps(transition, ensure_ascii=False)))
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    return transition


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--before", type=Path, required=True)
    parser.add_argument("--after", type=Path, required=True)
    parser.add_argument("--quest-id", type=int, required=True)
    parser.add_argument("--next-id", type=int, required=True)
    parser.add_argument("--native-entry", type=Path, required=True)
    parser.add_argument("--dialog-trace", type=Path, nargs="+", required=True)
    args = parser.parse_args()
    export(args.before.resolve(), args.after.resolve(), args.quest_id, args.next_id,
           args.native_entry.resolve(), [p.resolve() for p in args.dialog_trace])
    print("Imported observed QA transition; autonomous execution remains unverified")


if __name__ == "__main__":
    main()
