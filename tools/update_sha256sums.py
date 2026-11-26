#!/usr/bin/env python3
"""
tools/update_sha256sums.py
Generates the comprehensive SHA256SUMS.txt for all Phase 3 deliverables and artifacts.
"""
import os
import hashlib

TARGETS = [
    # Official CDN artifacts
    "research/vhtk2/official_cdn/filelist.ini",
    "research/vhtk2/official_cdn/data.zip",
    "research/vhtk2/official_cdn/font.pak",
    "research/vhtk2/official_cdn/spr.pak",
    "research/vhtk2/official_cdn/uimage.pak",
    "research/vhtk2/official_cdn/maps_c.pak",
    "research/vhtk2/official_cdn/update_s.pak",
    "research/vhtk2/official_cdn/update_horse.pak",
    "research/vhtk2/official_cdn/resource.pak",
    "research/vhtk2/official_cdn/update_cn.pak",
    "research/vhtk2/official_cdn/image.pak",
    "research/vhtk2/official_cdn/update_c.pak",
    # Pulled APK
    "research/vhtk2/pulled_apk/base.apk",
    # Phase 3 & 4 Deliverables
    "research/vhtk2/INDEPENDENT_ARTIFACT_VERIFICATION.json",
    "research/vhtk2/RAW_VERIFICATION_LOG.txt",
    "research/vhtk2/PAK_FORMAT_EVIDENCE.md",
    "research/vhtk2/PAK_INDEX_VALIDATION.json",
    "research/vhtk2/RESOURCE_CONTENT_COVERAGE.json",
    "research/vhtk2/RESOURCE_CONTENT_INVENTORY.md",
    "research/vhtk2/GAME_KNOWLEDGE_BASE_SCHEMA.md",
    "research/vhtk2/NPC_CATALOG.json",
    "research/vhtk2/QUEST_CATALOG.json",
    "research/vhtk2/MAP_CATALOG.json",
    "research/vhtk2/ITEM_CATALOG.json",
    "research/vhtk2/GAME_STATE_PROVIDER_CONTRACT.md",
    "research/vhtk2/RESOURCE_DEPENDENCY_REPORT.md",
    "research/vhtk2/PHASE_3_ACCEPTANCE_REPORT.md",
    "research/vhtk2/PHASE_4_ACCEPTANCE_REPORT.md",
    "research/vhtk2/PHASE_4_1_ACCEPTANCE_REPORT.md",
    "research/vhtk2/PHASE_4_2_ACCEPTANCE_REPORT.md",
    "research/vhtk2/S7_CONNECTION_REPORT.md",
    "research/vhtk2/BENCHMARK_RAW_RESULTS.json",
    "research/vhtk2/BENCHMARK_REPORT.md",
    "research/vhtk2/compact_v5_ui.png",
    # 11 Desktop Screenshots
    "research/vhtk2/screenshots/01_desktop_control_light.png",
    "research/vhtk2/screenshots/02_desktop_control_dark.png",
    "research/vhtk2/screenshots/03_desktop_utilities.png",
    "research/vhtk2/screenshots/04_desktop_information.png",
    "research/vhtk2/screenshots/05_tutorial_settings.png",
    "research/vhtk2/screenshots/06_device_context_menu.png",
    "research/vhtk2/screenshots/07_device_offline.png",
    "research/vhtk2/screenshots/08_device_reconnected.png",
    "research/vhtk2/screenshots/09_mock_task_running.png",
    "research/vhtk2/screenshots/10_mock_task_cancelled.png",
    "research/vhtk2/screenshots/11_resized_window.png",
]

def hash_file(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while chunk := f.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()

def main():
    lines = []
    for rel_path in TARGETS:
        if os.path.exists(rel_path):
            digest = hash_file(rel_path)
            # Format: <hash>  <path>
            norm_path = rel_path.replace("\\", "/")
            lines.append(f"{digest}  {norm_path}")
        else:
            print(f"[WARNING] Target missing for checksum: {rel_path}")

    content = "\n".join(lines) + "\n"
    
    with open("research/vhtk2/SHA256SUMS.txt", "w", encoding="utf-8") as f:
        f.write(content)
    with open("SHA256SUMS.txt", "w", encoding="utf-8") as f:
        f.write(content)
        
    print(f"Generated SHA256SUMS.txt with {len(lines)} entries.")

if __name__ == "__main__":
    main()
