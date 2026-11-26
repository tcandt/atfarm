#!/usr/bin/env python3
"""
ATFarm Resilient Resource Download Manager (Phase 2 & 3)
Complies with User Requirements:
1. Resumes partial downloads via HTTP Range header if server supports.
2. Checks free disk space before downloading.
3. Downloads to temporary file with .part extension.
4. Atomically renames to official name only after size verification.
5. Computes SHA-256 immediately upon completion.
6. Bounded retries with clear error reporting.
7. Does not re-download already verified files.
8. Writes live progress to RESOURCE_DOWNLOAD_PROGRESS.json.
"""

import os
import sys
import time
import json
import shutil
import hashlib
import urllib.request
import urllib.error

BASE_URL = "https://dl.3cgame.vn/vhtk2/"
DEST_DIR = os.path.abspath("research/vhtk2/official_cdn")
PROGRESS_FILE = os.path.abspath("research/vhtk2/RESOURCE_DOWNLOAD_PROGRESS.json")
PROGRESS_ROOT = os.path.abspath("RESOURCE_DOWNLOAD_PROGRESS.json")

os.makedirs(DEST_DIR, exist_ok=True)

PACKAGES = [
    {"name": "filelist.ini", "priority": 1, "description": "Manifest gói tài nguyên trực tuyến"},
    {"name": "data.zip", "priority": 2, "description": "Gói cấu hình kịch bản (package.ini, config.ini)"},
    {"name": "font.pak", "priority": 3, "description": "Gói font chữ hệ thống"},
    {"name": "spr.pak", "priority": 4, "description": "Gói sprite 2.5D cơ bản"},
    {"name": "uimage.pak", "priority": 5, "description": "Gói giao diện đồ họa UI"},
    {"name": "maps_c.pak", "priority": 6, "description": "Gói bản đồ và địa hình Thành Đô / thế giới"},
    {"name": "update_s.pak", "priority": 7, "description": "Gói cập nhật kịch bản server"},
    {"name": "update_horse.pak", "priority": 8, "description": "Gói thú cưỡi và hoạt ảnh ngựa"},
    {"name": "resource.pak", "priority": 9, "description": "Gói tài nguyên âm thanh và hiệu ứng"},
    {"name": "update_cn.pak", "priority": 10, "description": "Gói cập nhật môn phái và kỹ năng"},
    {"name": "image.pak", "priority": 11, "description": "Gói texture hình ảnh lớn"},
    {"name": "update_c.pak", "priority": 12, "description": "Gói cập nhật client toàn diện"},
    {"name": "settings.pak", "priority": 13, "description": "Gói settings cũ trong APK template"}
]

def get_free_space_bytes(path):
    total, used, free = shutil.disk_usage(path)
    return free

def sha256_file(filepath):
    h = hashlib.sha256()
    with open(filepath, "rb") as f:
        while chunk := f.read(1024 * 1024):
            h.update(chunk)
    return h.hexdigest()

def save_progress(progress_data):
    for p in [PROGRESS_FILE, PROGRESS_ROOT]:
        try:
            with open(p, "w", encoding="utf-8") as f:
                json.dump(progress_data, f, indent=2, ensure_ascii=False)
        except Exception as e:
            print(f"Error saving progress to {p}: {e}")

