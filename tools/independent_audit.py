#!/usr/bin/env python3
"""
tools/independent_audit.py
Independent verification of all CDN artifacts and Base APK.
Computes fresh SHA-256 directly from files, checks sizes, checks for .part residue,
and validates ZIP integrity.
"""
import os
import sys
import time
import json
import hashlib
import zipfile
from datetime import datetime

CDN_DIR = r"research/vhtk2/official_cdn"
APK_PATH = r"research/vhtk2/pulled_apk/base.apk"
OUT_JSON = r"research/vhtk2/INDEPENDENT_ARTIFACT_VERIFICATION.json"
OUT_RAW_LOG = r"research/vhtk2/RAW_VERIFICATION_LOG.txt"
ROOT_JSON = r"INDEPENDENT_ARTIFACT_VERIFICATION.json"
ROOT_RAW_LOG = r"RAW_VERIFICATION_LOG.txt"

# Expected sizes from CDN HTTP HEAD responses
EXPECTED_SIZES = {
    "filelist.ini": 183,
    "data.zip": 224800,
    "font.pak": 9835,
    "spr.pak": 953763,
    "uimage.pak": 35962861,
    "maps_c.pak": 74237302,
    "update_s.pak": 77624034,
    "update_horse.pak": 267888260,
    "resource.pak": 309810037,
    "update_cn.pak": 459584960,
    "image.pak": 1048615358,
    "update_c.pak": 1236723511,
    "base.apk": 209220485
}

def compute_sha256(filepath):
    h = hashlib.sha256()
    with open(filepath, "rb") as f:
        while chunk := f.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()

def test_zip_archive(filepath):
    try:
        with zipfile.ZipFile(filepath, "r") as zf:
            corrupted = zf.testzip()
            entries = len(zf.infolist())
            if corrupted is None:
                return {"status": "PASS", "entries": entries, "crc_error": None}
            else:
                return {"status": "FAIL", "entries": entries, "crc_error": corrupted}
    except Exception as e:
        return {"status": "ERROR", "entries": 0, "error": str(e)}

