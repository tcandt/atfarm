#!/usr/bin/env python3
"""
SPEC_01 Real LDPlayer E2E Verification Suite (E2E-01 .. E2E-05)
Tests the compiled ATFarm Windows Tauri v2 desktop binary against real LDPlayer 9 instances
(ld-0 = LDPlayer, ld-1 = LDPlayer-1), saving visual evidence to `qa/verify-spec01/`.
"""

import ctypes
from ctypes import wintypes
import json
import os
import subprocess
import sys
import threading
import time
import urllib.parse
import urllib.request
from pathlib import Path

ROOT_DIR = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT_DIR / "qa"))
import test_capture  # noqa: E402
from PIL import Image, ImageGrab  # noqa: E402

user32 = ctypes.windll.user32
user32.SetWindowPos.argtypes = [
    wintypes.HWND,
    wintypes.HWND,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_int,
    wintypes.UINT,
]

LDCONSOLE_EXE = Path(r"C:\LDPlayer\LDPlayer9\ldconsole.exe")
ATFARM_EXE = ROOT_DIR / "target" / "debug" / "atfarm.exe"
VERIFY_DIR = ROOT_DIR / "qa" / "verify-spec01"
BASE_URL = "http://127.0.0.1:4820"


def find_window_by_pid(target_pid: int):
    found = []

    def enum_cb(hwnd, _lparam):
        if user32.IsWindowVisible(hwnd):
            pid = wintypes.DWORD(0)
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if pid.value == target_pid:
                length = user32.GetWindowTextLengthW(hwnd)
                buff = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, buff, length + 1)
                rect = wintypes.RECT()
                user32.GetWindowRect(hwnd, ctypes.byref(rect))
                if (rect.right - rect.left) >= 200 and (rect.bottom - rect.top) >= 200:
                    found.append((hwnd, buff.value))
        return True

    wnd_enum_proc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows(wnd_enum_proc(enum_cb), 0)
    return found


def find_visible_console_windows():
    found = []

    def enum_cb(hwnd, _lparam):
        if user32.IsWindowVisible(hwnd):
            cls_buf = ctypes.create_unicode_buffer(256)
            user32.GetClassNameW(hwnd, cls_buf, 256)
            if cls_buf.value == "ConsoleWindowClass":
                length = user32.GetWindowTextLengthW(hwnd)
                title_buf = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, title_buf, length + 1)
                title = title_buf.value.lower()
                if "ldconsole" in title or "adb" in title:
                    found.append((hwnd, title_buf.value))
        return True

    wnd_enum_proc = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows(wnd_enum_proc(enum_cb), 0)
    return found


def client_to_screen(hwnd, cx: int, cy: int):
    pt = wintypes.POINT(int(cx), int(cy))
    user32.ClientToScreen(hwnd, ctypes.byref(pt))
    return pt.x, pt.y


def get_client_size(hwnd):
    cr = wintypes.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(cr))
    return cr.right - cr.left, cr.bottom - cr.top


def get_window_rect(hwnd):
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    return rect


def get_work_area():
    rect = wintypes.RECT()
    SPI_GETWORKAREA = 0x0030
    user32.SystemParametersInfoW(SPI_GETWORKAREA, 0, ctypes.byref(rect), 0)
    return rect


def click_at(x: int, y: int):
    pt = wintypes.POINT(int(x), int(y))
    target_hwnd = user32.WindowFromPoint(pt)
    if target_hwnd:
        child_pt = wintypes.POINT(pt.x, pt.y)
        user32.ScreenToClient(target_hwnd, ctypes.byref(child_pt))
        lparam = ((child_pt.y & 0xFFFF) << 16) | (child_pt.x & 0xFFFF)
        user32.PostMessageW(target_hwnd, 0x0201, 1, lparam)  # WM_LBUTTONDOWN
        time.sleep(0.06)
        user32.PostMessageW(target_hwnd, 0x0202, 0, lparam)  # WM_LBUTTONUP
    else:
        user32.SetCursorPos(int(x), int(y))
        time.sleep(0.12)
        user32.mouse_event(2, 0, 0, 0, 0)
        time.sleep(0.06)
        user32.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.4)


