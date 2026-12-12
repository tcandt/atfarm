"""Build an evidence-scoped research database. Never consumed by the live runner."""
from __future__ import annotations

from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import sqlite3
from contextlib import closing

import extract_kht2_kb as kb
from extract_spec07_kb import parse_action_location

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs/research/main-quest-lv1-76"
QA = ROOT / "qa/verify-main-quest-lv1-76-20261212"
STATUSES = ["VERIFIED_RUNTIME", "VERIFIED_RESOURCE", "VERIFIED_OFFICIAL",
            "CROSS_REFERENCED", "UNVERIFIED", "CONFLICT", "VERSION_MISMATCH"]
RELATIONS = ["SEQUENTIAL", "PARALLEL", "AND_GATE", "OR_GATE", "LEVEL_GATE",
             "ITEM_GATE", "MAP_GATE", "FACTION_GATE", "CHOICE_GATE", "OPTIONAL", "REPEATABLE"]


def load(path):
    return json.loads((ROOT / path).read_text(encoding="utf-8"))


def dump(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def clean(text):
    return re.sub(r"<[^>]*>", "", text).strip().lstrip("*").strip()


def envelope(records, **extra):
    return {"schema_version": 1, "scope": "research_only_not_runtime_dispatch",
            "as_of_date": "2026-12-12", **extra, "records": records}


def build():
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "branches").mkdir(exist_ok=True)
    settings, settings_meta = kb.unpack_pak(QA / "settings_c.pak")
    ui, ui_meta = kb.unpack_pak(QA / "ui.pak")
    script, script_meta = kb.unpack_pak(QA / "script_c.pak")
    fresh = kb.extract_quests(settings, ui)
    old = load("profiles/kht2/kb/quests_catalog.json")
    old_spawns = load("profiles/kht2/kb/monster_spawns.json")
    maps = load("profiles/kht2/kb/maps_catalog.json")["maps"]
    spawns = {"spawns": parse_action_location(kb.tcvn3_to_utf8(script[0x8C0D2783]),
                                            {m["map_id"]: m["name"] for m in maps})}
    runtime = load("qa/verify-main-quest-lv1-76-20261212/runtime-readonly.json")
    live_ids = {m["mission_id"] for s in runtime["samples"] for m in s["missions"]}
    evidence = []

    def source(sid, kind, locator, scope, **extra):
        evidence.append({"source_id": sid, "kind": kind, "locator": locator,
                         "claim_scope": scope, **extra})

    source("resource-task-index", "current_mobile_resource", "settings_c.pak:0x0590604d",
           "Client task IDs, titles and raw task type only. Blank server conditions stay unknown.",
           sha256=hashlib.sha256(settings[0x0590604D]).hexdigest(),
           archive_sha256=settings_meta["sha256"], verification="VERIFIED_RESOURCE")
    source("resource-ui-map", "current_mobile_resource", "ui.pak:0x01487150",
           "Equality mapping from KTask value to display step. Not completion thresholds or server prerequisites.",
           sha256=hashlib.sha256(ui[0x01487150]).hexdigest(),
           archive_sha256=ui_meta["sha256"], verification="VERIFIED_RESOURCE")
    source("resource-targets", "current_mobile_resource", "ui.pak:0x9162ccce",
           "Task-specific instruction text and ActionPoint lookup keys; talk is not entity Kind.",
           sha256=hashlib.sha256(ui[0x9162CCCE]).hexdigest(),
           archive_sha256=ui_meta["sha256"], verification="VERIFIED_RESOURCE")
    source("resource-spawns", "current_mobile_resource", "script_c.pak:0x8c0d2783",
           "Static candidate positions, never a live spawn or accessibility guarantee.",
           sha256=hashlib.sha256(script[0x8C0D2783]).hexdigest(),
           archive_sha256=script_meta["sha256"], verification="VERIFIED_RESOURCE")
    source("local-maps", "local_resource_projection", "profiles/kht2/kb/maps_catalog.json",
           "Map names and previously decoded portal declarations; current traversal unverified.",
           sha256=digest(ROOT / "profiles/kht2/kb/maps_catalog.json"), verification="UNVERIFIED")
    source("runtime-observation", "read_only_runtime", str(QA.relative_to(ROOT) / "runtime-readonly.json"),
           "Three pinned snapshots: active mission identity, level, map, KTask 1/1002. No quest completion test.",
           sha256=digest(QA / "runtime-readonly.json"), verification="VERIFIED_RUNTIME",
           game_actions=0, pin_profile=runtime["pin_profile"], binary_sha256=runtime["sha256"])
    source("legacy-stage-audit", "local_source_audit", "profiles/kht2/data/main-quest/",
           "Legacy mission_id values overlap UI IDs; verified:true is not inherited.",
           verification="UNVERIFIED")
    # Short external claims only; resource text below is independently parsed from local game bytes.
    source("official-fengdu", "official_mobile_manual",
           "https://kiemhieptinh2.vn/huong-dan-nhiem-vu-phong-do-quy-thanh",
           "Main quest hand-in: 10 Phá Ma Chú for Trương Đình; Du Hồn in Phong Ma tầng 2; Xá Lợi 1 then 2; Thiên Phật Châu 2; later chapter temporarily unopened.",
           verification="VERIFIED_OFFICIAL", version_applicability="manual linked APK release_10384_1.0.432; server gates unproved",
           observed_via="Browser DOM, 2026-12-12", content_hash=None)
    source("official-gongsun", "official_mobile_manual",
           "https://kiemhieptinh2.vn/huong-dan-nhiem-vu-cong-ton-thu",
           "Published Công Tôn Thư branch exists. Unlock level and live server requirements not established by this review.",
           verification="VERIFIED_OFFICIAL", observed_via="Browser DOM, 2026-12-12",
           version_applicability="mobile manual; no build hash")
    source("official-fengxiang", "official_mobile_manual",
           "https://kiemhieptinh2.vn/huong-dan-nhiem-vu-phuong-tuong-nhanh-1",
           "Candidate URL redirects to homepage; branch manual not acquired. No Level 76 endpoint established.",
           verification="UNVERIFIED", observed_via="Browser navigation redirected to homepage, 2026-12-12",
           version_applicability="mobile manual; no build hash")
    source("pc-vn", "pc_reference",
           "https://jx2.zing.vn/huong-dan/nhiem-vu/nhiem-vu-the-gioi.html",
           "PC world-quest taxonomy is a research lead, not a Mobile unlock rule.",
           verification="VERSION_MISMATCH", version_applicability="JX2 PC")
    source("pc-cn", "pc_reference", "https://jx2.xoyo.com/",
           "Chinese PC reference discovery; no client-10384 rule imported.",
           verification="VERSION_MISMATCH", version_applicability="Chinese PC; detailed quest evidence not acquired")
    source("pc-tw", "pc_reference", "https://jx2.chinesegamer.net/",
           "Taiwan PC reference discovery; detailed quest pages not acquired.",
           verification="UNVERIFIED", version_applicability="Taiwan PC; no Mobile equivalence")
    source("immortal-mobile", "other_mobile_reference", "https://jx2mobile.com/vi/",
           "Other Mobile localization has similar named branches. HTTPS fetch encountered expired certificate; no bypass.",
           verification="VERSION_MISMATCH", version_applicability="JX2 Immortal; build unknown")
    source("user-leads", "operator_supplied_images", "13 images attached to this research request",
           "Branch and item leads only. PC level bands and proposed module diagrams are not observed Mobile requirements.",
           verification="UNVERIFIED")
    source("reference-autokht", "static_reference",
           "mcp/workspace/mvmp_20_goals_logic/rust_blueprint/evidence/d0b72e02a766b862.json",
           "PCs 2906/2927 associate BuyShopItem 10 Phá Ma Chú with main task 761, not Sumon combat.",
           sha256=digest(ROOT / "mcp/workspace/mvmp_20_goals_logic/rust_blueprint/evidence/d0b72e02a766b862.json"),
           verification="VERIFIED_RESOURCE", version_applicability="historical static Oracle; no internal offsets reused")

    def family(title):
        names = {
            "Tân thủ sơ nhập": "newbie", "Nhiệm vụ Khấu Chuẩn": "kou-zhun",
            "Nhiệm vụ Phạm Trọng Yêm": "fan-zhongyan", "Nhiệm vụ Vương Nghiệp Vĩ": "wang-yeye",
            "Nhiệm Vụ Hạ Hầu Cầm": "xiahou-qin", "Nhiệm vụ Công Tôn Thư": "gongsun-shu",
            "Nhiệm vụ Trương Bá Hán": "zhang-bahan", "Nhiệm vụ Phong Đô Quỷ Thành": "fengdu",
            "Nhiệm vụ Trịnh Quán Chi": "zheng-guanzhi", "Nhiệm vụ Phượng Tường": "fengxiang",
            "Nhiệm vụ Bách Hiểu Sinh": "bai-xiaosheng", "Nhiệm vụ Viễn Tinh": "yuan-xing",
            "Nhiệm vụ Thiên Môn Trận": "tianmen", "Nhiệm vụ kỹ năng sống": "life-skill",
        }
        if title in names:
            return names[title]
        if any(s in title for s in ["Thiếu Lâm", "Võ Đang", "Đường Môn", "Ngũ Độc", "Nga My", "Cái Bang", "Dương Môn"]):
            return "faction"
        if title in ("Nhiệm vụ Sư môn", "Nhiệm vụ Thương Hội"):
            return "daily-context"
        return "side-context"

    ui_families = {
        1000002: "newbie", 1000015: "bianjing-unrest", 1000016: "fengdu",
        **dict.fromkeys(range(1000010, 1000015), "faction"),
        **dict.fromkeys(range(1000123, 1000127), "wang-yeye"),
        **dict.fromkeys(range(1000127, 1000132), "kou-zhun"),
        **dict.fromkeys(range(1000132, 1000138), "bai-xiaosheng"),
        **dict.fromkeys(range(1000138, 1000140), "xiahou-qin"),
        **dict.fromkeys(range(1000140, 1000144), "fan-zhongyan"),
        **dict.fromkeys(range(1000144, 1000158), "gongsun-shu"),
        **dict.fromkeys(range(1000158, 1000165), "xiahou-qin"),
        **dict.fromkeys(range(1000165, 1000168), "zhang-bahan"),
        1000168: "xiahou-qin", 1000169: "yuan-xing",
        **dict.fromkeys(range(1000170, 1000182), "zhuge-qi"),
        1000182: "faction", 1000183: "faction", 1000205: "faction",
        **dict.fromkeys(range(1000184, 1000205), "zheng-guanzhi"),
        1000210: "zheng-guanzhi",
        **dict.fromkeys(range(1000217, 1000245), "fengxiang"),
        1000246: "fengxiang",
    }
    branch_names = {
        "newbie": "Dã Tẩu / Tân thủ", "faction": "Gia nhập môn phái",
        "kou-zhun": "Khấu Chuẩn", "fan-zhongyan": "Phạm Trọng Yêm",
        "wang-yeye": "Vương Nghiệp Vĩ", "xiahou-qin": "Hạ Hầu Cầm",
        "gongsun-shu": "Công Tôn Thư", "zhang-bahan": "Trương Bá Hán",
        "fengdu": "Giang Tân / Phong Đô", "zhuge-qi": "Gia Cát Kỳ",
        "zheng-guanzhi": "Trịnh Quán Chi / Đại Lý", "fengxiang": "Phượng Tường (3 nhánh)",
        "bai-xiaosheng": "Bách Hiểu Sinh / Trường Ca", "yuan-xing": "Viễn Tinh",
        "tianmen": "Thiên Môn Trận", "life-skill": "Kỹ năng sống",
        "bianjing-unrest": "Biến loạn Biện Kinh", "daily-context": "Hằng ngày (ngoài chính tuyến)",
        "side-context": "Phụ / chưa phân loại",
    }
    targets = {}
    for lineno, line in enumerate(kb.tcvn3_to_utf8(ui[0x9162CCCE]).splitlines(), 1):
        cols = line.split("\t")
        if cols and cols[0].strip().isdigit() and len(cols) >= 3:
            qid = int(cols[0].strip())
            targets[qid] = {"text": cols[2].strip(), "line": lineno,
                            "mother_id": int(cols[1]) if cols[1].isdigit() else None}

    quest_rows = []
    for lineno, line in enumerate(kb.tcvn3_to_utf8(settings[0x0590604D]).splitlines()[2:], 3):
        cols = line.split("\t")
        if len(cols) < 2 or not cols[1].isdigit():
            continue
        qid = int(cols[1])
        target = targets.get(qid, {})
        aps = [{"lookup_key": key.strip(), "verb_token": verb.strip(),
                "label": label.strip(), "entity_kind": None,
                "locations": []}
               for key, verb, label in re.findall(r"<ActionPoint=([^,>]+),([^>]+)>([^<]*)</ActionPoint>", target.get("text", ""))]
        for ap in aps:
            seen = set()
            for pos in spawns["spawns"]:
                if pos["key"] != ap["lookup_key"]:
                    continue
                identity = (pos["map_id"], pos["x_mps"], pos["y_mps"])
                if identity in seen:
                    continue
                seen.add(identity)
                ap["locations"].append({k: pos[k] for k in ["map_id", "map_name", "x_map", "y_map", "x_mps", "y_mps"]})
        bid = family(cols[0])
        row = {
            "node_key": f"task:{qid}", "quest_id": qid, "ui_task_id": None,
            "name_vi": cols[0], "name_original": None, "chain_id": bid,
            "branch_id": bid, "step_id": None, "record_kind": "client_task",
            "quest_type": "MAIN_CANDIDATE" if bid not in ("daily-context", "side-context", "faction", "life-skill") else {
                "daily-context": "DAILY", "side-context": "SIDE_OR_UNKNOWN",
                "faction": "FACTION_CANDIDATE", "life-skill": "SUPPORTING_CANDIDATE"}[bid],
            "raw_task_type": cols[13] if len(cols) > 13 and cols[13] else None,
            "min_level": None, "max_level": None, "faction_required": None,
            "prerequisites": {"operator": "UNKNOWN", "conditions": [], "verification": "UNVERIFIED"},
            "accept_npc": cols[3] or None, "return_npc": cols[4] or None,
            "map_id": None, "map_name": None, "coordinates": None,
            "description": clean(target.get("text", "")) or None,
            "raw_instruction": target.get("text") or None, "action_points": aps,
            "objectives": [], "completion_condition": None, "rewards": {
                "exp": None, "silver": None, "gold": None, "items": None},
            "unlocked_maps": None, "next_quests": None, "route": None,
            "verification": "VERIFIED_RESOURCE", "verification_scope": "identity_and_instruction_only",
            "execution_ready": False, "observed_active": qid in live_ids,
            "evidence_ids": ["resource-task-index"] + (["resource-targets"] if target else []),
            "source_selector": {"task_index_line": lineno, "target_line": target.get("line")},
            "unresolved_fields": ["unlock_level", "server_prerequisites", "reward", "success_receipt",
                                  "exact_ui_step_binding"],
        }
        if qid in live_ids:
            row["evidence_ids"].append("runtime-observation")
        quest_rows.append(row)

    by_id = {q["quest_id"]: q for q in quest_rows}
    # Manually reviewed typed goals with exact task-specific text, never inferred from all talk labels.
    curated = {
        600: [("DELIVER", "3 bức thư", 3, None), ("RETURN_TO_NPC", "Dã Tẩu", None, None)],
        741: [("KILL", "Lưu Manh", 20, None), ("COLLECT", "Thiêu tửu", 10, None)],
        756: [("TALK", "Lý Phong Thu", None, 100)],
        761: [("BUY_FOR_HAND_IN", "Phá Ma Chú", 10, 204), ("RETURN_TO_NPC", "Trương Đình", None, 306)],
        764: [("KILL_FOR_ITEM", "Du Hồn", None, None), ("COLLECT", "U hồn", 10, None),
              ("RETURN_TO_NPC", "Dương Nguyệt sư thái", None, None)],
    }
    for qid, goals in curated.items():
        for kind, name, count, mid in goals:
            by_id[qid]["objectives"].append({
                "type": kind, "target_id": None, "target_name": name, "required_count": count,
                "map_id": mid, "verification": "VERIFIED_RESOURCE",
                "evidence_ids": ["resource-targets"] + (["resource-spawns"] if mid else []),
                "completion_check": "exact mission transition + fresh RAM goal/inventory observation; unimplemented research contract",
            })

    steps, chains, edges = [], [], []
    for c in fresh["ui_quest_chains"]:
        uid = c["ui_task_id"]
        sid = f"ui-chain-{uid}"
        source(sid, "current_mobile_resource", c["source"],
               "Exact UI wording and local display order only. Does not prove runtime task binding.",
               sha256=hashlib.sha256(ui[int(c["source"].split(":")[-1], 16)]).hexdigest(),
               archive_sha256=ui_meta["sha256"], verification="VERIFIED_RESOURCE")
        branch = ui_families.get(uid, "side-context")
        chain = {"chain_id": f"ui:{uid}", "ui_task_id": uid, "branch_id": branch,
                 "name": clean(c["brief"]) or clean(c["steps"][0]["description"]),
                 "ktask_var_id": c["ktask_var_id"], "evidence_ids": [sid, "resource-ui-map"],
                 "step_keys": [], "cross_chain_prerequisites": None,
                 "verification": "VERIFIED_RESOURCE", "verification_scope": "display_chain"}
        previous = None
        for s in c["steps"]:
            key = f"ui:{uid}:{s['step']}"
            text = clean(s["description"])
            step = {
                "node_key": key, "step_key": key, "record_kind": "ui_step",
                "quest_id": None, "ui_task_id": uid, "step_id": s["step"],
                "chain_id": chain["chain_id"], "branch_id": branch, "name_vi": text,
                "description": text, "min_level": s["required_level"],
                "level_scope": "explicit text only; not a chain-wide unlock level",
                "ktask": {"var_id": c["ktask_var_id"], "equals_any": s["ktask_values"],
                          "comparison": "EQUALS_ANY", "completion_threshold": None},
                "client_task_binding": None, "objectives": [],
                "prerequisites": {"operator": "UNKNOWN", "conditions": [], "verification": "UNVERIFIED"},
                "accept_npc": None, "return_npc": None, "map_id": None,
                "faction_required": None, "rewards": None,
                "verification": "VERIFIED_RESOURCE", "verification_scope": "display_text_and_ktask_equality",
                "execution_ready": False, "evidence_ids": [sid, "resource-ui-map"],
            }
            if uid == 1000011:
                step["faction_required"] = "Võ Đang (gia nhập); Tục Gia cần xác minh nhánh"
            if uid == 1000016 and s["step"] == 3:
                step["objectives"] = [{"type": "HAND_IN", "target_id": None, "target_name": "Phá Ma Chú",
                                       "required_count": 10, "evidence_ids": [sid, "official-fengdu"],
                                       "verification": "CROSS_REFERENCED"}]
            if s["required_level"] is not None:
                step["prerequisites"]["conditions"].append({
                    "type": "LEVEL_GATE", "minimum": s["required_level"],
                    "verification": "VERIFIED_RESOURCE", "evidence_ids": [sid]})
            steps.append(step)
            chain["step_keys"].append(key)
            if previous:
                edges.append({"edge_id": f"display:{previous}:{key}", "source": previous, "target": key,
                              "relation": "SEQUENTIAL", "assertion": "ui_display_order",
                              "is_executable_dependency": False, "verification": "VERIFIED_RESOURCE",
                              "evidence_ids": [sid]})
            previous = key
        chains.append(chain)

    branch_rows = []
    for bid, name in branch_names.items():
        branch_rows.append({"branch_id": bid, "name": name,
                            "task_keys": [q["node_key"] for q in quest_rows if q["branch_id"] == bid],
                            "ui_chains": [c["chain_id"] for c in chains if c["branch_id"] == bid],
                            "unlock_level": None, "required_for_level_76": None,
                            "entry_gate": {"operator": "UNKNOWN", "conditions": []},
                            "verification": "UNVERIFIED",
                            "verification_scope": "curated grouping; not a server dependency"})

    item_rows = []
    # Only explicit requirements in the current Mobile display text.
    item_specs = [
        (1000002, 21, "Bánh ngô", 1, "CRAFT_HAND_IN", None),
        (1000016, 1, "Bánh ngô", 2, "CRAFT_HAND_IN", None),
        (1000016, 3, "Phá Ma Chú", 10, "HAND_IN", "Tổ Văn Đạt"),
        (1000016, 5, "Xá Lợi Kim Đơn", 1, "HAND_IN", "Diệp Tử Hinh"),
        (1000016, 6, "U Hồn", 10, "KILL_COLLECT_HAND_IN", None),
        (1000016, 9, "Xá Lợi Kim Đơn", 2, "HAND_IN", "Diệp Tử Hinh"),
        (1000016, 11, "Thiên Phật Châu", 2, "HAND_IN", "Tổ Văn Đạt"),
        (1000016, 13, "Chiết Xung Bút", None, "CRAFT_INPUT", "Yên Như"),
        (1000016, 13, "Chu Sa", 1, "CRAFT_INPUT", None),
        (1000173, 0, "Tỏa Yêu Chung", None, "CARRY_FOR_COLLECTION", None),
        (1000173, 0, "Oan hồn Hủ Thi", 25, "COLLECT", None),
        (1000173, 0, "Oan hồn Hành Thi", 15, "COLLECT", None),
    ]
    for uid, idx, name, count, role, supplier in item_specs:
        item_rows.append({"requirement_key": f"item:ui:{uid}:{idx}:{len(item_rows)}",
                          "step_key": f"ui:{uid}:{idx}", "item_id": None, "name": name,
                          "quantity": count, "role": role, "supplier": supplier,
                          "purchase_price": None, "currency": None, "combat_consumption_rule": None,
                          "evidence_ids": [f"ui-chain-{uid}"] + (["official-fengdu"] if uid == 1000016 else []),
                          "verification": "VERIFIED_RESOURCE", "live_inventory_receipt": None})

    map_rows = []
    for name in ["Giang Tân Thôn", "Phong Đô", "Phong Ma", "Kiếm Môn", "Cổ Dương", "Thiên Tầm"]:
        candidates = [m for m in maps if name.casefold() in m["name"].casefold()]
        map_rows.append({"requirement_key": f"map:{name}", "map_ids": [m["map_id"] for m in candidates],
                         "map_name": name, "unlock_condition": None, "quest_id": None,
                         "ktask_var_id": None, "minimum": None, "gate_operator": "UNKNOWN",
                         "verification": "UNVERIFIED", "evidence_ids": ["local-maps", "resource-ui-map"],
                         "blocking_reason": "Quest mentions a destination but does not prove the map entry predicate."})

    # A hand-in and a later destination are associations, not proof that the hand-in unlocks that map.
    dump("MAP_UNLOCK_REQUIREMENTS.json", envelope(map_rows,
        forbidden_inference="Do not infer Giang Tan entry from task 761 or Sumon target presence.",
        travel={"cost_per_trip": None, "currency": None, "premium_fallback": False,
                "legacy_claim": "300 cash dong / 3 bac; per-route live debit unverified",
                "walking_fallback": "only existing catalog portal routes with live map ACK"}))
    nodes = [{"node_key": q["node_key"], "kind": "client_task", "branch_id": q["branch_id"]}
             for q in quest_rows] + [
        {"node_key": s["node_key"], "kind": "ui_step", "branch_id": s["branch_id"]} for s in steps]
    dump("MASTER_QUEST_CATALOG.json", envelope(quest_rows,
         identity_note="quest_id is exclusively a client Task_ID; ui_task_id never substituted. All client tasks retained, daily/side context explicitly classified.",
         priority_faction="Võ Đang Tục Gia", target_level=76))
    dump("QUEST_STEPS.json", envelope(steps, chains=chains,
         binding_note="A UI display step is not an active mission. No fuzzy or numerical alignment is allowed."))
    dump("QUEST_BRANCHES.json", envelope(branch_rows))
    dump("QUEST_DEPENDENCY_GRAPH.json", envelope(edges, nodes=nodes,
         authoritative_server_edges=0, unresolved_cross_chain_edges=True,
         edge_policy="Display sequence is observed. Server AND/OR/choice gates remain unknown."))
    levels = [{"level": lv,
               "explicit_step_keys": [s["node_key"] for s in steps if s["min_level"] == lv],
               "client_task_unlocks": None} for lv in range(1, 77)]
    dump("QUEST_LEVEL_INDEX.json", envelope(levels, unknown_level_task_keys=[q["node_key"] for q in quest_rows],
         endpoint_level_76=None, endpoint_status="UNVERIFIED",
         phase_bands=[[1, 9], [10, 10], [11, 19], [20, 29], [30, 39], [40, 49], [50, 59], [60, 69], [70, 76]],
         phase_note="Research bands only. Not unlock level assignments."))
    faction = load("profiles/kht2/factions/vodang-tucgia.json")
    dump("FACTION_QUESTS.json", envelope([{
        "faction": "Võ Đang", "branch": "Tục Gia", "sect_id": faction["sect_id"],
        "branch_id": faction["branch_id"], "map_id": 312,
        "ui_chain": "ui:1000011", "client_task_candidates": [730, 731, 732],
        "legacy_mission_candidates": faction["mission_ids"], "legacy_candidates_verification": "UNVERIFIED",
        "ktask": {"var_id": 1002, "observed_value": runtime["samples"][0]["ktask"].get("1002")},
        "min_level": 10, "min_level_verification": "UNVERIFIED",
        "min_level_source": "existing faction config + operator leads; text of UI join chain does not establish level",
        "runtime_observation_scope": "KTask1002==4 only; branch identity not contained in this probe",
        "verification": "VERIFIED_RESOURCE", "evidence_ids": ["ui-chain-1000011", "runtime-observation"],
        "remaining_factions": "resource text retained; faction runtime testing deferred per operator scope",
    }]))
    dump("QUEST_ITEM_REQUIREMENTS.json", envelope(item_rows,
         coverage="Reviewed explicit subset; unparsed item text remains visible in QUEST_STEPS."))
    npc_rows = []
    for q in quest_rows:
        for idx, ap in enumerate(q["action_points"]):
            npc_rows.append({"mapping_key": f"{q['node_key']}:ap:{idx}", "quest_key": q["node_key"],
                             "name": ap["label"], "lookup_key": ap["lookup_key"], "npc_id": None,
                             "entity_kind": None, "role": "ACTION_POINT_UNTYPED",
                             "locations": ap["locations"], "verification": "VERIFIED_RESOURCE",
                             "evidence_ids": ["resource-targets", "resource-spawns"]})
    dump("NPC_QUEST_MAPPING.json", envelope(npc_rows,
         role_warning="F11 talk tokens include both monsters and NPCs. Must check live Kind and exact mission binding."))

    legacy = []
    for p in sorted((ROOT / "profiles/kht2/data/main-quest").glob("*.json")):
        for row in json.loads(p.read_text(encoding="utf-8"))["milestones"]:
            mid = row["mission_id"]
            if mid not in by_id:
                legacy.append({"path": str(p.relative_to(ROOT)), "claimed_mission_id": mid,
                               "title": row["title"], "claimed_min_level": row.get("min_level"),
                               "reason": "ID absent from current client task index; UI-ID/legacy candidate, not promoted.",
                               "verification": "CONFLICT"})
    dump("LEGACY_IMPORT_CONFLICTS.json", envelope(legacy))
    dump("SOURCE_CONFLICTS.json", envelope([
        {"field": "npc_name", "resource": "Tập Nguyên Chân Nhân",
         "official": "Tạp Nguyên Chân Nhân", "step_key": "ui:1000016:12",
         "verification": "CONFLICT", "evidence_ids": ["ui-chain-1000016", "official-fengdu"],
         "resolution": None, "execution_policy": "Require exact live identity; no fuzzy alias."},
        {"field": "npc_name", "resource": "Vương Cấn Sư Thái",
         "official": "Vương Cẩn", "step_key": "ui:1000016:15",
         "verification": "CONFLICT", "evidence_ids": ["ui-chain-1000016", "official-fengdu"],
         "resolution": None, "execution_policy": "Require exact live identity; no fuzzy alias."},
        {"field": "instruction_encoding", "step_key": "ui:1000016:13",
         "verification": "CONFLICT", "evidence_ids": ["ui-chain-1000016", "official-fengdu"],
         "resolution": None, "execution_policy": "Preserve original resource wording; official reading is a separate claim."},
    ]))
    dump("USER_RESEARCH_LEADS.json", envelope([
        {"topic": "Ba bức thư giới thiệu", "quest_id": 600,
         "resource_claim": "Triệu Diên Niên nhờ mang 3 bức thư cho Dã Tẩu",
         "user_claim": "Ba nhánh Khấu Chuẩn / Phạm Trọng Yêm / Vương Nghiệp Vĩ sau gia nhập",
         "verification": "UNVERIFIED", "evidence_ids": ["user-leads", "resource-targets"],
         "unresolved": "Quest600 wording is resource-verified; cross-branch AND/OR and unlock remain unverified."},
        {"topic": "Trịnh Quán Chi", "quest_id": None,
         "user_claim": "Video mô tả chuỗi 5x; ảnh không cung cấp URL video có thể truy xuất",
         "verification": "UNVERIFIED", "evidence_ids": ["user-leads"],
         "unresolved": "Do not promote the video level band to a Mobile unlock level."},
        {"topic": "Phượng Tường", "quest_id": None,
         "user_claim": "Mốc 70-79 lấy từ JX2 Online; chưa rõ điểm kết thúc Lv76 Mobile",
         "verification": "VERSION_MISMATCH", "evidence_ids": ["user-leads"],
         "unresolved": "Resource has 145 client tasks but no verified Level76 endpoint."},
        {"topic": "Phạm Trọng Yêm / Gia Cát Kỳ", "quest_id": None,
         "user_claim": "Ảnh ghi dữ liệu phần này chủ yếu lấy từ JX2 PC",
         "verification": "VERSION_MISMATCH", "evidence_ids": ["user-leads"],
         "unresolved": "Keep independent Mobile wording; do not inherit PC gates or count requirements."},
    ], images_reviewed=13,
        policy="Operator diagrams are research leads, never server prerequisite authority."))
    snapshot = runtime["samples"][0]
    current = {"mode": "read_only_observation", "game_actions": 0, "level": snapshot["level"],
               "map_id": snapshot["map"], "faction_focus": "Võ Đang Tục Gia (operator-selected scope)",
               "faction_verified_by_this_probe": False,
               "active_main_candidates": [qid for qid in sorted(live_ids) if qid in by_id and by_id[qid]["quest_type"] != "DAILY"],
               "progress_counts": None,
               "progress_note": "Probe mission progress 0/1 may be generic fallback; no kill count or completion inferred.",
               "resume_priority": [
                   {"task_id": 741, "action": "Validate fresh KillerCondition for Lưu Manh 20 and separate item Thiêu tửu 10; then plan exact Kind==0 targets.",
                    "dispatch_enabled": False},
                   {"task_id": 756, "action": "Supporting life-skill branch; exact Lý Phong Thu location in Tuyền Châu. No main-chain AND dependency proved.",
                    "dispatch_enabled": False}],
               "evidence_ids": ["runtime-observation", "resource-targets", "resource-spawns"],
               "pin_profile": runtime["pin_profile"], "binary_sha256": runtime["sha256"]}
    dump("CURRENT_CHARACTER_RESEARCH.json", current)
    dump("SOURCE_EVIDENCE.json", envelope(evidence, archives=[settings_meta, ui_meta, script_meta],
         current_resource_projection_matches_existing={
             **{k: fresh[k] == old[k] for k in ("client_tasks", "ui_quest_chains")},
             "static_positions": spawns["spawns"] == old_spawns["spawns"]},
         sources_not_exhaustive=["server-side condition/prize tables", "video content without stable supplied URL",
                                 "Chinese/Taiwan detailed quest documentation"],
         raw_resources_committed=False))
    stats = {
        "status": "PARTIAL", "full_lv1_76_acceptance": False,
        "counts": {"client_tasks": len(quest_rows), "main_candidates": sum(q["quest_type"] == "MAIN_CANDIDATE" for q in quest_rows),
                   "ui_chains": len(chains), "ui_steps": len(steps), "display_order_edges": len(edges),
                   "authoritative_server_dependency_edges": 0,
                   "runtime_active_id_observations": len(live_ids), "runtime_completed_quests": 0,
                   "legacy_id_conflicts": len(legacy), "reviewed_item_requirements": len(item_rows),
                   "known_client_unlock_levels": 0},
        "verification_scope": "Resource verification confirms stored facts only, not quest gameplay.",
        "status_counts_client": dict(Counter(q["verification"] for q in quest_rows)),
        "unlock_level_coverage": {"known": 0, "denominator": len(quest_rows), "percent": 0},
        "runtime_completion_coverage": {"known": 0, "denominator": None, "percent": None,
                                        "reason": "Complete server quest population to Level76 is not known."},
        "level_76_endpoint": None, "map_unlock_predicates_verified": 0,
        "unknowns": ["Server acceptance conditions, rewards, exact cross-chain AND/OR gates",
                     "Actual Level76 endpoint and chapter unlock levels",
                     "Exact client Task_ID to UI step binding",
                     "Giang Tan/Phong Do entry predicate; main hand-in is not a Sumon combat rule",
                     "Item IDs, prices, per-route Xa Phu debits, shop stock",
                     "All-source discovery is incomplete; videos not viewed"],
    }
    dump("COVERAGE_REPORT.json", stats)
    build_sqlite(quest_rows, steps, chains, edges, evidence, npc_rows, item_rows, map_rows)
    build_schema()
    build_mermaid(branch_rows, chains, steps, edges)
    print(json.dumps(stats["counts"], indent=2))


