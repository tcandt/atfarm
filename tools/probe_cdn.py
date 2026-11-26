#!/usr/bin/env python3
import urllib.request
import urllib.error

paks = [
    'update_s.pak', 'maps_c.pak', 'update_c.pak', 'resource.pak',
    'image.pak', 'uimage.pak', 'spr.pak', 'font.pak', 'settings.pak', 'data.zip',
    'filelist.ini', 'filelist (1).ini', 'data/config.ini', 'config.ini'
]

base_urls = [
    'https://dl.3cgame.vn/vhtk2/',
    'https://dl.3cgame.vn/vhtk2/data/',
    'https://dl.3cgame.vn/vhtk2/v1.0.32/',
    'https://dl.3cgame.vn/vhtk2/patch/',
    'https://dl.3cgame.vn/'
]

for b in base_urls:
    print(f"=== Testing base: {b} ===")
    for p in paks:
        url = b + p
        try:
            req = urllib.request.Request(url, headers={'User-Agent': 'Mozilla/5.0'}, method='HEAD')
            with urllib.request.urlopen(req, timeout=3) as resp:
                cl = resp.headers.get("Content-Length", "unknown")
                print(f"  [FOUND] {url} -> {resp.status} (Length: {cl})")
        except urllib.error.HTTPError as e:
            if e.code != 404:
                print(f"  [HTTP {e.code}] {url}")
        except Exception as e:
            pass
print("Probe finished.")
