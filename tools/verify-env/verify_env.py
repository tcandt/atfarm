#!/usr/bin/env python3
"""
verify_env.py — Verifies ATFarm development & runtime toolchain (Gate G0 / ATF-25-01).
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys


def run_version(cmd: list[str]) -> str | None:
    exe = shutil.which(cmd[0])
    if not exe:
        return None
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
        if proc.returncode == 0:
            return proc.stdout.strip().splitlines()[0]
    except Exception:
        pass
    return None


def main() -> int:
    report = {
        "rustc": run_version(["rustc", "--version"]),
        "cargo": run_version(["cargo", "--version"]),
        "node": run_version(["node", "--version"]),
        "pnpm": run_version(["pnpm", "--version"]),
        "python": sys.version.split()[0],
        "adb": run_version(["adb", "version"]),
        "rea": run_version(["rea", "--version"]),
    }
    print(json.dumps(report, indent=2, ensure_ascii=False))
    missing = [k for k in ("rustc", "cargo", "node", "python", "adb") if not report.get(k)]
    return 1 if missing else 0


if __name__ == "__main__":
    raise SystemExit(main())