def build_sqlite(quests, steps, chains, edges, evidence, npc_rows, items, maps):
    dbpath = OUT / "QUEST_DATABASE.sqlite"
    staged = dbpath.with_suffix(".sqlite.tmp")
    if staged.exists():
        staged.unlink()
    with closing(sqlite3.connect(staged)) as db:
        db.executescript("""
            PRAGMA foreign_keys=ON;
            CREATE TABLE evidence(source_id TEXT PRIMARY KEY, payload TEXT NOT NULL);
            CREATE TABLE branches(branch_id TEXT PRIMARY KEY);
            CREATE TABLE quests(node_key TEXT PRIMARY KEY, quest_id INTEGER NOT NULL UNIQUE,
                branch_id TEXT NOT NULL REFERENCES branches, name TEXT NOT NULL,
                min_level INTEGER, payload TEXT NOT NULL);
            CREATE TABLE chains(chain_id TEXT PRIMARY KEY, branch_id TEXT NOT NULL REFERENCES branches,
                ui_task_id INTEGER UNIQUE NOT NULL, payload TEXT NOT NULL);
            CREATE TABLE steps(step_key TEXT PRIMARY KEY, chain_id TEXT NOT NULL REFERENCES chains,
                quest_key TEXT REFERENCES quests, step_id INTEGER NOT NULL, min_level INTEGER, payload TEXT NOT NULL,
                UNIQUE(chain_id, step_id));
            CREATE TABLE nodes(node_key TEXT PRIMARY KEY, quest_key TEXT REFERENCES quests, step_key TEXT REFERENCES steps,
                CHECK ((quest_key IS NOT NULL) != (step_key IS NOT NULL)));
            CREATE TABLE edges(edge_id TEXT PRIMARY KEY, source TEXT NOT NULL REFERENCES nodes,
                target TEXT NOT NULL REFERENCES nodes, relation TEXT NOT NULL, executable INTEGER NOT NULL, payload TEXT NOT NULL);
            CREATE TABLE citations(owner_key TEXT NOT NULL REFERENCES nodes, source_id TEXT NOT NULL REFERENCES evidence,
                PRIMARY KEY(owner_key,source_id));
            CREATE TABLE npc_mappings(mapping_key TEXT PRIMARY KEY, quest_key TEXT NOT NULL REFERENCES quests, payload TEXT NOT NULL);
            CREATE TABLE item_requirements(requirement_key TEXT PRIMARY KEY, step_key TEXT NOT NULL REFERENCES steps, payload TEXT NOT NULL);
            CREATE TABLE map_requirements(requirement_key TEXT PRIMARY KEY,payload TEXT NOT NULL);
        """)
        encode = lambda x: json.dumps(x, ensure_ascii=False)
        for e in evidence:
            db.execute("INSERT INTO evidence VALUES(?,?)", (e["source_id"], encode(e)))
        for bid in sorted({q["branch_id"] for q in quests} | {s["branch_id"] for s in steps}):
            db.execute("INSERT INTO branches VALUES(?)", (bid,))
        for q in quests:
            db.execute("INSERT INTO quests VALUES(?,?,?,?,?,?)", (q["node_key"], q["quest_id"], q["branch_id"], q["name_vi"], q["min_level"], encode(q)))
            db.execute("INSERT INTO nodes VALUES(?,?,NULL)", (q["node_key"], q["node_key"]))
        for c in chains:
            db.execute("INSERT INTO chains VALUES(?,?,?,?)", (c["chain_id"], c["branch_id"], c["ui_task_id"], encode(c)))
        for s in steps:
            db.execute("INSERT INTO steps VALUES(?,?,NULL,?,?,?)", (s["step_key"], s["chain_id"], s["step_id"], s["min_level"], encode(s)))
            db.execute("INSERT INTO nodes VALUES(?,NULL,?)", (s["step_key"], s["step_key"]))
        for owner in quests + steps:
            for eid in owner["evidence_ids"]:
                db.execute("INSERT INTO citations VALUES(?,?)", (owner["node_key"], eid))
        for e in edges:
            db.execute("INSERT INTO edges VALUES(?,?,?,?,?,?)", (e["edge_id"], e["source"], e["target"], e["relation"], int(e["is_executable_dependency"]), encode(e)))
        for n in npc_rows:
            db.execute("INSERT INTO npc_mappings VALUES(?,?,?)", (n["mapping_key"], n["quest_key"], encode(n)))
        for i in items:
            db.execute("INSERT INTO item_requirements VALUES(?,?,?)", (i["requirement_key"], i["step_key"], encode(i)))
        for m in maps:
            db.execute("INSERT INTO map_requirements VALUES(?,?)", (m["requirement_key"], encode(m)))
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        db.commit()
    staged.replace(dbpath)


