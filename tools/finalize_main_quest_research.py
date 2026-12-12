"""Summarize actual research receipts without promoting them to gameplay acceptance."""
from __future__ import annotations

import hashlib
import json
from pathlib import Path
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "docs/research/main-quest-lv1-76"
QA = ROOT / "qa/verify-main-quest-lv1-76-20261212"
LOCK = "c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de"
NS = {"s": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    coverage = read(DATA / "COVERAGE_REPORT.json")
    data_checks = read(QA / "data-validation.json")
    gates = read(QA / "offline/offline-gates.json")
    browser_initial = read(QA / "browser-validation.json")
    browser_final = read(QA / "browser-final-validation.json")
    runtime = read(QA / "runtime-readonly.json")
    assert runtime["game_actions"] == 0 and runtime["mode"] == "read_only_observation"
    browser_checks = [c for c in browser_initial["checks"] if c["name"] != "fullscreen"]
    browser_checks.extend(browser_final["checks"])
    expected = [
        ("Quest IDs", coverage["counts"]["client_tasks"], "J"),
        ("UI Steps", coverage["counts"]["ui_steps"], "J"),
        ("Evidence", len(read(DATA / "SOURCE_EVIDENCE.json")["records"]), "F"),
    ]
    xlsx_checks = []
    with zipfile.ZipFile(DATA / "QUEST_LIST.xlsx") as archive:
        workbook = ET.fromstring(archive.read("xl/workbook.xml"))
        sheet_names = [s.attrib["name"] for s in workbook.findall("s:sheets/s:sheet", NS)]
        assert sheet_names == [name for name, _, _ in expected], sheet_names
        for index, (name, count, last_column) in enumerate(expected, 1):
            sheet = ET.fromstring(archive.read(f"xl/worksheets/sheet{index}.xml"))
            rows = sheet.findall("s:sheetData/s:row", NS)
            data_rows = [r for r in rows if int(r.attrib["r"]) >= 5]
            pane = sheet.find("s:sheetViews/s:sheetView/s:pane", NS)
            table = ET.fromstring(archive.read(f"xl/tables/table{index}.xml"))
            auto_filter = table.find("s:autoFilter", NS)
            expected_range = f"A4:{last_column}{count + 4}"
            checks = {
                "row_count_matches_json": len(data_rows) == count,
                "frozen_header_rows": pane is not None and pane.attrib.get("ySplit") == "4",
                "table_range": table.attrib.get("ref") == expected_range,
                "filter_range": auto_filter is not None
                and auto_filter.attrib.get("ref") == expected_range,
            }
            xlsx_checks.append({"sheet": name, "records": len(data_rows), "checks": checks})
            assert all(checks.values()), xlsx_checks[-1]
    canonical = sha(ROOT / "target/debug/atfarm.exe")
    assert sha(ROOT / "Cargo.lock") == LOCK
    assert all(g["exit_code"] == 0 and g["build_inputs_unchanged"] for g in gates.values())
    assert all(g["cargo_lock_sha256"] == LOCK for g in gates.values())
    assert gates["host_build"]["canonical_binary_sha256"] == canonical
    assert data_checks["structural_status"] == "PASS"
    assert all(c["passed"] for c in browser_checks)
    screenshots = [
        {"path": str(p.relative_to(ROOT)).replace("\\", "/"), "sha256": sha(p)}
        for p in sorted((QA / "screenshots").glob("*.png"))
    ]
    report = {
        "as_of_date": "2026-12-12",
        "scope": "research_only_not_runtime_dispatch",
        "acceptance": "PARTIAL",
        "full_lv1_76_acceptance": False,
        "counts": coverage["counts"],
        "structural_validation": {
            "status": data_checks["structural_status"],
            "checks": len(data_checks["checks"]),
            "receipt": str((QA / "data-validation.json").relative_to(ROOT)).replace("\\", "/"),
        },
        "offline_gates": {
            key: {field: value[field] for field in
                  ("command", "exit_code", "raw_log", "tests_passed") if field in value}
            for key, value in gates.items()
        },
        "cargo_lock_sha256": LOCK,
        "canonical_binary_sha256": canonical,
        "browser": {
            "url": browser_final["url"],
            "final_checked_behaviors": len(browser_checks),
            "all_checked_behaviors_passed": True,
            "prior_failed_native_fullscreen_retained": True,
            "fullscreen_implementation": "full-page CSS overlay; native OS fullscreen not used",
            "receipts": ["browser-validation.json", "browser-final-validation.json"],
            "qa_directory": str(QA.relative_to(ROOT)).replace("\\", "/"),
        },
        "xlsx": {
            "status": "PASS",
            "checks": xlsx_checks,
            "render_previews_reviewed": True,
            "native_excel_application_test": "NOT_PERFORMED",
        },
        "runtime": {
            "mode": runtime["mode"],
            "game_actions": runtime["game_actions"],
            "completed_quest_tests": coverage["counts"]["runtime_completed_quests"],
            "controller_isolation": "NOT_ATTESTED; no gameplay verification performed",
            "pin_profile": runtime["pin_profile"],
            "identity_receipt": str((QA / "runtime-readonly.json").relative_to(ROOT)).replace("\\", "/"),
            "observed_active_task_ids": sorted({
                mission["mission_id"]
                for sample in runtime["samples"] for mission in sample["missions"]
            }),
            "faction_identity": "operator-selected scope; not proven by this probe",
        },
        "screenshots": screenshots,
        "unresolved": coverage["unknowns"],
        "artifact_sha256": {
            str(p.relative_to(DATA)).replace("\\", "/"): sha(p)
            for p in sorted(DATA.rglob("*"))
            if p.is_file() and p.name not in {
                "VERIFICATION_REPORT.json", "FINAL_RESEARCH_REPORT.md"
            } and not p.name.endswith(".inspect.ndjson")
        },
    }
    (DATA / "VERIFICATION_REPORT.json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "structural": "PASS", "offline_gates": len(gates),
        "browser_behaviors_passed": len(browser_checks),
        "xlsx": xlsx_checks, "acceptance": "PARTIAL",
        "gameplay": "NOT_PERFORMED",
    }, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