def download_file(pkg, progress_data):
    name = pkg["name"]
    url = BASE_URL + name
    target_file = os.path.join(DEST_DIR, name)
    part_file = target_file + ".part"
    
    print(f"\n[{pkg['priority']}/{len(PACKAGES)}] Processing: {name}...")
    
    # Check if already completed and verified
    if os.path.exists(target_file):
        existing_size = os.path.getsize(target_file)
        if name in progress_data.get("packages", {}) and progress_data["packages"][name].get("status") in ["DOWNLOAD_COMPLETE", "HASH_COMPUTED", "CONTENT_VERIFIED"]:
            print(f"  -> File already exists and verified ({existing_size:,} bytes). Skipping.")
            return True

    # Probe HEAD for Content-Length and Range support
    headers = {"User-Agent": "Mozilla/5.0"}
    req = urllib.request.Request(url, headers=headers, method="HEAD")
    try:
        with urllib.request.urlopen(req, timeout=10) as resp:
            content_length = resp.headers.get("Content-Length")
            accept_ranges = resp.headers.get("Accept-Ranges", "")
            last_modified = resp.headers.get("Last-Modified", "")
            etag = resp.headers.get("ETag", "")
            expected_size = int(content_length) if content_length else None
    except urllib.error.HTTPError as e:
        print(f"  -> HTTP Error {e.code} for {url}")
        progress_data["packages"][name] = {
            "name": name,
            "url": url,
            "status": "HTTP_ERROR",
            "http_code": e.code,
            "error": str(e),
            "updated_at": time.strftime("%Y-%m-%d %H:%M:%S")
        }
        save_progress(progress_data)
        return False
    except Exception as e:
        print(f"  -> Connection error for {url}: {e}")
        progress_data["packages"][name] = {
            "name": name,
            "url": url,
            "status": "CONNECTION_ERROR",
            "error": str(e),
            "updated_at": time.strftime("%Y-%m-%d %H:%M:%S")
        }
        save_progress(progress_data)
        return False

    print(f"  Expected size: {expected_size:,} bytes ({expected_size / (1024*1024):.2f} MB), Range support: '{accept_ranges}'")

    # Check disk space
    free_bytes = get_free_space_bytes(DEST_DIR)
    if expected_size and free_bytes < (expected_size + 1024 * 1024 * 500):
        print(f"  -> INSUFFICIENT DISK SPACE! Required: {expected_size:,}, Free: {free_bytes:,}")
        progress_data["packages"][name] = {
            "name": name,
            "status": "INSUFFICIENT_DISK_SPACE",
            "required": expected_size,
            "free": free_bytes
        }
        save_progress(progress_data)
        return False

    # Check resume possibility
    downloaded_bytes = 0
    mode = "wb"
    req_headers = {"User-Agent": "Mozilla/5.0"}
    
    if os.path.exists(part_file):
        downloaded_bytes = os.path.getsize(part_file)
        if expected_size and downloaded_bytes < expected_size:
            print(f"  -> Resuming from {downloaded_bytes:,} bytes...")
            req_headers["Range"] = f"bytes={downloaded_bytes}-"
            mode = "ab"
        elif expected_size and downloaded_bytes == expected_size:
            print(f"  -> Existing .part is already full size. Renaming...")
            os.replace(part_file, target_file)
            sha = sha256_file(target_file)
            progress_data["packages"][name] = {
                "name": name,
                "url": url,
                "status": "HASH_COMPUTED",
                "size_bytes": expected_size,
                "sha256": sha,
                "etag": etag,
                "last_modified": last_modified,
                "updated_at": time.strftime("%Y-%m-%d %H:%M:%S")
            }
            save_progress(progress_data)
            return True
        else:
            downloaded_bytes = 0
            mode = "wb"

    # Download with retries
    max_retries = 3
    for attempt in range(1, max_retries + 1):
        try:
            get_req = urllib.request.Request(url, headers=req_headers)
            with urllib.request.urlopen(get_req, timeout=30) as resp:
                is_partial = resp.status == 206
                if not is_partial and mode == "ab":
                    # Server did not honor Range, restart from 0
                    mode = "wb"
                    downloaded_bytes = 0
                    
                start_time = time.time()
                last_log_time = start_time
                chunk_size = 1024 * 256  # 256 KB chunks
                
                with open(part_file, mode) as out:
                    while True:
                        chunk = resp.read(chunk_size)
                        if not chunk:
                            break
                        out.write(chunk)
                        downloaded_bytes += len(chunk)
                        
                        now = time.time()
                        if now - last_log_time >= 5.0:
                            pct = (downloaded_bytes / expected_size * 100) if expected_size else 0
                            speed = (downloaded_bytes / (now - start_time)) / (1024 * 1024) if (now > start_time) else 0
                            print(f"    [{pct:.1f}%] {downloaded_bytes:,} / {expected_size:,} bytes ({speed:.2f} MB/s)")
                            last_log_time = now

            # Verify downloaded size
            actual_size = os.path.getsize(part_file)
            if expected_size and actual_size != expected_size:
                raise ValueError(f"Size mismatch: expected {expected_size}, got {actual_size}")
                
            # Atomic rename
            os.replace(part_file, target_file)
            print(f"  -> Download complete! Computing SHA-256 for {name}...")
            sha = sha256_file(target_file)
            print(f"  -> SHA-256: {sha}")
            
            progress_data["packages"][name] = {
                "name": name,
                "url": url,
                "status": "HASH_COMPUTED",
                "size_bytes": actual_size,
                "sha256": sha,
                "etag": etag,
                "last_modified": last_modified,
                "updated_at": time.strftime("%Y-%m-%d %H:%M:%S")
            }
            save_progress(progress_data)
            return True
            
        except Exception as e:
            print(f"  -> Attempt {attempt}/{max_retries} failed: {e}")
            time.sleep(2 * attempt)
            if attempt == max_retries:
                progress_data["packages"][name] = {
                    "name": name,
                    "url": url,
                    "status": "DOWNLOAD_FAILED",
                    "error": str(e),
                    "part_bytes": os.path.getsize(part_file) if os.path.exists(part_file) else 0,
                    "updated_at": time.strftime("%Y-%m-%d %H:%M:%S")
                }
                save_progress(progress_data)
                return False