def build_schema():
    row = {"type": "object", "required": ["node_key", "record_kind", "quest_id", "min_level",
                                        "prerequisites", "verification", "verification_scope",
                                        "evidence_ids", "execution_ready"],
           "properties": {"node_key": {"type": "string", "minLength": 1},
                          "quest_id": {"type": ["integer", "null"]},
                          "record_kind": {"enum": ["client_task", "ui_step"]},
                          "min_level": {"type": ["integer", "null"], "minimum": 1},
                          "prerequisites": {"$ref": "#/$defs/condition"},
                          "verification": {"enum": STATUSES},
                          "evidence_ids": {"type": "array", "minItems": 1, "uniqueItems": True,
                                           "items": {"type": "string", "minLength": 1}},
                          "execution_ready": {"const": False}},
           "allOf": [
               {"if": {"properties": {"record_kind": {"const": "client_task"}}},
                "then": {"properties": {"quest_id": {"type": "integer", "minimum": 1},
                                       "ui_task_id": {"type": "null"},
                                       "node_key": {"pattern": "^task:[0-9]+$"}}}},
               {"if": {"properties": {"record_kind": {"const": "ui_step"}}},
                "then": {"properties": {"quest_id": {"type": "null"},
                                       "ui_task_id": {"type": "integer", "minimum": 1},
                                       "node_key": {"pattern": "^ui:[0-9]+:[0-9]+$"}}}},
           ]}
    dump("RESEARCH_SCHEMA.json", {
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "ATFarm research records, not an executable quest catalog",
        "type": "object", "required": ["schema_version", "scope", "records"],
        "properties": {"schema_version": {"const": 1}, "scope": {"const": "research_only_not_runtime_dispatch"},
                       "records": {"type": "array"}},
        "$defs": {"node": row, "relation": {"enum": RELATIONS},
                  "condition": {"type": "object", "required": ["operator", "conditions"],
                                "properties": {"operator": {"enum": ["AND", "OR", "UNKNOWN"]},
                                               "conditions": {"type": "array"}}}}
    })


