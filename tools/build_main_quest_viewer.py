"""Embed the reviewed research snapshot and pinned graph library into one offline HTML."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/research/main-quest-lv1-76"


def load(name):
    return json.loads((OUT / (name + ".json")).read_text(encoding="utf-8"))


data = {
    "quests": load("MASTER_QUEST_CATALOG")["records"],
    "steps": load("QUEST_STEPS")["records"], "chains": load("QUEST_STEPS")["chains"],
    "branches": load("QUEST_BRANCHES")["records"],
    "edges": load("QUEST_DEPENDENCY_GRAPH")["records"],
    "maps": load("MAP_UNLOCK_REQUIREMENTS")["records"],
    "current": load("CURRENT_CHARACTER_RESEARCH"), "coverage": load("COVERAGE_REPORT"),
    "execution": load("CURRENT_QUEST_EXECUTION") if (OUT / "CURRENT_QUEST_EXECUTION.json").exists() else None,
    "safety": load("CURRENT_QUEST_SAFETY") if (OUT / "CURRENT_QUEST_SAFETY.json").exists() else None,
    "event_catalog": json.loads((ROOT / "profiles/kht2/data/EVENT_SCHEDULE_CATALOG.json").read_text(encoding="utf-8")),
    "transitions": load("OBSERVED_QUEST_TRANSITIONS")["records"] if (OUT / "OBSERVED_QUEST_TRANSITIONS.json").exists() else [],
    "implementation": load("IMPLEMENTATION_AUDIT") if (OUT / "IMPLEMENTATION_AUDIT.json").exists() else None,
    "sources": load("SOURCE_EVIDENCE")["records"],
    "conflicts": load("SOURCE_CONFLICTS")["records"], "levels": load("QUEST_LEVEL_INDEX"),
    "statuses": ["VERIFIED_RUNTIME", "VERIFIED_RESOURCE", "VERIFIED_OFFICIAL",
                 "CROSS_REFERENCED", "UNVERIFIED", "CONFLICT", "VERSION_MISMATCH"],
}
template = (ROOT / "tools/main_quest_viewer.html").read_text(encoding="utf-8")
payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
library = (OUT / "vendor/cytoscape.min.js").read_text(encoding="utf-8")
html = template.replace("__RESEARCH_DATA__", payload).replace("__CYTOSCAPE__", library)
(OUT / "QUEST_ROADMAP_LV1_76.html").write_text(html, encoding="utf-8")
print(f"Offline viewer: {len(html.encode('utf-8')):,} bytes")