NO_PROXY_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


def send_action(action: str) -> str:
    url = f"{BASE_URL}/action/{action}"
    with NO_PROXY_OPENER.open(url, timeout=5) as resp:
        return resp.read().decode("utf-8")


def api_spec01(route: str, **params):
    qs = urllib.parse.urlencode({k: v for k, v in params.items() if v is not None})
    url = f"{BASE_URL}/api/spec01/{route}" + (f"?{qs}" if qs else "")
    with NO_PROXY_OPENER.open(url, timeout=30) as resp:
        payload = json.loads(resp.read().decode("utf-8"))
    if not payload.get("ok"):
        raise RuntimeError(f"SPEC01 API {route} failed: {payload.get('error')}")
    return payload["data"]


def run_ldconsole(*args) -> str:
    creationflags = 0x08000000  # CREATE_NO_WINDOW
    proc = subprocess.run(
        [str(LDCONSOLE_EXE), *args],
        cwd=str(LDCONSOLE_EXE.parent),
        capture_output=True,
        text=True,
        timeout=15,
        creationflags=creationflags,
    )
    return proc.stdout


def parse_ld_running_map():
    out = run_ldconsole("list2")
    running = {}
    for line in out.splitlines():
        parts = [p.strip() for p in line.split(",")]
        if len(parts) >= 7 and parts[0].isdigit():
            idx = int(parts[0])
            # 10-col vs 7-col
            if len(parts) >= 10:
                top_hwnd = int(parts[-8])
                started = int(parts[-6])
            else:
                top_hwnd = int(parts[-5])
                started = int(parts[-3])
            running[f"ld-{idx}"] = {"running": started in (1, 2), "top_hwnd": top_hwnd}
    return running


def wait_for_device_state(device_id: str, target_states: set, timeout_sec: float):
    deadline = time.monotonic() + timeout_sec
    last_dev = None
    while time.monotonic() < deadline:
        devices = api_spec01("devices")
        for d in devices:
            if d["device_id"] == device_id:
                last_dev = d
                if d["state"] in target_states:
                    return d
        time.sleep(1.0)
    raise TimeoutError(
        f"Device {device_id} did not reach {target_states} within {timeout_sec}s. Last: {last_dev}"
    )


