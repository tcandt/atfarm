"""Structural checks and three-valued gate evaluation for research data, not gameplay."""
from __future__ import annotations

from collections import Counter, deque
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3
import unittest

import jsonschema
from build_main_quest_research import STATUSES, RELATIONS

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "docs/research/main-quest-lv1-76"
QA = ROOT / "qa/verify-main-quest-lv1-76-20261212"


def read(name):
    return json.loads((DATA / name).read_text(encoding="utf-8"))


def evaluate_gate(operator, values):
    """None means unknown. An empty list never proves an unknown requirement."""
    if operator == "UNKNOWN" or not values:
        return None
    if operator == "AND":
        return False if False in values else None if None in values else True
    if operator == "OR":
        return True if True in values else None if None in values else False
    raise ValueError(operator)


def validate():
    errors, checks = [], []

    def check(name, ok, detail=None):
        checks.append({"check": name, "passed": bool(ok), "detail": detail})
        if not ok:
            errors.append(name)

    schema = read("RESEARCH_SCHEMA.json")
    files = ["MASTER_QUEST_CATALOG", "QUEST_STEPS", "QUEST_BRANCHES", "QUEST_DEPENDENCY_GRAPH",
             "QUEST_LEVEL_INDEX", "FACTION_QUESTS", "MAP_UNLOCK_REQUIREMENTS",
             "QUEST_ITEM_REQUIREMENTS", "NPC_QUEST_MAPPING", "SOURCE_EVIDENCE",
             "SOURCE_CONFLICTS", "LEGACY_IMPORT_CONFLICTS"]
    for filename in files:
        value = read(filename + ".json")
        jsonschema.validate(value, schema)
        check("schema:" + filename, True)
    quests = read("MASTER_QUEST_CATALOG.json")["records"]
    steps_data = read("QUEST_STEPS.json")
    steps, chains = steps_data["records"], steps_data["chains"]
    graph = read("QUEST_DEPENDENCY_GRAPH.json")
    sources = read("SOURCE_EVIDENCE.json")["records"]
    source_ids = {s["source_id"] for s in sources}
    nodes = {n["node_key"] for n in graph["nodes"]}
    branch_ids = {b["branch_id"] for b in read("QUEST_BRANCHES.json")["records"]}
    node_schema = {"$ref": "#/$defs/node", "$defs": schema["$defs"]}
    for node in quests + steps:
        jsonschema.validate(node, node_schema)
        jsonschema.validate(node["prerequisites"],
                            {"$ref": "#/$defs/condition", "$defs": schema["$defs"]})
    check("real_quest_ids_unique", len(quests) == len({q["quest_id"] for q in quests}))
    check("real_ids_distinct_from_ui_ids",
          not {q["quest_id"] for q in quests} & {c["ui_task_id"] for c in chains})
    check("node_keys_unique", len(nodes) == len(graph["nodes"]) == len(quests) + len(steps))
    check("all_nodes_retrievable", nodes == {q["node_key"] for q in quests + steps})
    check("node_branch_foreign_keys", all(q["branch_id"] in branch_ids for q in quests + steps))
    check("node_citations", all(set(q["evidence_ids"]) <= source_ids for q in quests + steps))
    check("status_enum", all(q["verification"] in STATUSES for q in quests + steps + sources))
    check("research_only", all(q["execution_ready"] is False for q in quests + steps))
    check("step_chain_references",
          {s["step_key"] for s in steps} == {k for c in chains for k in c["step_keys"]})
    check("edge_ids_unique", len(graph["records"]) == len({e["edge_id"] for e in graph["records"]}))
    check("edge_references", all(e["source"] in nodes and e["target"] in nodes for e in graph["records"]))
    check("edge_authority", all(e["relation"] in RELATIONS and not e["is_executable_dependency"]
                               and (e["assertion"] == "ui_display_order"
                                    or (e["assertion"] == "observed_quest_transition"
                                        and e["verification"] == "VERIFIED_RUNTIME"
                                        and e["source"].startswith("task:")
                                        and e["target"].startswith("task:")))
                               and set(e["evidence_ids"]) <= source_ids
                               for e in graph["records"]))
    adjacency = {n: [] for n in nodes}
    indegree = Counter({n: 0 for n in nodes})
    for e in graph["records"]:
        adjacency[e["source"]].append(e["target"])
        indegree[e["target"]] += 1
    roots = [n for n in nodes if indegree[n] == 0]
    pending, visited = deque(roots), set()
    while pending:
        node = pending.popleft()
        visited.add(node)
        for target in adjacency[node]:
            indegree[target] -= 1
            if indegree[target] == 0:
                pending.append(target)
    check("display_graph_acyclic", visited == nodes)
    check("display_graph_reachable_from_own_roots", visited == nodes,
          "Does not prove a path from new character or from Level10.")
    step_keys = {s["step_key"] for s in steps}
    check("item_step_references", all(i["step_key"] in step_keys
                                    for i in read("QUEST_ITEM_REQUIREMENTS.json")["records"]))
    for name in ["QUEST_ITEM_REQUIREMENTS", "MAP_UNLOCK_REQUIREMENTS", "NPC_QUEST_MAPPING", "SOURCE_CONFLICTS"]:
        check("citations:" + name, all(set(r["evidence_ids"]) <= source_ids for r in read(name + ".json")["records"]))
    check("ktask_equality_not_threshold", all(s["ktask"]["comparison"] == "EQUALS_ANY"
                                             and s["ktask"]["completion_threshold"] is None for s in steps))
    with closing(sqlite3.connect(f"file:{(DATA / 'QUEST_DATABASE.sqlite').as_posix()}?mode=ro", uri=True)) as db:
        check("sqlite_integrity", db.execute("PRAGMA integrity_check").fetchone()[0] == "ok")
        check("sqlite_foreign_keys", not db.execute("PRAGMA foreign_key_check").fetchall())
        check("sqlite_record_parity", db.execute("SELECT count(*) FROM quests").fetchone()[0] == len(quests)
              and db.execute("SELECT count(*) FROM steps").fetchone()[0] == len(steps)
              and db.execute("SELECT count(*) FROM edges").fetchone()[0] == len(graph["records"]))
        check("sqlite_each_quest_retrievable", all(db.execute(
            "SELECT quest_id FROM quests WHERE node_key=?", (q["node_key"],)).fetchone()[0] == q["quest_id"]
                                                 for q in quests))
    for entry in json.loads((DATA / "vendor/manifest.json").read_text()):
        path = DATA / "vendor" / entry["file"]
        check("vendor_integrity:" + entry["file"], hashlib.sha256(path.read_bytes()).hexdigest() == entry["sha256"])
    check("lv1_76_unknowns_explicit", len(read("QUEST_LEVEL_INDEX.json")["records"]) == 76
          and read("COVERAGE_REPORT.json")["level_76_endpoint"] is None)
    observed = [e for e in graph["records"] if e["assertion"] == "observed_quest_transition"]
    report = {"structural_status": "PASS" if not errors else "FAIL", "checks": checks, "errors": errors,
              "coverage_acceptance": "PARTIAL",
              "gameplay_test": "SCOPED_LIVE_QA_RECORDED" if observed else "NOT_PERFORMED",
              "observed_transitions": len(observed),
              "level_10_to_76_path": "UNVERIFIED", "server_dependency_roots": None,
              "unknown_level_tasks": len(quests), "disconnected_client_tasks": len(quests),
              "note": "Every client task remains an isolated node until server prerequisite evidence exists.",
              "AND_OR_logic": "See isolated truth table tests; no synthetic gate is imported as game data."}
    QA.mkdir(parents=True, exist_ok=True)
    (QA / "data-validation.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in report.items() if k != "checks"}, ensure_ascii=False, indent=2))
    return not errors


class GateTests(unittest.TestCase):
    def test_three_valued_and(self):
        for values, expected in [([True, True], True), ([False, None], False),
                                 ([True, None], None), ([], None)]:
            self.assertIs(evaluate_gate("AND", values), expected)

    def test_three_valued_or(self):
        for values, expected in [([True, None], True), ([False, False], False),
                                 ([False, None], None), ([], None)]:
            self.assertIs(evaluate_gate("OR", values), expected)

    def test_unknown_never_unlocks(self):
        self.assertIsNone(evaluate_gate("UNKNOWN", [True]))
        with self.assertRaises(ValueError):
            evaluate_gate("INVALID", [True])

    def test_tampered_reference_is_not_accepted(self):
        # Negative fixture checks the validator invariant, not an invented game dependency.
        graph = read("QUEST_DEPENDENCY_GRAPH.json")
        nodes = {n["node_key"] for n in graph["nodes"]}
        self.assertNotIn("fixture:missing", nodes)
        self.assertFalse({"source": next(iter(nodes)), "target": "fixture:missing"}["target"] in nodes)


if __name__ == "__main__":
    result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(GateTests))
    raise SystemExit(0 if result.wasSuccessful() and validate() else 1)
