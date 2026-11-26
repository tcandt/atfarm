#!/usr/bin/env python3
"""
tools/survey_content.py
Surveys all accessible game resources across data.zip, Base APK, configs,
and inventories blocked PAK payloads with rigorous evidence attribution.
"""
import os
import sys
import json
import zipfile
import configparser
from datetime import datetime

CDN_DIR = r"research/vhtk2/official_cdn"
APK_PATH = r"research/vhtk2/pulled_apk/base.apk"
OUT_JSON = r"research/vhtk2/RESOURCE_CONTENT_COVERAGE.json"
OUT_MD = r"research/vhtk2/RESOURCE_CONTENT_INVENTORY.md"
ROOT_JSON = r"RESOURCE_CONTENT_COVERAGE.json"
ROOT_MD = r"RESOURCE_CONTENT_INVENTORY.md"

def survey_data_zip():
    zip_path = os.path.join(CDN_DIR, "data.zip")
    if not os.path.exists(zip_path):
        return {"status": "MISSING"}
    
    entries = {}
    with zipfile.ZipFile(zip_path, "r") as zf:
        for info in zf.infolist():
            content = zf.read(info.filename)
            entry_info = {
                "filename": info.filename,
                "file_size": info.file_size,
                "compress_size": info.compress_size,
                "crc": f"0x{info.CRC:08x}",
                "status": "ACCESSIBLE_READABLE"
            }
            if info.filename.endswith(".ini"):
                try:
                    text = content.decode("utf-8", errors="replace")
                    entry_info["preview"] = text[:300]
                    entry_info["encoding"] = "utf-8"
                except Exception as e:
                    entry_info["encoding"] = "raw_binary"
            elif info.filename.endswith(".txt"):
                entry_info["encoding"] = "utf-8"
                entry_info["lines_count"] = len(content.splitlines())
            entries[info.filename] = entry_info
    return entries

def survey_apk_assets():
    if not os.path.exists(APK_PATH):
        return {"status": "MISSING"}
    
    assets_summary = {
        "total_apk_entries": 0,
        "assets_entries": 0,
        "lib_entries": 0,
        "key_assets": {}
    }
    with zipfile.ZipFile(APK_PATH, "r") as zf:
        infolist = zf.infolist()
        assets_summary["total_apk_entries"] = len(infolist)
        for info in infolist:
            fn = info.filename
            if fn.startswith("assets/"):
                assets_summary["assets_entries"] += 1
                if fn in [
                    "assets/captcha.html",
                    "assets/ui/filelist (1).ini",
                    "assets/package.ini"
                ] or fn.startswith("assets/font/") or fn.startswith("assets/faction/"):
                    assets_summary["key_assets"][fn] = {
                        "size": info.file_size,
                        "crc": f"0x{info.CRC:08x}",
                        "status": "ACCESSIBLE_READABLE"
                    }
            elif fn.startswith("lib/"):
                assets_summary["lib_entries"] += 1
                if "libMyGame.so" in fn:
                    assets_summary["key_assets"][fn] = {
                        "size": info.file_size,
                        "crc": f"0x{info.CRC:08x}",
                        "status": "ACCESSIBLE_BINARY_ELF"
                    }
    return assets_summary

def main():
    print("=" * 80)
    print("ATFarm Phase 3 - Content Survey & Resource Coverage Audit")
    print(f"Timestamp: {datetime.now().isoformat()}")
    print("=" * 80)

    # 1. Survey data.zip
    print("\n1. Surveying data.zip...")
    data_zip_entries = survey_data_zip()
    print(f"  Found {len(data_zip_entries)} entries in data.zip: {list(data_zip_entries.keys())}")

    # 2. Survey APK assets
    print("\n2. Surveying Base APK...")
    apk_assets = survey_apk_assets()
    print(f"  Total APK entries: {apk_assets['total_apk_entries']:,}")
    print(f"  Assets entries: {apk_assets['assets_entries']:,}")
    print(f"  Native Lib entries: {apk_assets['lib_entries']:,}")
    print(f"  Key surveyed assets: {len(apk_assets['key_assets'])}")

    # 3. Load PAK index audit results
    pak_audit_file = r"research/vhtk2/PAK_INDEX_VALIDATION.json"
    pak_stats = {}
    if os.path.exists(pak_audit_file):
        with open(pak_audit_file, "r", encoding="utf-8") as f:
            pak_data = json.load(f)
            for pname, pinfo in pak_data.get("pak_archives", {}).items():
                pak_stats[pname] = {
                    "file_size": pinfo["filesize_bytes"],
                    "entry_count": pinfo["header"]["entry_count"],
                    "format": "Kingsoft_PACK_Structured",
                    "payload_access_status": "BLOCKED",
                    "reason": "Proprietary compression / encryption requires runtime key or proprietary decompression logic",
                    "compliance_rule": "Fail-Closed: Do not bypass access controls or crack encrypted payloads"
                }

    total_pak_entries = sum(p["entry_count"] for p in pak_stats.values())
    total_accessible_entries = len(data_zip_entries) + apk_assets["assets_entries"]

    coverage_summary = {
        "survey_metadata": {
            "timestamp": datetime.now().isoformat(),
            "total_accessible_plain_entries": total_accessible_entries,
            "total_blocked_pak_entries": total_pak_entries,
            "total_game_resource_entries": total_accessible_entries + total_pak_entries,
            "plain_coverage_percentage": round((total_accessible_entries / (total_accessible_entries + total_pak_entries)) * 100, 2)
        },
        "accessible_resources": {
            "data_zip": data_zip_entries,
            "apk_assets_survey": apk_assets
        },
        "blocked_pak_resources": pak_stats
    }

    # Write JSON
    for p in [OUT_JSON, ROOT_JSON]:
        with open(p, "w", encoding="utf-8") as f:
            json.dump(coverage_summary, f, indent=2)
        print(f"Wrote Coverage JSON to: {p}")

    # Write Markdown
    md_text = generate_inventory_markdown(coverage_summary)
    for p in [OUT_MD, ROOT_MD]:
        with open(p, "w", encoding="utf-8") as f:
            f.write(md_text)
        print(f"Wrote Inventory MD to: {p}")