def main():
    print("==================================================")
    print("  ATFarm Resilient Resource Download Manager V2   ")
    print("==================================================")
    free_gb = get_free_space_bytes(DEST_DIR) / (1024**3)
    print(f"Destination: {DEST_DIR}")
    print(f"Available Host Disk Space: {free_gb:.2f} GB\n")

    progress_data = {
        "title": "ATFarm Resource Download Progress V2",
        "started_at": time.strftime("%Y-%m-%d %H:%M:%S"),
        "destination_dir": DEST_DIR,
        "packages": {}
    }
    
    if os.path.exists(PROGRESS_FILE):
        try:
            with open(PROGRESS_FILE, "r", encoding="utf-8") as f:
                progress_data = json.load(f)
        except:
            pass

    success_count = 0
    fail_count = 0
    
    for pkg in PACKAGES:
        ok = download_file(pkg, progress_data)
        if ok:
            success_count += 1
        else:
            fail_count += 1

    # Calculate totals
    total_downloaded_bytes = 0
    for p in progress_data["packages"].values():
        if p.get("status") in ["DOWNLOAD_COMPLETE", "HASH_COMPUTED", "CONTENT_VERIFIED"]:
            total_downloaded_bytes += p.get("size_bytes", 0)
            
    progress_data["summary"] = {
        "total_packages": len(PACKAGES),
        "success_count": success_count,
        "fail_count": fail_count,
        "total_downloaded_bytes": total_downloaded_bytes,
        "total_downloaded_mb": round(total_downloaded_bytes / (1024*1024), 2),
        "total_downloaded_gb": round(total_downloaded_bytes / (1024**3), 3),
        "completed_at": time.strftime("%Y-%m-%d %H:%M:%S")
    }
    save_progress(progress_data)
    print("\n==================================================")
    print(f"Download Session Finished: {success_count} succeeded, {fail_count} failed.")
    print(f"Total verified downloaded: {total_downloaded_bytes:,} bytes ({total_downloaded_bytes/(1024**3):.3f} GB)")
    print("==================================================")

if __name__ == "__main__":
    main()
