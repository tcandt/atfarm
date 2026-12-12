"""Read-only acquisition and inventory for the main-quest research milestone."""
from __future__ import annotations

import argparse
import base64
import hashlib
import json
from pathlib import Path
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
QA = ROOT / "qa/verify-main-quest-lv1-76-20261212"


def acquire() -> None:
    QA.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((ROOT / "profiles/kht2/kb/kb_manifest.json").read_text(encoding="utf-8"))
    receipts = []
    for archive in manifest["archives"][:3]:
        name = archive["file"]
        command = [
            r"C:\LDPlayer\LDPlayer9\adb.exe", "-s", "emulator-5556", "exec-out",
            "su", "-c",
            f"base64 /data/data/com.tepaylink.kiemhieptinh2mobile/files/data/{name}",
        ]
        result = subprocess.run(command, capture_output=True, timeout=60, creationflags=0x08000000)
        payload = base64.b64decode(b"".join(result.stdout.split()), validate=True) if result.returncode == 0 else b""
        digest = hashlib.sha256(payload).hexdigest()
        matches = result.returncode == 0 and digest == archive["sha256"]
        receipt = {"archive": name, "bytes": len(payload), "sha256": digest,
                   "transport": "base64 over adb exec-out; decoded strictly",
                   "matches_existing_manifest": matches, "exit_code": result.returncode}
        receipts.append(receipt)
        if result.returncode == 0 and payload[:4] == b"PACK":
            (QA / name).write_bytes(payload)
        else:
            receipt["error"] = result.stderr.decode("utf-8", errors="replace")[:300]
    (QA / "resource-acquisition.json").write_text(
        json.dumps({"mode": "read_only", "game_actions": 0, "archives": receipts}, indent=2),
        encoding="utf-8",
    )
    print(json.dumps(receipts, indent=2))


def inventory() -> None:
    import extract_kht2_kb as kb
    data, meta = kb.unpack_pak(QA / "settings_c.pak")
    ui, _ = kb.unpack_pak(QA / "ui.pak")
    print(json.dumps(meta))
    for fid in (0x0590604D, 0x3E15241F):
        text = kb.tcvn3_to_utf8(data[fid])
        print(f"record {fid:08x}")
        lines = text.splitlines()
        print("\n".join(lines[:5]))
        print("\n".join(line for line in lines if any(s in line.split("\t")[:3] for s in ("741", "756", "761", "730", "1402"))))
    print("ui mapping")
    print("\n".join(kb.tcvn3_to_utf8(ui[0x01487150]).splitlines()[:12]))

def library() -> None:
    destination = ROOT / "docs/research/main-quest-lv1-76/vendor"
    destination.mkdir(parents=True, exist_ok=True)
    sources = {
        "cytoscape.min.js": "https://raw.githubusercontent.com/cytoscape/cytoscape.js/v3.30.4/dist/cytoscape.min.js",
        "CYTOSCAPE_LICENSE": "https://raw.githubusercontent.com/cytoscape/cytoscape.js/v3.30.4/LICENSE",
    }
    receipts = []
    for name, url in sources.items():
        with urllib.request.urlopen(url, timeout=30) as response:
            payload = response.read()
        (destination / name).write_bytes(payload)
        receipts.append({"file": name, "url": url, "sha256": hashlib.sha256(payload).hexdigest(),
                         "bytes": len(payload), "version": "3.30.4"})
    (destination / "manifest.json").write_text(json.dumps(receipts, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipts, indent=2))


def fetch(url: str, show_text: bool = False) -> None:
    request = urllib.request.Request(url, headers={"User-Agent": "ATFarmResearch/1.0"})
    with urllib.request.urlopen(request, timeout=30) as response:
        text = response.read()
    from html.parser import HTMLParser

    class Links(HTMLParser):
        def __init__(self):
            super().__init__()
            self.parts = []
            self.skip = 0

        def handle_starttag(self, tag, attrs):
            if tag in ("script", "style"):
                self.skip += 1
            if tag == "a":
                href = dict(attrs).get("href", "")
                if "mission" in href or "nhiem" in href or "cam-nang" in href:
                    print(href)
        def handle_endtag(self, tag):
            if tag in ("script", "style"):
                self.skip = max(0, self.skip - 1)

        def handle_data(self, data):
            if not self.skip and data.strip():
                self.parts.append(data.strip())
    parsed = Links()
    parsed.feed(text.decode("utf-8", errors="replace"))
    if show_text:
        print("\n".join(parsed.parts)[:24000])


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("action", choices=["acquire", "inventory", "links", "page", "library"])
    parser.add_argument("url", nargs="?")
    args = parser.parse_args()
    if args.action == "acquire":
        acquire()
    elif args.action == "inventory":
        inventory()
    elif args.action == "library":
        library()
    else:
        fetch(args.url, args.action == "page")