def build_mermaid(branches, chains, steps, edges):
    text = ['flowchart LR', '  note["Resource display order only; server dependencies UNKNOWN"]']
    for b in branches:
        text.append(f'  {b["branch_id"].replace("-", "_")}["{b["name"]}"]')
        for c in chains:
            if c["branch_id"] == b["branch_id"]:
                text.append(f'  {b["branch_id"].replace("-", "_")} -. "group only" .-> c{c["ui_task_id"]}["UI {c["ui_task_id"]} / {len(c["step_keys"])} steps"]')
    # No invented inter-branch edges to force a Level76 path.
    (OUT / "QUEST_FLOWCHART.mmd").write_text("\n".join(text) + "\n", encoding="utf-8")
    lookup = {s["node_key"]: s for s in steps}
    for b in branches:
        chunks = ["flowchart LR"]
        for c in chains:
            if c["branch_id"] != b["branch_id"]:
                continue
            chunks.append(f'  subgraph c{c["ui_task_id"]}["UI {c["ui_task_id"]} / KTask {c["ktask_var_id"]}"]')
            for key in c["step_keys"]:
                label = lookup[key]["name_vi"].replace('"', "'").replace("\n", " ")
                nid = key.replace(":", "_")
                chunks.append(f'    {nid}["{label}"]')
            for a, z in zip(c["step_keys"], c["step_keys"][1:]):
                chunks.append(f'    {a.replace(":", "_")} -->|display| {z.replace(":", "_")}')
            chunks.append("  end")
        (OUT / "branches" / f'{b["branch_id"]}.mmd').write_text("\n".join(chunks) + "\n", encoding="utf-8")


if __name__ == "__main__":
    build()
