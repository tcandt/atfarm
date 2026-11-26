#!/usr/bin/env python3
import os
import sys
import zipfile
import hashlib
import json
import re
from collections import Counter, defaultdict

APK_PATH = r"research/vhtk2/pulled_apk/base.apk"
OUTPUT_DIR = r"research/vhtk2"
os.makedirs(OUTPUT_DIR, exist_ok=True)

def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while chunk := f.read(65536):
            h.update(chunk)
    return h.hexdigest()

def analyze_apk():
    print(f"Analyzing {APK_PATH}...")
    file_size = os.path.getsize(APK_PATH)
    apk_hash = sha256_file(APK_PATH)
    print(f"File size: {file_size:,} bytes, SHA-256: {apk_hash}")

    with zipfile.ZipFile(APK_PATH, "r") as z:
        namelist = z.namelist()
        print(f"Total entries in ZIP: {len(namelist)}")
        
        # Categorize
        categories = defaultdict(list)
        ext_counter = Counter()
        
        for name in namelist:
            info = z.getinfo(name)
            ext = os.path.splitext(name)[1].lower()
            ext_counter[ext] += 1
            
            top_part = name.split('/')[0]
            categories[top_part].append({
                "path": name,
                "size": info.file_size,
                "compressed_size": info.compress_size
            })

        print("\nTop-level categories:")
        for cat, items in sorted(categories.items()):
            total_size = sum(x["size"] for x in items)
            print(f"  {cat}: {len(items)} files ({total_size:,} bytes)")

        print("\nExtensions summary:")
        for ext, count in ext_counter.most_common(20):
            print(f"  '{ext}': {count}")

        # Check assets in detail
        assets = [x for x in namelist if x.startswith("assets/")]
        asset_dirs = Counter('/'.join(x.split('/')[:2]) for x in assets)
        print("\nAsset subdirectories:")
        for d, count in sorted(asset_dirs.items()):
            print(f"  {d}: {count} files")

        # List all assets that are NOT png/jpg/mp3/ogg/wav/ttf
        non_media_assets = []
        for x in assets:
            ext = os.path.splitext(x)[1].lower()
            if ext not in ['.png', '.jpg', '.jpeg', '.mp3', '.ogg', '.wav', '.ttf']:
                info = z.getinfo(x)
                non_media_assets.append({"path": x, "size": info.file_size})
        print(f"\nNon-media assets ({len(non_media_assets)}):")
        for a in non_media_assets:
            print(f"  {a['path']} ({a['size']} bytes)")

        # Analyze libMyGame.so strings
        so_data = None
        for candidate in ["lib/arm64-v8a/libMyGame.so", "lib/armeabi-v7a/libMyGame.so"]:
            if candidate in namelist:
                print(f"\nLoading {candidate} for string analysis...")
                so_data = z.read(candidate)
                break

        analysis_result = {
            "apk_path": APK_PATH,
            "apk_size": file_size,
            "apk_sha256": apk_hash,
            "entry_count": len(namelist),
            "categories": {cat: len(items) for cat, items in categories.items()},
            "non_media_assets": non_media_assets,
        }

        if so_data:
            print(f"Loaded libMyGame.so ({len(so_data):,} bytes)")
            # Cocos2dx version check
            cocos_ver = re.findall(rb"cocos2d-x[- ][0-9.]+", so_data, re.IGNORECASE)
            print(f"Cocos2d-x version references: {[v.decode('utf-8', errors='ignore') for v in set(cocos_ver)]}")

            # URLs
            urls = re.findall(b"https?://[a-zA-Z0-9.-]+(?::[0-9]+)?/[^ \x00\r\n\t\"\'<>]*", so_data)
            clean_urls = sorted(list(set(u.decode('utf-8', errors='ignore') for u in urls)))
            print(f"Found {len(clean_urls)} HTTP URLs. Sample:")
            for u in clean_urls[:15]:
                print(f"  {u}")

            # Game keywords
            keywords = {
                "character": [b"player", b"character", b"level", b"exp", b"gold", b"silver", b"hp", b"mp", b"mana", b"sect", b"faction"],
                "inventory": [b"inventory", b"item", b"bag", b"equipment", b"durability"],
                "npc_map": [b"npc", b"map", b"dialog", b"scene", b"coordinate", b"pos"],
                "quest": [b"quest", b"task", b"mission", b"datau", b"datau", b"da_tau", b"newbie", b"tanthu"],
            }
            kw_results = {}
            for group, terms in keywords.items():
                matched_set = set()
                for t in terms:
                    matches = re.findall(rb"[a-zA-Z0-9_]{0,20}" + t + rb"[a-zA-Z0-9_]{0,20}", so_data, re.IGNORECASE)
                    matched_set.update(m.decode('utf-8', errors='ignore') for m in matches)
                kw_results[group] = sorted(list(matched_set))
                print(f"Keywords '{group}': found {len(matched_set)} unique strings. Sample: {sorted(list(matched_set))[:10]}")

            analysis_result["cocos_versions"] = [v.decode('utf-8', errors='ignore') for v in set(cocos_ver)]
            analysis_result["urls"] = clean_urls
            analysis_result["keyword_samples"] = {k: v[:50] for k, v in kw_results.items()}

        with open(os.path.join(OUTPUT_DIR, "apk_analysis_summary.json"), "w", encoding="utf-8") as f:
            json.dump(analysis_result, f, indent=2, ensure_ascii=False)
        print(f"\nSaved analysis summary to {os.path.join(OUTPUT_DIR, 'apk_analysis_summary.json')}")

if __name__ == "__main__":
    analyze_apk()