def generate_inventory_markdown(coverage):
    meta = coverage["survey_metadata"]
    data_zip = coverage["accessible_resources"]["data_zip"]
    apk_assets = coverage["accessible_resources"]["apk_assets_survey"]
    pak_stats = coverage["blocked_pak_resources"]

    lines = [
        "# Game Resource Content Inventory & Accessibility Audit",
        "",
        f"**Audit Timestamp:** {meta['timestamp']}",
        f"**Scope:** All CDN packages (12 files) + Base APK assets",
        f"**Total Accessible Entries:** {meta['total_accessible_plain_entries']:,}",
        f"**Total Blocked PAK Entries:** {meta['total_blocked_pak_entries']:,}",
        f"**Total Identifiable Resource Entries:** {meta['total_game_resource_entries']:,}",
        f"**Plaintext Audit Coverage:** {meta['plain_coverage_percentage']}%",
        "",
        "---",
        "",
        "## 1. Accessible Static Resources (Verified)",
        "",
        "### A. `data.zip` Contents",
        "| File Name | File Size | Compress Size | CRC32 | Status | Content Description |",
        "| :--- | :---: | :---: | :---: | :---: | :--- |"
    ]

    for fn, d in data_zip.items():
        desc = "Package & PAK load configuration" if fn == "package.ini" else ("Client engine & server port config" if fn == "config.ini" else "Chat word filter database")
        lines.append(f"| `{fn}` | {d['file_size']:,} B | {d['compress_size']:,} B | `{d['crc']}` | `{d['status']}` | {desc} |")

    lines.extend([
        "",
        "### B. Key Base APK Assets",
        "| Path | File Size | CRC32 | Status | Purpose |",
        "| :--- | :---: | :---: | :---: | :--- |"
    ])

    for fn, d in apk_assets["key_assets"].items():
        if "captcha.html" in fn:
            p = "reCAPTCHA v3 bot verification dialog"
        elif "filelist" in fn:
            p = "CDN resource package manifest"
        elif "libMyGame.so" in fn:
            p = "Core C++ game engine & protocol driver"
        elif "font" in fn:
            p = "HUD Bitmap font configuration"
        elif "faction" in fn:
            p = "Môn phái UI asset graphics"
        else:
            p = "Static game configuration"
        lines.append(f"| `{fn}` | {d['size']:,} B | `{d['crc']}` | `{d['status']}` | {p} |")

    lines.extend([
        "",
        "---",
        "",
        "## 2. Blocked / Protected PAK Archives",
        "",
        "> [!IMPORTANT]",
        "> **Fail-Closed Enforcement:**",
        "> As established in the PAK Format Audit, all internal entries within the 10 PAK files are encoded using proprietary compression or encryption.",
        "> In accordance with ATFarm non-intrusive research standards, these entries are strictly classified as **`BLOCKED`**.",
        "> ATFarm does NOT fabricate internal game tables or bypass DRM.",
        "",
        "| PAK Package | Size (Bytes) | Entry Count | Status | Access Barrier | Policy Classification |",
        "| :--- | :---: | :---: | :---: | :--- | :---: |"
    ])

    for pname, pinfo in pak_stats.items():
        lines.append(f"| `{pname}` | {pinfo['file_size']:,} | {pinfo['entry_count']:,} | `{pinfo['payload_access_status']}` | Proprietary block compression / runtime keys | `BLOCKED` |")

    lines.extend([
        "",
        "---",
        "",
        "## 3. Knowledge Gap Remediation Strategy",
        "",
        "Because internal PAK payloads are `BLOCKED` by design, ATFarm relies on a **Non-Intrusive Multi-Modal Architecture**:",
        "1. **Runtime Screen HUD Observation (Primary for live state):** Character level, HP, Mana, EXP, and Gold are observed directly from the rendered UI.",
        "2. **Static Config Correlation (Secondary):** Server ports, versions, and package structure from `data.zip` and `package.ini` provide network and version bounds.",
        "3. **On-Demand OCR / Computer Vision:** Used selectively during state transitions (e.g., verifying shop transactions, dialogue confirmations) rather than running continuous heavy OCR on 100+ parallel instances.",
        ""
    ])

    return "\n".join(lines)

if __name__ == "__main__":
    main()
