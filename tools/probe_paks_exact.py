#!/usr/bin/env python3
import urllib.request
import urllib.error

pak_candidates = [
    'update_s.pak',
    'maps_c.pak',
    'update_c.pak',
    'resource.pak',
    'image.pak',
    'uimage.pak',
    'spr.pak',
    'font.pak',
    'settings.pak',
    'update_cn.pak',
    'update_horse.pak',
    'data.zip',
    'filelist.ini'
]

results = {}
for p in pak_candidates:
    url = f"https://dl.3cgame.vn/vhtk2/{p}"
    try:
        req = urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'}, method='HEAD')
        with urllib.request.urlopen(req, timeout=5) as resp:
            cl = int(resp.headers.get("Content-Length", 0))
            last_mod = resp.headers.get("Last-Modified", "unknown")
            etag = resp.headers.get("ETag", "unknown")
            results[p] = {
                "status": resp.status,
                "size_bytes": cl,
                "last_modified": last_mod,
                "etag": etag,
                "url": url,
                "exists": True
            }
            print(f"[EXISTS] {p}: {cl:,} bytes ({cl / (1024*1024):.2f} MB), Last-Modified: {last_mod}")
    except urllib.error.HTTPError as e:
        results[p] = {
            "status": e.code,
            "exists": False,
            "url": url
        }
        print(f"[MISSING] {p}: HTTP {e.code}")

import json
with open("research/vhtk2/cdn_paks_probe.json", "w", encoding="utf-8") as f:
    json.dump(results, f, indent=2)
print("Saved probe to research/vhtk2/cdn_paks_probe.json")