def main():
    VERIFY_DIR.mkdir(parents=True, exist_ok=True)
    if not ATFARM_EXE.exists():
        raise FileNotFoundError(f"Missing binary: {ATFARM_EXE}")
    if not LDCONSOLE_EXE.exists():
        raise FileNotFoundError(f"Missing ldconsole.exe: {LDCONSOLE_EXE}")

    results = {}

    print("=== CHUẨN BỊ MÔI TRƯỜNG: ĐẢM BẢO LDPLAYER OFFLINE SẠCH ===")
    run_ldconsole("quitall")
    time.sleep(2.5)
    # Reset any deadlocked COM daemon & leftover atfarm.exe from prior interrupted runs
    for img in ("atfarm.exe", "Ld9BoxSVC.exe"):
        subprocess.run(
            ["taskkill", "/F", "/IM", img],
            capture_output=True,
            creationflags=0x08000000,
        )
    time.sleep(1.0)

    # Clear old logs for clean E2E-01 & E2E-04 disk check
    logs_dir = ROOT_DIR / "logs" / "devices"
    logs_dir.mkdir(parents=True, exist_ok=True)
    for old_log in logs_dir.glob("*.jsonl*"):
        try:
            old_log.unlink()
        except Exception:
            pass

    print("=== KHỞI CHẠY ATFARM.EXE THẬT ===")
    proc = subprocess.Popen(
        [str(ATFARM_EXE)],
        cwd=str(ROOT_DIR),
        env={**os.environ, "ATFARM_LOGS_DIR": str(logs_dir)},
    )

    try:
        # Wait for HTTP control server + exact main window owned by proc.pid
        atfarm_hwnd = None
        atfarm_title = ""
        for _ in range(30):
            time.sleep(0.5)
            wins = find_window_by_pid(proc.pid)
            if wins:
                atfarm_hwnd, atfarm_title = wins[0]
                try:
                    api_spec01("devices")
                    break
                except Exception:
                    pass
        if not atfarm_hwnd:
            raise RuntimeError(f"Không tìm thấy cửa sổ ATFarm (pid={proc.pid}) sau 15 giây!")
        print(f"  -> Đã gắn cửa sổ ATFarm thật: HWND={atfarm_hwnd}, PID={proc.pid}, Title='{atfarm_title}'")

        user32.SetProcessDPIAware()
        user32.ShowWindow(atfarm_hwnd, 9)  # SW_RESTORE
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-1), 80, 60, 496, 830, 0x0040)  # HWND_TOPMOST
        user32.SetForegroundWindow(atfarm_hwnd)
        time.sleep(1.0)

        # =====================================================================
        # E2E-01: Window Controls (Minimize, Maximize/Restore, Close)
        # =====================================================================
        print("\n=== E2E-01: XÁC MINH WINDOW CONTROLS TAURI V2 ===")
        send_action("launcher")
        time.sleep(0.8)
        user32.SetForegroundWindow(atfarm_hwnd)
        time.sleep(0.4)

        # Click Minimize button directly via Win32 mouse (exact client coords)
        cw, _ = get_client_size(atfarm_hwnd)
        mx, my = client_to_screen(atfarm_hwnd, cw - 94, 19)
        click_at(mx, my)
        time.sleep(0.8)
        min_ok = bool(user32.IsIconic(atfarm_hwnd))
        print(f"  [E2E-01] Click Minimize at ({mx},{my}) -> IsIconic={min_ok}")
        assert min_ok, "Minimize button did not minimize window (blocked by drag region?)"

        # Restore from taskbar
        user32.ShowWindow(atfarm_hwnd, 9)
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-1), 80, 60, 496, 830, 0x0040)
        user32.SetForegroundWindow(atfarm_hwnd)
        time.sleep(0.6)

        # Click Maximize button directly via Win32 mouse
        cw, _ = get_client_size(atfarm_hwnd)
        xx, xy = client_to_screen(atfarm_hwnd, cw - 58, 19)
        click_at(xx, xy)
        time.sleep(0.8)
        max_ok = bool(user32.IsZoomed(atfarm_hwnd))
        print(f"  [E2E-01] Click Maximize at ({xx},{xy}) -> IsZoomed={max_ok}")
        assert max_ok, "Maximize button did not maximize window!"

        # Restore back to normal size via second click on Maximize/Restore
        cw, _ = get_client_size(atfarm_hwnd)
        rx, ry = client_to_screen(atfarm_hwnd, cw - 58, 19)
        click_at(rx, ry)
        time.sleep(0.8)
        restored_ok = not bool(user32.IsZoomed(atfarm_hwnd))
        print(f"  [E2E-01] Click Restore at ({rx},{ry}) -> Restored={restored_ok}")
        assert restored_ok, "Restore button did not unmaximize window!"

        # Release TOPMOST so LDPlayer windows can also be seen cleanly later
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-2), 80, 60, 496, 830, 0x0040)

        # Enter Dashboard and test Close (X) -> returns to Launcher without killing process
        send_action("dashboard-kht2")
        time.sleep(1.2)
        test_capture.capture_window(atfarm_hwnd, str(VERIFY_DIR / "e2e-01-window-controls.png"))
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-1), 80, 60, 496, 830, 0x0040)
        cw, _ = get_client_size(atfarm_hwnd)
        cx, cy = client_to_screen(atfarm_hwnd, cw - 20, 18)
        click_at(cx, cy)
        time.sleep(0.8)
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-2), 80, 60, 496, 830, 0x0040)
        assert proc.poll() is None, "Dashboard Close button unexpectedly terminated entire process!"
        print("  [E2E-01] PASS: Minimize, Maximize/Restore, Dashboard Close hoạt động thật.")
        results["E2E-01"] = "PASS"

        # Return to Dashboard for E2E-02..05 (triggers second load_app_profile within 15s -> dedup (x2)!)
        send_action("dashboard-kht2")
        time.sleep(1.5)

        # Check 1 (SPEC_01.1 Fix 2 & Fix 5): Verify single-source DeviceLogHub <-> system.jsonl & dedup
        sys_logs = [l for l in api_spec01("logs") if l.get("device_id") is None]
        ctrl_logs = [l for l in sys_logs if "[LDPlayer] Đã nhận diện controller" in l["message"]]
        prof_logs = [l for l in sys_logs if "Đã nạp hồ sơ ứng dụng" in l["message"]]
        print(
            f"  [Check 1] System logs count={len(sys_logs)}, "
            f"controller_entries={len(ctrl_logs)}, "
            f"profile_entries={[(l['message'], l['repeat_count']) for l in prof_logs]}"
        )
        assert len(ctrl_logs) == 1, f"Expected exactly 1 controller log entry (no split-brain), got {ctrl_logs}"
        assert len(prof_logs) == 1, f"Expected 1 deduped profile load log entry, got {prof_logs}"
        assert prof_logs[0]["repeat_count"] >= 2, (
            f"Expected dedup repeat_count >= 2 for repeated load_app_profile within 15s, got {prof_logs[0]}"
        )
        time.sleep(0.3)
        sys_jsonl = logs_dir / "system.jsonl"
        assert sys_jsonl.exists() and sys_jsonl.stat().st_size > 0, f"Missing {sys_jsonl}"
        disk_sys_entries = [
            json.loads(ln)
            for ln in sys_jsonl.read_text(encoding="utf-8").splitlines()
            if ln.strip()
        ]
        disk_sys_ids = {e["id"] for e in disk_sys_entries}
        for ui_entry in sys_logs:
            assert ui_entry["id"] in disk_sys_ids, (
                f"Split-brain detected: UI system log id={ui_entry['id']} missing from system.jsonl"
            )
        print(f"  [Check 1] PASS: UI system logs match system.jsonl ({len(disk_sys_entries)} JSONL records), dedup (x{prof_logs[0]['repeat_count']}).")

        # =====================================================================
        # E2E-02: Zero CMD Flash & Auto Launch (4-Gate Pipeline on ld-1: Root + Game APK)
        # =====================================================================
        print("\n=== E2E-02: ZERO CMD FLASH & AUTO LAUNCH (ld-1: LDPlayer-1) ===")
        scanned = api_spec01("scan", app_id="kht2")
        print(f"  [E2E-02] Scanned devices: {[d['device_id'] + ':' + d['state'] for d in scanned]}")
        assert any(d["device_id"] == "ld-0" for d in scanned), "ld-0 not found!"
        assert any(d["device_id"] == "ld-1" for d in scanned), "ld-1 not found!"

        # Check 2a (SPEC_01.1 Fix 3): Disabling an OFFLINE device (ld-0) MUST keep OFFLINE & emit 0 WARN
        ld0_before_disable = next(d for d in scanned if d["device_id"] == "ld-0")
        assert ld0_before_disable["state"] == "OFFLINE", f"Expected ld-0 OFFLINE, got {ld0_before_disable}"
        assert not ld0_before_disable.get("latest_log_line"), (
            f"Expected empty latest_log_line on clean OFFLINE row (no duplicate OFFLINE), got {ld0_before_disable}"
        )
        ld0_after_disable = api_spec01("toggle-device", app_id="kht2", device_id="ld-0", enabled="false")
        ld0_warns = [l for l in api_spec01("logs", device_id="ld-0") if l["level"] == "WARN"]
        print(
            f"  [Check 2a] toggle-device(ld-0, false) while OFFLINE -> "
            f"state={ld0_after_disable['state']}, warn_count={len(ld0_warns)}"
        )
        assert ld0_after_disable["state"] == "OFFLINE", (
            f"Fix 3 regression: disabling OFFLINE ld-0 changed state to {ld0_after_disable['state']}"
        )
        assert len(ld0_warns) == 0, f"Fix 3 regression: disabling OFFLINE ld-0 emitted WARN logs: {ld0_warns}"

        cmd_flashes = []
        stop_monitor = threading.Event()

        def monitor_cmd():
            while not stop_monitor.is_set():
                flashes = find_visible_console_windows()
                if flashes:
                    cmd_flashes.extend(flashes)
                time.sleep(0.05)

        mon_thread = threading.Thread(target=monitor_cmd, daemon=True)
        mon_thread.start()

        # Reset clean task state for deterministic idempotency across reruns
        api_spec01("toggle-task", app_id="kht2", device_id="ld-1", task_id="nv-phu", enabled="false")
        api_spec01("toggle-task", app_id="kht2", device_id="ld-0", task_id="nv-chinhtuyen", enabled="false")
        # Tick 1 task on ld-1, then tick ld-1 device checkbox
        api_spec01("toggle-task", app_id="kht2", device_id="ld-1", task_id="nv-chinhtuyen", enabled="true")
        t_launch_start = time.monotonic()
        api_spec01("toggle-device", app_id="kht2", device_id="ld-1", enabled="true")

        ld1_final = wait_for_device_state(
            "ld-1",
            {"READY_MONITORING", "RUNNING", "NEEDS_ATTENTION", "ERROR"},
            timeout_sec=180.0,
        )
        launch_elapsed = time.monotonic() - t_launch_start
        stop_monitor.set()
        mon_thread.join(timeout=1.0)

        ld1_logs = api_spec01("logs", device_id="ld-1")
        print(f"  [E2E-02] ld-1 state={ld1_final['state']} ({launch_elapsed:.1f}s), cmd_flashes={len(cmd_flashes)}")
        for l in ld1_logs[-8:]:
            print(f"    LOG ld-1 [{l['level']}] {l['message']} (x{l['repeat_count']})")

        assert len(cmd_flashes) == 0, f"Detected visible CMD flash windows: {cmd_flashes}"
        assert ld1_final["state"] in {"READY_MONITORING", "RUNNING"}, (
            f"ld-1 failed readiness gates: state={ld1_final['state']}, latest={ld1_final.get('latest_log_line')}"
        )
        # Check 2b (SPEC_01.1 Fix 5): status_summary (latest_log_line) synced immediately on READY_MONITORING
        expected_ready_summary = "Thiết bị sẵn sàng (ADB + Root + Game APK OK)"
        assert ld1_final.get("latest_log_line") == expected_ready_summary, (
            f"Fix 5 regression: expected latest_log_line='{expected_ready_summary}', got '{ld1_final.get('latest_log_line')}'"
        )
        print(f"  [Check 2b] PASS: ld-1 READY_MONITORING latest_log_line='{ld1_final.get('latest_log_line')}'")
        assert any("ADB kết nối thành công" in l["message"] for l in ld1_logs), "Missing Gate 2 ADB log!"
        assert any("Thiết bị sẵn sàng" in l["message"] for l in ld1_logs), "Missing Gate 4 Ready log!"

        test_capture.capture_window(atfarm_hwnd, str(VERIFY_DIR / "e2e-02-auto-launch-ready.png"))
        results["E2E-02"] = f"PASS ({launch_elapsed:.1f}s, 0 CMD flashes, state={ld1_final['state']})"

        # =====================================================================
        # E2E-03: Instant Pause Without Closing LD (<= 500ms SLA)
        # =====================================================================
        print("\n=== E2E-03: INSTANT PAUSE WITHOUT CLOSING LD (<= 500ms) ===")
        t_pause = time.monotonic()
        paused_view = api_spec01("toggle-device", app_id="kht2", device_id="ld-1", enabled="false")
        pause_ms = (time.monotonic() - t_pause) * 1000.0

        running_map = parse_ld_running_map()
        ld1_still_open = running_map.get("ld-1", {}).get("running", False)
        ld1_logs_after_pause = api_spec01("logs", device_id="ld-1")
        has_pause_log = any("tạm dừng an toàn" in l["message"] for l in ld1_logs_after_pause)

        print(
            f"  [E2E-03] Pause latency={pause_ms:.1f}ms, state={paused_view['state']}, "
            f"ld1_still_open={ld1_still_open}, has_pause_log={has_pause_log}"
        )
        assert paused_view["state"] == "PAUSED", f"Expected PAUSED, got {paused_view['state']}"
        assert pause_ms <= 500.0, f"Pause SLA violated: {pause_ms:.1f}ms > 500ms"
        assert ld1_still_open, "LDPlayer-1 (ld-1) was unexpectedly closed on Pause!"
        assert has_pause_log, "Missing pause log message!"

        test_capture.capture_window(atfarm_hwnd, str(VERIFY_DIR / "e2e-03-instant-pause.png"))
        results["E2E-03"] = f"PASS ({pause_ms:.1f}ms <= 500ms, LDPlayer-1 kept open)"

        # =====================================================================
        # E2E-04: Fast Resume (< 3s) & Multi-Instance Isolation (ld-1 vs ld-0)
        # =====================================================================
        print("\n=== E2E-04: FAST RESUME (< 3s) & MULTI-INSTANCE ISOLATION ===")
        t_resume = time.monotonic()
        api_spec01("toggle-device", app_id="kht2", device_id="ld-1", enabled="true")
        resumed_view = wait_for_device_state(
            "ld-1", {"READY_MONITORING", "RUNNING"}, timeout_sec=10.0
        )
        resume_sec = time.monotonic() - t_resume
        print(f"  [E2E-04] ld-1 Fast Resume elapsed={resume_sec:.2f}s, state={resumed_view['state']}")
        assert resume_sec < 3.0, f"Fast Resume exceeded 3s: {resume_sec:.2f}s"

        # Enable ld-0 with DIFFERENT task (`nv-phu`) to test multi-instance isolation
        api_spec01("toggle-task", app_id="kht2", device_id="ld-0", task_id="nv-phu", enabled="true")
        api_spec01("toggle-device", app_id="kht2", device_id="ld-0", enabled="true")
        ld0_final = wait_for_device_state(
            "ld-0",
            {"READY_MONITORING", "RUNNING", "NEEDS_ATTENTION", "ERROR"},
            timeout_sec=180.0,
        )
        print(f"  [E2E-04] ld-0 state={ld0_final['state']}, latest={ld0_final.get('latest_log_line')}")

        # Verify per-account profile isolation
        prof0 = api_spec01("profile", app_id="kht2", device_id="ld-0")
        prof1 = api_spec01("profile", app_id="kht2", device_id="ld-1")
        p0_enabled = [t["task_id"] for t in prof0["tasks"] if t["enabled"]]
        p1_enabled = [t["task_id"] for t in prof1["tasks"] if t["enabled"]]
        print(f"  [E2E-04] ld-0 enabled tasks={p0_enabled} | ld-1 enabled tasks={p1_enabled}")
        assert "nv-phu" in p0_enabled and "nv-chinhtuyen" not in p0_enabled
        assert "nv-chinhtuyen" in p1_enabled and "nv-phu" not in p1_enabled

        # Verify log isolation in memory
        logs0 = api_spec01("logs", device_id="ld-0")
        logs1 = api_spec01("logs", device_id="ld-1")
        assert len(logs0) > 0 and all(l["device_id"] == "ld-0" for l in logs0)
        assert len(logs1) > 0 and all(l["device_id"] == "ld-1" for l in logs1)

        # Verify rolling JSONL files on disk
        time.sleep(0.5)
        jsonl0 = logs_dir / "ld-0.jsonl"
        jsonl1 = logs_dir / "ld-1.jsonl"
        assert jsonl0.exists() and jsonl0.stat().st_size > 0, f"Missing {jsonl0}"
        assert jsonl1.exists() and jsonl1.stat().st_size > 0, f"Missing {jsonl1}"
        for fp, expected_dev in ((jsonl0, "ld-0"), (jsonl1, "ld-1")):
            lines = [ln for ln in fp.read_text(encoding="utf-8").splitlines() if ln.strip()]
            assert len(lines) > 0
            for ln in lines:
                rec = json.loads(ln)
                assert rec.get("device_id") == expected_dev, f"Cross-device leak in {fp}: {rec}"

        test_capture.capture_window(atfarm_hwnd, str(VERIFY_DIR / "e2e-04-multi-instance-isolation.png"))

        # Check 3 (SPEC_01.1 E2E-04): Click Focus onto LDPlayer-1 row and capture `e2e-04-focus-ld1.png`
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-1), 80, 60, 496, 830, 0x0040)
        user32.SetForegroundWindow(atfarm_hwnd)
        time.sleep(0.3)
        # Row 1 (LDPlayer-1) sits at client y ~ 115 (header 36 + toolbar 31 + row0 32 + row1/2 16), x ~ 150 (name column)
        fx, fy = client_to_screen(atfarm_hwnd, 150, 115)
        click_at(fx, fy)
        time.sleep(0.8)
        test_capture.capture_window(atfarm_hwnd, str(VERIFY_DIR / "e2e-04-focus-ld1.png"))
        user32.SetWindowPos(atfarm_hwnd, wintypes.HWND(-2), 80, 60, 496, 830, 0x0040)
        print(f"  [Check 3] Clicked Focus on LDPlayer-1 at ({fx},{fy}) -> saved e2e-04-focus-ld1.png & verified ld-1.jsonl clean.")

        results["E2E-04"] = (
            f"PASS (resume={resume_sec:.2f}s, ld-0={ld0_final['state']}, "
            f"ld-0.jsonl={jsonl0.stat().st_size}B, ld-1.jsonl={jsonl1.stat().st_size}B)"
        )

        # =====================================================================
        # E2E-05: Window Arrange (SPI_GETWORKAREA — No Upscale, Aspect Ratio < 2%, No Overlap)
        # =====================================================================
        print("\n=== E2E-05: SẮP XẾP CỬA SỔ GIẢ LẬP (SPI_GETWORKAREA — NO UPSCALE) ===")
        work = get_work_area()
        run_map_before = parse_ld_running_map()
        hwnd0 = run_map_before.get("ld-0", {}).get("top_hwnd", 0)
        hwnd1 = run_map_before.get("ld-1", {}).get("top_hwnd", 0)
        assert hwnd0 > 0 and hwnd1 > 0, f"Missing running LDPlayer HWNDs: {run_map_before}"

        r0_before = get_window_rect(hwnd0)
        r1_before = get_window_rect(hwnd1)
        b0_w, b0_h = r0_before.right - r0_before.left, r0_before.bottom - r0_before.top
        b1_w, b1_h = r1_before.right - r1_before.left, r1_before.bottom - r1_before.top
        print(
            f"  [E2E-05] BEFORE arrange: "
            f"ld-0=({r0_before.left},{r0_before.top},{r0_before.right},{r0_before.bottom}) [{b0_w}x{b0_h}] | "
            f"ld-1=({r1_before.left},{r1_before.top},{r1_before.right},{r1_before.bottom}) [{b1_w}x{b1_h}]"
        )

        arrange_res = api_spec01("arrange")
        print(f"  [E2E-05] Arrange response: {arrange_res}")
        time.sleep(1.2)

        r0 = get_window_rect(hwnd0)
        r1 = get_window_rect(hwnd1)
        a0_w, a0_h = r0.right - r0.left, r0.bottom - r0.top
        a1_w, a1_h = r1.right - r1.left, r1.bottom - r1.top
        ratio0_drift = abs((a0_w / a0_h) - (b0_w / b0_h)) / (b0_w / b0_h)
        ratio1_drift = abs((a1_w / a1_h) - (b1_w / b1_h)) / (b1_w / b1_h)

        print(
            f"  [E2E-05] WorkArea=({work.left},{work.top},{work.right},{work.bottom})\n"
            f"  [E2E-05] AFTER arrange:  "
            f"ld-0=({r0.left},{r0.top},{r0.right},{r0.bottom}) [{a0_w}x{a0_h}, ratio_drift={ratio0_drift*100:.2f}%] | "
            f"ld-1=({r1.left},{r1.top},{r1.right},{r1.bottom}) [{a1_w}x{a1_h}, ratio_drift={ratio1_drift*100:.2f}%]"
        )

        # Check 4 assertions: no upscale, aspect ratio < 2%, no overlap, strictly inside WorkArea
        assert a0_w <= b0_w and a0_h <= b0_h, f"ld-0 was upscaled! {b0_w}x{b0_h} -> {a0_w}x{a0_h}"
        assert a1_w <= b1_w and a1_h <= b1_h, f"ld-1 was upscaled! {b1_w}x{b1_h} -> {a1_w}x{a1_h}"
        assert ratio0_drift < 0.02, f"ld-0 aspect ratio drift >= 2%: {ratio0_drift*100:.2f}%"
        assert ratio1_drift < 0.02, f"ld-1 aspect ratio drift >= 2%: {ratio1_drift*100:.2f}%"
        assert r0.left >= work.left and r0.top >= work.top and r0.right <= work.right and r0.bottom <= work.bottom, (
            f"ld-0 outside SPI_GETWORKAREA: {r0.left},{r0.top},{r0.right},{r0.bottom}"
        )
        assert r1.left >= work.left and r1.top >= work.top and r1.right <= work.right and r1.bottom <= work.bottom, (
            f"ld-1 outside SPI_GETWORKAREA: {r1.left},{r1.top},{r1.right},{r1.bottom}"
        )
        overlaps = not (
            r0.right <= r1.left or r1.right <= r0.left or r0.bottom <= r1.top or r1.bottom <= r0.top
        )
        assert not overlaps, f"ld-0 and ld-1 overlap after arrange!"

        # Capture arranged LDPlayer windows + ATFarm via PrintWindow (reliable even on locked desktop)
        p_ld0_img = VERIFY_DIR / "e2e-05-ld0-window.png"
        p_ld1_img = VERIFY_DIR / "e2e-05-ld1-window.png"
        p_atf_img = VERIFY_DIR / "e2e-05-atfarm-final.png"
        test_capture.capture_window(hwnd0, str(p_ld0_img))
        test_capture.capture_window(hwnd1, str(p_ld1_img))
        test_capture.capture_window(atfarm_hwnd, str(p_atf_img))

        # Compose tiled visual proof preserving exact arranged geometry
        img0 = Image.open(p_ld0_img)
        img1 = Image.open(p_ld1_img)
        img_atf = Image.open(p_atf_img)
        gap = 12
        comp_w = img0.width + img1.width + img_atf.width + gap * 4
        comp_h = max(img0.height, img1.height, img_atf.height) + gap * 2
        composed = Image.new("RGB", (comp_w, comp_h), (24, 29, 39))
        composed.paste(img0, (gap, gap))
        composed.paste(img1, (gap * 2 + img0.width, gap))
        composed.paste(img_atf, (gap * 3 + img0.width + img1.width, gap))
        composed.save(str(VERIFY_DIR / "e2e-05-window-arrange.png"))
        results["E2E-05"] = (
            f"PASS (no upscale, drift={max(ratio0_drift, ratio1_drift)*100:.2f}%, "
            f"ld-0: {b0_w}x{b0_h}->{a0_w}x{a0_h} at ({r0.left},{r0.top}), "
            f"ld-1: {b1_w}x{b1_h}->{a1_w}x{a1_h} at ({r1.left},{r1.top}))"
        )

        print("\n=== TỔNG KẾT SPEC_01 REAL E2E VERIFICATION ===")
        for k, v in results.items():
            print(f"  {k}: {v}")
        return True

    finally:
        # Clean pause before closing ATFarm
        try:
            api_spec01("toggle-device", app_id="kht2", device_id="ld-0", enabled="false")
            api_spec01("toggle-device", app_id="kht2", device_id="ld-1", enabled="false")
        except Exception:
            pass
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
        try:
            run_ldconsole("quitall")
        except Exception:
            pass


if __name__ == "__main__":
    ok = main()
    sys.exit(0 if ok else 1)