def main():
    start_time = time.time()
    start_dt = datetime.now().isoformat()
    raw_lines = []
    
    def log(msg):
        print(msg)
        raw_lines.append(f"[{datetime.now().strftime('%Y-%m-%d %H:%M:%S.%f')[:-3]}] {msg}")

    log("=" * 80)
    log("ATFarm Phase 3 - Independent Artifact Verification & Evidence Audit")
    log(f"Execution started at: {start_dt}")
    log(f"Target CDN directory: {CDN_DIR}")
    log(f"Target APK path: {APK_PATH}")
    log("=" * 80)

    # Check for temporary .part files
    cdn_files = os.listdir(CDN_DIR) if os.path.exists(CDN_DIR) else []
    part_files = [f for f in cdn_files if f.endswith(".part")]
    if part_files:
        log(f"[WARNING] Detected {len(part_files)} .part files: {part_files}")
        part_status = "PART_FILES_FOUND"
    else:
        log("[OK] No temporary .part files detected in CDN directory. All downloads clean.")
        part_status = "CLEAN"

    all_targets = [
        ("filelist.ini", os.path.join(CDN_DIR, "filelist.ini")),
        ("data.zip", os.path.join(CDN_DIR, "data.zip")),
        ("font.pak", os.path.join(CDN_DIR, "font.pak")),
        ("spr.pak", os.path.join(CDN_DIR, "spr.pak")),
        ("uimage.pak", os.path.join(CDN_DIR, "uimage.pak")),
        ("maps_c.pak", os.path.join(CDN_DIR, "maps_c.pak")),
        ("update_s.pak", os.path.join(CDN_DIR, "update_s.pak")),
        ("update_horse.pak", os.path.join(CDN_DIR, "update_horse.pak")),
        ("resource.pak", os.path.join(CDN_DIR, "resource.pak")),
        ("update_cn.pak", os.path.join(CDN_DIR, "update_cn.pak")),
        ("image.pak", os.path.join(CDN_DIR, "image.pak")),
        ("update_c.pak", os.path.join(CDN_DIR, "update_c.pak")),
        ("base.apk", APK_PATH)
    ]

    verification_results = {}
    total_bytes = 0
    all_passed = True

    for name, fpath in all_targets:
        log(f"\nProcessing target: {name}")
        if not os.path.exists(fpath):
            log(f"  [ERROR] File missing: {fpath}")
            verification_results[name] = {
                "file_path": fpath,
                "exists": False,
                "status": "MISSING"
            }
            all_passed = False
            continue

        size = os.path.getsize(fpath)
        total_bytes += size
        expected_size = EXPECTED_SIZES.get(name)
        size_match = (size == expected_size) if expected_size is not None else None
        
        log(f"  Path: {fpath}")
        log(f"  Size: {size:,} bytes (Expected: {expected_size:,} | Match: {size_match})")
        if not size_match:
            all_passed = False

        log("  Computing SHA-256 (fresh streaming calculation)...")
        t0 = time.time()
        sha256 = compute_sha256(fpath)
        calc_duration = time.time() - t0
        log(f"  SHA-256: {sha256} (calculated in {calc_duration:.2f}s)")

        item_result = {
            "name": name,
            "file_path": fpath,
            "exists": True,
            "actual_size_bytes": size,
            "expected_size_bytes": expected_size,
            "size_match": size_match,
            "sha256": sha256,
            "hash_calculation_duration_sec": round(calc_duration, 3)
        }

        # If archive (zip/apk), test integrity
        if name in ("data.zip", "base.apk"):
            log("  Testing ZIP integrity (CRC32, entry headers)...")
            zip_res = test_zip_archive(fpath)
            item_result["zip_verification"] = zip_res
            log(f"  ZIP Test: {zip_res['status']} | Total Entries: {zip_res.get('entries')}")
            if zip_res["status"] != "PASS":
                all_passed = False

        item_result["status"] = "VERIFIED" if (size_match and (item_result.get("zip_verification", {}).get("status", "PASS") == "PASS")) else "VERIFICATION_FAILED"
        verification_results[name] = item_result

    end_time = time.time()
    total_duration = end_time - start_time
    end_dt = datetime.now().isoformat()

    log("\n" + "=" * 80)
    log(f"Verification completed at: {end_dt}")
    log(f"Total files audited: {len(all_targets)}")
    log(f"Total bytes verified: {total_bytes:,} bytes ({total_bytes / (1024**3):.4f} GiB)")
    log(f"Total execution duration: {total_duration:.2f} seconds")
    log(f"Final Verification Outcome: {'ALL_VERIFIED_PASS' if all_passed else 'VERIFICATION_ERRORS_DETECTED'}")
    log("=" * 80)

    report_payload = {
        "audit_metadata": {
            "execution_start": start_dt,
            "execution_end": end_dt,
            "duration_seconds": round(total_duration, 3),
            "tool_version": "independent_audit_v3.0",
            "host_environment": sys.platform,
            "part_residue_check": part_status,
            "total_files": len(all_targets),
            "total_bytes": total_bytes,
            "overall_outcome": "ALL_VERIFIED_PASS" if all_passed else "FAILED"
        },
        "artifacts": verification_results
    }

    # Save outputs
    for p in [OUT_JSON, ROOT_JSON]:
        with open(p, "w", encoding="utf-8") as f:
            json.dump(report_payload, f, indent=2)
        log(f"Wrote JSON report to: {p}")

    raw_text = "\n".join(raw_lines)
    for p in [OUT_RAW_LOG, ROOT_RAW_LOG]:
        with open(p, "w", encoding="utf-8") as f:
            f.write(raw_text)
        log(f"Wrote Raw Log to: {p}")

    exit_code = 0 if all_passed else 1
    log(f"Process exiting with code: {exit_code}")
    sys.exit(exit_code)

if __name__ == "__main__":
    main()
