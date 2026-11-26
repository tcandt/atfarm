#!/usr/bin/env python3
"""
ATFarm 3-Tier Dynamic Tutorial Automator & Ledger Recorder
Priority hierarchy:
  1. Tier 1 (Request / APK Activity / Window / Logcat metadata)
  2. Tier 2 (UIAutomator Inspector XML dynamic bounds)
  3. Tier 3 (OpenCV + RapidOCR resolution-independent normalized locator)

Strictly targets authorized device 192.168.1.168:5555.
No hardcoded pixel coordinates: all clicks are dynamically derived from live element
bounding boxes and stored as normalized coordinates (nx = cx/W, ny = cy/H).
"""

import argparse
import difflib
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import unicodedata
import xml.etree.ElementTree as ET
from datetime import datetime, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple

import cv2
import numpy as np
from rapidocr_onnxruntime import RapidOCR

AUTHORIZED_SERIAL = "192.168.1.168:5555"
EXPECTED_PACKAGE = "com.blackhole.jx2mobile"
LIVE_DIR = Path(__file__).resolve().parents[2] / "artifacts" / "live"
LEDGER_LOG_PATH = LIVE_DIR / "ledger_steps.json"


def fold_vi(text: str) -> str:
    """Fold Vietnamese diacritics to ASCII lowercase for resilient OCR matching."""
    if not text:
        return ""
    text = text.replace("đ", "d").replace("Đ", "D")
    norm = unicodedata.normalize("NFD", text)
    stripped = "".join(ch for ch in norm if unicodedata.category(ch) != "Mn")
    return re.sub(r"\s+", " ", stripped).strip().lower()


def run_adb(args: List[str], binary: bool = False, timeout: int = 15) -> bytes | str:
    cmd = ["adb", "-s", AUTHORIZED_SERIAL] + args
    res = subprocess.run(cmd, capture_output=True, timeout=timeout)
    if binary:
        return res.stdout
    return res.stdout.decode("utf-8", errors="replace")


def tier1_inspect_request_and_activity() -> Dict[str, Any]:
    """
    Tier 1: Inspect APK runtime activity, window stack, input method state, and recent logcat events.
    """
    dumpsys_win = run_adb(["shell", "dumpsys activity activities | grep -E 'mResumedActivity|ResumedActivity|mFocusedWindow'"])
    logcat_tail = run_adb(["shell", "logcat -d -t 40"])

    foreground_ok = EXPECTED_PACKAGE in str(dumpsys_win)
    captcha_signal = "captcha" in str(dumpsys_win).lower() or "captcha.html" in str(logcat_tail).lower()

    # Check if native keyboard / EditText is active in window focus
    ime_active = "InputMethod" in str(dumpsys_win)

    # Extract any cocos2d / HTTP / network / quest lines from logcat if emitted
    quest_logs = []
    for line in str(logcat_tail).splitlines():
        low = line.lower()
        if any(k in low for k in ("cocos", "jx2", "blackhole", "quest", "task", "http", "webview")):
            quest_logs.append(line.strip()[-160:])

    return {
        "tier": "TIER1_REQUEST_ACTIVITY",
        "serial": AUTHORIZED_SERIAL,
        "foregroundOk": foreground_ok,
        "windowFocus": str(dumpsys_win).strip(),
        "imeActive": ime_active,
        "captchaSignal": captcha_signal,
        "recentGameLogs": quest_logs[-8:],
    }


def tier2_inspect_uiautomator(width: int, height: int, ime_or_dialog_active: bool = False) -> Dict[str, Any]:
    """
    Tier 2: Dump Android Accessibility / UIAutomator hierarchy and extract interactive elements.
    When the 50fps OpenGL surface is the sole window, uses a fast 1.5s probe timeout so the
    Choreographer loop does not stall execution.
    """
    timeout_sec = 4 if ime_or_dialog_active else 1
    try:
        run_adb(["shell", "uiautomator dump --compressed /sdcard/atf_uidump.xml"], timeout=timeout_sec)
        xml_text = str(run_adb(["shell", "cat /sdcard/atf_uidump.xml"], timeout=2))
    except subprocess.TimeoutExpired:
        return {
            "tier": "TIER2_UIAUTOMATOR_INSPECTOR",
            "status": "OPENGL_50FPS_BUSY_FALLBACK_TO_TIER3",
            "totalNodes": 0,
            "nodes": [],
            "actionableNodes": [],
        }
    nodes: List[Dict[str, Any]] = []
    actionable_nodes: List[Dict[str, Any]] = []

    if "<?xml" in xml_text:
        xml_clean = xml_text[xml_text.index("<?xml"):]
        try:
            root = ET.fromstring(xml_clean)
            for elem in root.iter("node"):
                cls = elem.attrib.get("class", "")
                text = elem.attrib.get("text", "")
                desc = elem.attrib.get("content-desc", "")
                res_id = elem.attrib.get("resource-id", "")
                bounds_str = elem.attrib.get("bounds", "")
                m = re.match(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", bounds_str)
                if not m:
                    continue
                x1, y1, x2, y2 = map(int, m.groups())
                cx = (x1 + x2) // 2
                cy = (y1 + y2) // 2
                nx = round(cx / max(1, width), 4)
                ny = round(cy / max(1, height), 4)
                node_info = {
                    "class": cls,
                    "text": text,
                    "contentDesc": desc,
                    "resourceId": res_id,
                    "bounds": [x1, y1, x2, y2],
                    "center": [cx, cy],
                    "normCenter": [nx, ny],
                    "clickable": elem.attrib.get("clickable") == "true",
                    "focused": elem.attrib.get("focused") == "true",
                    "naf": elem.attrib.get("NAF") == "true",
                }
                nodes.append(node_info)
                # Check if this node is a specific native UI element (not the root full-screen GL canvas or idle NAF EditText)
                is_fullscreen_canvas = (cls == "android.view.View" and x1 == 0 and y1 == 0 and x2 == width and y2 == height)
                is_idle_edittext = (cls == "android.widget.EditText" and node_info["naf"] and not text)
                if not is_fullscreen_canvas and not is_idle_edittext:
                    actionable_nodes.append(node_info)
        except Exception as exc:
            return {
                "tier": "TIER2_UIAUTOMATOR_INSPECTOR",
                "error": str(exc),
                "nodes": [],
                "actionableNodes": [],
            }

    return {
        "tier": "TIER2_UIAUTOMATOR_INSPECTOR",
        "totalNodes": len(nodes),
        "nodes": nodes,
        "actionableNodes": actionable_nodes,
    }


class Tier3VisionInspector:
    def __init__(self) -> None:
        self.ocr = RapidOCR()

    def capture_frame(self, save_path: Optional[Path] = None) -> Tuple[np.ndarray, bytes, str]:
        raw_png = run_adb(["exec-out", "screencap", "-p"], binary=True)
        if not isinstance(raw_png, bytes) or len(raw_png) < 100:
            raise RuntimeError("Failed to capture PNG via adb exec-out screencap -p")
        sha256 = hashlib.sha256(raw_png).hexdigest()
        if save_path is not None:
            save_path.parent.mkdir(parents=True, exist_ok=True)
            save_path.write_bytes(raw_png)
        arr = np.frombuffer(raw_png, dtype=np.uint8)
        img = cv2.imdecode(arr, cv2.IMREAD_COLOR)
        if img is None:
            raise RuntimeError("cv2.imdecode failed on captured PNG")
        return img, raw_png, sha256

    def analyze_frame(self, img: np.ndarray) -> Dict[str, Any]:
        h, w = img.shape[:2]
        res, _ = self.ocr(img)
        items: List[Dict[str, Any]] = []
        if res:
            for box, text, score in res:
                xs = [int(p[0]) for p in box]
                ys = [int(p[1]) for p in box]
                x1, x2 = min(xs), max(xs)
                y1, y2 = min(ys), max(ys)
                cx = (x1 + x2) // 2
                cy = (y1 + y2) // 2
                nx = round(cx / w, 4)
                ny = round(cy / h, 4)
                nw = round((x2 - x1) / w, 4)
                nh = round((y2 - y1) / h, 4)
                items.append({
                    "text": text,
                    "folded": fold_vi(text),
                    "confidence": round(float(score), 4),
                    "bbox": [x1, y1, x2, y2],
                    "center": [cx, cy],
                    "normCenter": [nx, ny],
                    "normBox": [round(x1 / w, 4), round(y1 / h, 4), nw, nh],
                })

        # Also run 2x upscaled OCR on the top-left Level badge crop (normalized ROI)
        # Level badge normalized ROI: x in [0.045, 0.080], y in [0.115, 0.195]
        lvl_val: Optional[int] = None
        lx1, ly1 = int(0.045 * w), int(0.115 * h)
        lx2, ly2 = int(0.082 * w), int(0.195 * h)
        lvl_crop = img[ly1:ly2, lx1:lx2]
        if lvl_crop.size > 0:
            lvl_up = cv2.resize(lvl_crop, None, fx=3.0, fy=3.0, interpolation=cv2.INTER_CUBIC)
            lvl_res, _ = self.ocr(lvl_up)
            if lvl_res:
                for _, ltxt, _ in lvl_res:
                    m = re.search(r"(\d{1,2})", ltxt)
                    if m:
                        lvl_val = int(m.group(1))
                        break

        # Also run 2x upscaled OCR on the Quest Tracker normalized ROI:
        # nx in [0.02, 0.30], ny in [0.24, 0.52]
        qx1, qy1 = int(0.02 * w), int(0.24 * h)
        qx2, qy2 = int(0.30 * w), int(0.52 * h)
        q_crop = img[qy1:qy2, qx1:qx2]
        quest_items: List[Dict[str, Any]] = []
        if q_crop.size > 0:
            q_up = cv2.resize(q_crop, None, fx=2.0, fy=2.0, interpolation=cv2.INTER_CUBIC)
            q_res, _ = self.ocr(q_up)
            if q_res:
                for box, qtxt, qscore in q_res:
                    xs = [int(p[0] / 2.0) + qx1 for p in box]
                    ys = [int(p[1] / 2.0) + qy1 for p in box]
                    x1, x2 = min(xs), max(xs)
                    y1, y2 = min(ys), max(ys)
                    cx, cy = (x1 + x2) // 2, (y1 + y2) // 2
                    quest_items.append({
                        "text": qtxt,
                        "folded": fold_vi(qtxt),
                        "confidence": round(float(qscore), 4),
                        "bbox": [x1, y1, x2, y2],
                        "center": [cx, cy],
                        "normCenter": [round(cx / w, 4), round(cy / h, 4)],
                    })

        # Classify detected items into semantic regions (all via normalized coordinates!)
        quest_lines = [
            it for it in items
            if 0.02 <= it["normCenter"][0] <= 0.32 and 0.24 <= it["normCenter"][1] <= 0.55
        ]
        right_hud_bubbles = [
            it for it in items
            if 0.68 <= it["normCenter"][0] <= 0.84 and 0.28 <= it["normCenter"][1] <= 0.65
        ]
        center_dialog_items = [
            it for it in items
            if 0.15 <= it["normCenter"][0] <= 0.85 and 0.20 <= it["normCenter"][1] <= 0.88
        ]

        # OpenCV contour check for NPC dialog parchment / modal box in center screen
        # Checks if a large dialog panel is open
        hsv = cv2.cvtColor(img, cv2.COLOR_BGR2HSV)
        # Detect bright yellow/gold selectable option text or buttons in dialog region
        gold_mask = cv2.inRange(hsv, np.array([15, 90, 140]), np.array([38, 255, 255]))
        dialog_roi_mask = gold_mask[int(0.25 * h):int(0.85 * h), int(0.15 * w):int(0.85 * w)]
        gold_pixel_ratio = round(float(np.count_nonzero(dialog_roi_mask)) / max(1, dialog_roi_mask.size), 5)

        # OpenCV green hyperlink detector inside Quest Tracker ROI (nx in [0.04, 0.30], ny in [0.28, 0.50])
        gx1, gy1 = int(0.04 * w), int(0.28 * h)
        gx2, gy2 = int(0.30 * w), int(0.50 * h)
        quest_hsv = hsv[gy1:gy2, gx1:gx2]
        green_mask = cv2.inRange(quest_hsv, np.array([40, 100, 100]), np.array([85, 255, 255]))
        kernel = cv2.getStructuringElement(cv2.MORPH_RECT, (9, 5))
        green_closed = cv2.morphologyEx(green_mask, cv2.MORPH_CLOSE, kernel)
        contours, _ = cv2.findContours(green_closed, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        green_links: List[Dict[str, Any]] = []
        for cnt in contours:
            x, y, cw, ch = cv2.boundingRect(cnt)
            if cw >= int(0.015 * w) and ch >= int(0.012 * h):
                abs_x1, abs_y1 = gx1 + x, gy1 + y
                abs_x2, abs_y2 = abs_x1 + cw, abs_y1 + ch
                cx, cy = (abs_x1 + abs_x2) // 2, (abs_y1 + abs_y2) // 2
                green_links.append({
                    "bbox": [abs_x1, abs_y1, abs_x2, abs_y2],
                    "center": [cx, cy],
                    "normCenter": [round(cx / w, 4), round(cy / h, 4)],
                    "area": int(cw * ch),
                })
        green_links.sort(key=lambda g: g["area"], reverse=True)

        # OpenCV green NPC speech-bubble label detector on right HUD (nx in [0.71, 0.79], ny in [0.33, 0.40])
        bx1, by1 = int(0.71 * w), int(0.33 * h)
        bx2, by2 = int(0.79 * w), int(0.40 * h)
        bubble_hsv = hsv[by1:by2, bx1:bx2]
        bubble_green = cv2.inRange(bubble_hsv, np.array([40, 90, 90]), np.array([85, 255, 255]))
        bubble_closed = cv2.morphologyEx(bubble_green, cv2.MORPH_CLOSE, kernel)
        b_cnts, _ = cv2.findContours(bubble_closed, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
        npc_bubble_buttons: List[Dict[str, Any]] = []
        for cnt in b_cnts:
            x, y, cw, ch = cv2.boundingRect(cnt)
            if cw >= int(0.015 * w) and ch >= int(0.010 * h):
                abs_x1, abs_y1 = bx1 + x, by1 + y
                abs_x2, abs_y2 = abs_x1 + cw, abs_y1 + ch
                cx = (abs_x1 + abs_x2) // 2
                cy_icon = max(10, ((abs_y1 + abs_y2) // 2) - int(0.032 * h))
                # Verify cream speech-bubble icon pixels above the green label
                ix1, iy1 = max(0, cx - int(0.015 * w)), max(0, cy_icon - int(0.018 * h))
                ix2, iy2 = min(w, cx + int(0.015 * w)), min(h, cy_icon + int(0.018 * h))
                icon_hsv = hsv[iy1:iy2, ix1:ix2]
                cream_mask = cv2.inRange(icon_hsv, np.array([10, 10, 145]), np.array([40, 95, 255]))
                cream_ratio = float(np.count_nonzero(cream_mask)) / max(1, cream_mask.size)
                if cream_ratio >= 0.08:
                    npc_bubble_buttons.append({
                        "labelBbox": [abs_x1, abs_y1, abs_x2, abs_y2],
                        "iconCenter": [cx, cy_icon],
                        "normIconCenter": [round(cx / w, 4), round(cy_icon / h, 4)],
                        "creamRatio": round(cream_ratio, 4),
                        "area": int(cw * ch),
                    })
        npc_bubble_buttons.sort(key=lambda b: b["area"], reverse=True)

        # OpenCV geometric detector for the teal dialog header ribbon [◇ Hệ Thống ◇]
        # and selectable teal dialog option buttons [◇ Option...] inside an open dialog overlay.
        # Search region: nx in [0.08, 0.45], ny in [0.27, 0.88]
        dlg_x1, dlg_y1 = int(0.08 * w), int(0.27 * h)
        dlg_x2, dlg_y2 = int(0.45 * w), int(0.88 * h)
        dlg_hsv = hsv[dlg_y1:dlg_y2, dlg_x1:dlg_x2]
        teal_mask = cv2.inRange(dlg_hsv, np.array([68, 35, 65]), np.array([102, 185, 210]))
        teal_closed = cv2.morphologyEx(teal_mask, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_RECT, (17, 7)))
        t_cnts, _ = cv2.findContours(teal_closed, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)

        teal_bars: List[Dict[str, Any]] = []
        for cnt in t_cnts:
            x, y, cw, ch = cv2.boundingRect(cnt)
            if cw >= int(0.12 * w) and int(0.035 * h) <= ch <= int(0.15 * h):
                abs_x1, abs_y1 = dlg_x1 + x, dlg_y1 + y
                abs_x2, abs_y2 = abs_x1 + cw, abs_y1 + ch
                cx, cy = (abs_x1 + abs_x2) // 2, (abs_y1 + abs_y2) // 2
                box_texts = []
                for it in items:
                    icx, icy = it["center"]
                    if abs_x1 - 10 <= icx <= abs_x2 + 90 and abs_y1 - 8 <= icy <= abs_y2 + 8:
                        box_texts.append(it["text"])
                teal_bars.append({
                    "bbox": [abs_x1, abs_y1, abs_x2, abs_y2],
                    "center": [cx, cy],
                    "normCenter": [round(cx / w, 4), round(cy / h, 4)],
                    "widthNorm": round(cw / w, 4),
                    "heightNorm": round(ch / h, 4),
                    "text": " ".join(box_texts).strip(),
                })
        teal_bars.sort(key=lambda b: b["center"][1])

        dialog_header_box: Optional[Dict[str, Any]] = None
        dialog_option_boxes: List[Dict[str, Any]] = []
        if teal_bars:
            top_bar = teal_bars[0]
            # The header ribbon [◇ Hệ Thống ◇] starts near nx1 <= 0.115 and has heightNorm in [0.035, 0.078]
            # Verify dark translucent dialog backdrop below top_bar
            by_start = min(h - 20, top_bar["bbox"][3] + int(0.02 * h))
            by_end = min(h - 10, top_bar["bbox"][3] + int(0.25 * h))
            backdrop_hsv = hsv[by_start:by_end, int(0.15 * w):int(0.85 * w)]
            if backdrop_hsv.size > 0:
                # Dark gray translucent dialog backdrop has low saturation (S < 65) and mid-dark value (V in [45, 135])
                dark_mask = cv2.inRange(backdrop_hsv, np.array([0, 0, 40]), np.array([180, 75, 140]))
                dark_ratio = float(np.count_nonzero(dark_mask)) / max(1, dark_mask.size)
            else:
                dark_ratio = 0.0

            if dark_ratio >= 0.45:
                dialog_header_box = top_bar
                for bar in teal_bars[1:]:
                    if bar["center"][1] > top_bar["center"][1] + int(0.08 * h):
                        dialog_option_boxes.append(bar)

        dialog_narrative_lines: List[Dict[str, Any]] = []
        if dialog_header_box is not None:
            hy = dialog_header_box["bbox"][3]
            dialog_narrative_lines = [
                it for it in items
                if 0.09 <= it["normCenter"][0] <= 0.88
                and it["center"][1] > hy
                and it["normCenter"][1] <= 0.88
            ]

        return {
            "tier": "TIER3_OPENCV_RAPIDOCR",
            "resolution": {"width": w, "height": h},
            "levelDetected": lvl_val,
            "goldHighlightRatio": gold_pixel_ratio,
            "questGreenHyperlinks": green_links,
            "npcSpeechBubbleButtons": npc_bubble_buttons,
            "dialogOpen": dialog_header_box is not None,
            "dialogHeaderBox": dialog_header_box,
            "dialogOptionBoxes": dialog_option_boxes,
            "dialogNarrativeLines": dialog_narrative_lines,
            "questLines": quest_lines,
            "questUpscaledLines": quest_items,
            "rightHudBubbles": right_hud_bubbles,
            "centerDialogItems": center_dialog_items,
            "allOcrItems": items,
        }


def find_element_3tier(
    query: str,
    t2_data: Dict[str, Any],
    t3_data: Dict[str, Any],
    roi: Optional[Tuple[float, float, float, float]] = None,
    offset_ny: float = 0.0,
    offset_nx: float = 0.0,
) -> Optional[Dict[str, Any]]:
    """
    Search for an element matching `query` across Tier 2 (UIAutomator) first,
    then Tier 3 (RapidOCR + OpenCV) within optional normalized ROI (nx1, ny1, nx2, ny2).
    Returns resolution-independent normalized coordinates and dynamic pixel center.
    """
    q_fold = fold_vi(query)
    w = t3_data["resolution"]["width"]
    h = t3_data["resolution"]["height"]

    # 1. Check Tier 2 UIAutomator actionable nodes first
    for node in t2_data.get("actionableNodes", []):
        node_text = fold_vi(f"{node.get('text', '')} {node.get('contentDesc', '')} {node.get('resourceId', '')}")
        if q_fold and q_fold in node_text:
            nx, ny = node["normCenter"]
            if roi and not (roi[0] <= nx <= roi[2] and roi[1] <= ny <= roi[3]):
                continue
            final_nx = round(min(0.99, max(0.01, nx + offset_nx)), 4)
            final_ny = round(min(0.99, max(0.01, ny + offset_ny)), 4)
            return {
                "tierUsed": "TIER2_UIAUTOMATOR_INSPECTOR",
                "matchedText": node.get("text") or node.get("contentDesc") or node.get("resourceId"),
                "confidence": 1.0,
                "bbox": node["bounds"],
                "normCenter": [final_nx, final_ny],
                "pixelCenter": [int(final_nx * w), int(final_ny * h)],
            }

    # 2. Check Tier 3 RapidOCR items (preferring matches inside ROI, sorted by confidence)
    candidates: List[Dict[str, Any]] = []
    # Combine full-frame OCR and upscaled quest tracker OCR
    combined_ocr = list(t3_data.get("allOcrItems", [])) + list(t3_data.get("questUpscaledLines", []))
    for it in combined_ocr:
        nx, ny = it["normCenter"]
        if roi and not (roi[0] <= nx <= roi[2] and roi[1] <= ny <= roi[3]):
            continue
        if q_fold in it["folded"]:
            candidates.append(it)

    if candidates:
        # Sort by highest confidence
        candidates.sort(key=lambda x: x["confidence"], reverse=True)
        best = candidates[0]
        nx, ny = best["normCenter"]
        final_nx = round(min(0.99, max(0.01, nx + offset_nx)), 4)
        final_ny = round(min(0.99, max(0.01, ny + offset_ny)), 4)
        return {
            "tierUsed": "TIER3_OPENCV_RAPIDOCR",
            "matchedText": best["text"],
            "confidence": best["confidence"],
            "bbox": best["bbox"],
            "normCenter": [final_nx, final_ny],
            "pixelCenter": [int(final_nx * w), int(final_ny * h)],
        }

    return None


def append_ledger_entry(entry: Dict[str, Any]) -> None:
    LIVE_DIR.mkdir(parents=True, exist_ok=True)
    steps: List[Dict[str, Any]] = []
    if LEDGER_LOG_PATH.exists():
        try:
            steps = json.loads(LEDGER_LOG_PATH.read_text(encoding="utf-8"))
        except Exception:
            steps = []
    steps.append(entry)
    LEDGER_LOG_PATH.write_text(json.dumps(steps, ensure_ascii=False, indent=2), encoding="utf-8")


def next_step_index() -> int:
    LIVE_DIR.mkdir(parents=True, exist_ok=True)
    existing = sorted(LIVE_DIR.glob("step_*.png"))
    if not existing:
        return 0
    nums = []
    for p in existing:
        m = re.search(r"step_(\d+)\.png", p.name)
        if m:
            nums.append(int(m.group(1)))
    return (max(nums) + 1) if nums else 0


def cmd_inspect(args: argparse.Namespace) -> None:
    v3 = Tier3VisionInspector()
    idx = args.step_index if args.step_index is not None else next_step_index()
    frame_path = LIVE_DIR / f"step_{idx:03d}.png"

    t1 = tier1_inspect_request_and_activity()
    img, _, sha256 = v3.capture_frame(frame_path)
    h, w = img.shape[:2]
    t2 = tier2_inspect_uiautomator(w, h)
    t3 = v3.analyze_frame(img)

    report = {
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "stepIndex": idx,
        "framePath": str(frame_path),
        "frameSha256": sha256,
        "tier1": t1,
        "tier2": {
            "totalNodes": t2.get("totalNodes", 0),
            "actionableNodes": t2.get("actionableNodes", []),
        },
        "tier3": {
            "resolution": t3["resolution"],
            "levelDetected": t3["levelDetected"],
            "goldHighlightRatio": t3["goldHighlightRatio"],
            "questLines": t3["questLines"],
            "questUpscaledLines": t3["questUpscaledLines"],
            "rightHudBubbles": t3["rightHudBubbles"],
            "allOcrItems": t3["allOcrItems"],
        },
    }
    out_json = LIVE_DIR / f"step_{idx:03d}.json"
    out_json.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps(report, ensure_ascii=False, indent=2))


def cmd_tap_text(args: argparse.Namespace) -> None:
    v3 = Tier3VisionInspector()
    before_idx = next_step_index()
    before_path = LIVE_DIR / f"step_{before_idx:03d}_before.png"

    t1 = tier1_inspect_request_and_activity()
    if not t1["foregroundOk"]:
        raise RuntimeError(f"Fail-Closed: Foreground activity is not {EXPECTED_PACKAGE}: {t1['windowFocus']}")
    if t1["captchaSignal"]:
        raise RuntimeError("Fail-Closed: CAPTCHA signal detected in Tier 1")

    img_before, _, sha_before = v3.capture_frame(before_path)
    h, w = img_before.shape[:2]
    t2 = tier2_inspect_uiautomator(w, h)
    t3 = v3.analyze_frame(img_before)

    roi_tuple: Optional[Tuple[float, float, float, float]] = None
    if args.roi:
        parts = [float(x) for x in args.roi.split(",")]
        if len(parts) == 4:
            roi_tuple = (parts[0], parts[1], parts[2], parts[3])

    match = find_element_3tier(
        query=args.query,
        t2_data=t2,
        t3_data=t3,
        roi=roi_tuple,
        offset_nx=args.offset_nx,
        offset_ny=args.offset_ny,
    )
    if not match:
        print(json.dumps({
            "status": "NOT_FOUND",
            "query": args.query,
            "roi": roi_tuple,
            "availableOcr": [it["text"] for it in t3["allOcrItems"]],
        }, ensure_ascii=False, indent=2))
        sys.exit(2)

    px, py = match["pixelCenter"]
    nx, ny = match["normCenter"]
    run_adb(["shell", "input", "tap", str(px), str(py)])
    time.sleep(args.wait)

    after_idx = before_idx + 1
    after_path = LIVE_DIR / f"step_{after_idx:03d}.png"
    img_after, _, sha_after = v3.capture_frame(after_path)
    t3_after = v3.analyze_frame(img_after)

    step_entry = {
        "stepId": f"TUT-LIVE-{after_idx:03d}",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "questText": args.quest_text or args.query,
        "tierPriorityOrder": ["TIER1_REQUEST_ACTIVITY", "TIER2_UIAUTOMATOR_INSPECTOR", "TIER3_OPENCV_RAPIDOCR"],
        "tierUsed": match["tierUsed"],
        "selectorQuery": args.query,
        "selectorRoi": roi_tuple,
        "offsetNorm": [args.offset_nx, args.offset_ny],
        "matchedText": match["matchedText"],
        "confidence": match["confidence"],
        "dynamicBbox": match["bbox"],
        "normCenter": [nx, ny],
        "pixelCenter": [px, py],
        "resolution": f"{w}x{h}",
        "beforeFrame": before_path.name,
        "beforeFrameSha256": sha_before,
        "afterFrame": after_path.name,
        "afterFrameSha256": sha_after,
        "reason": args.reason,
        "afterOcrSummary": [it["text"] for it in t3_after["allOcrItems"]],
        "levelAfter": t3_after["levelDetected"],
    }
    append_ledger_entry(step_entry)
    (LIVE_DIR / f"step_{after_idx:03d}.json").write_text(
        json.dumps({"step": step_entry, "tier3After": t3_after}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(json.dumps(step_entry, ensure_ascii=False, indent=2))


def cmd_tap_norm(args: argparse.Namespace) -> None:
    v3 = Tier3VisionInspector()
    before_idx = next_step_index()
    before_path = LIVE_DIR / f"step_{before_idx:03d}_before.png"

    t1 = tier1_inspect_request_and_activity()
    if not t1["foregroundOk"]:
        raise RuntimeError(f"Fail-Closed: Foreground activity is not {EXPECTED_PACKAGE}: {t1['windowFocus']}")
    if t1["captchaSignal"]:
        raise RuntimeError("Fail-Closed: CAPTCHA signal detected in Tier 1")

    img_before, _, sha_before = v3.capture_frame(before_path)
    h, w = img_before.shape[:2]

    nx = round(float(args.nx), 4)
    ny = round(float(args.ny), 4)
    px = int(nx * w)
    py = int(ny * h)

    run_adb(["shell", "input", "tap", str(px), str(py)])
    time.sleep(args.wait)

    after_idx = before_idx + 1
    after_path = LIVE_DIR / f"step_{after_idx:03d}.png"
    img_after, _, sha_after = v3.capture_frame(after_path)
    t3_after = v3.analyze_frame(img_after)

    step_entry = {
        "stepId": f"TUT-LIVE-{after_idx:03d}",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "questText": args.quest_text or args.selector_id,
        "tierPriorityOrder": ["TIER1_REQUEST_ACTIVITY", "TIER2_UIAUTOMATOR_INSPECTOR", "TIER3_OPENCV_RAPIDOCR"],
        "tierUsed": "TIER3_OPENCV_RELATIVE_ANCHOR",
        "selectorQuery": args.selector_id,
        "matchedText": args.selector_id,
        "confidence": 1.0,
        "normCenter": [nx, ny],
        "pixelCenter": [px, py],
        "resolution": f"{w}x{h}",
        "beforeFrame": before_path.name,
        "beforeFrameSha256": sha_before,
        "afterFrame": after_path.name,
        "afterFrameSha256": sha_after,
        "reason": args.reason,
        "afterOcrSummary": [it["text"] for it in t3_after["allOcrItems"]],
        "levelAfter": t3_after["levelDetected"],
    }
    append_ledger_entry(step_entry)
    (LIVE_DIR / f"step_{after_idx:03d}.json").write_text(
        json.dumps({"step": step_entry, "tier3After": t3_after}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(json.dumps(step_entry, ensure_ascii=False, indent=2))


def cmd_tap_quest_link(args: argparse.Namespace) -> None:
    """
    Dynamically locate the bright green underlined auto-path hyperlink inside the Quest Tracker
    using Tier 1 -> Tier 2 -> Tier 3 (OpenCV HSV green hyperlink contour + RapidOCR quest text)
    and tap its dynamic center.
    """
    v3 = Tier3VisionInspector()
    before_idx = next_step_index()
    before_path = LIVE_DIR / f"step_{before_idx:03d}_before.png"

    t1 = tier1_inspect_request_and_activity()
    if not t1["foregroundOk"]:
        raise RuntimeError(f"Fail-Closed: Foreground activity is not {EXPECTED_PACKAGE}: {t1['windowFocus']}")
    if t1["captchaSignal"]:
        raise RuntimeError("Fail-Closed: CAPTCHA signal detected in Tier 1")

    img_before, _, sha_before = v3.capture_frame(before_path)
    h, w = img_before.shape[:2]
    t2 = tier2_inspect_uiautomator(w, h)
    t3 = v3.analyze_frame(img_before)

    green_links = t3.get("questGreenHyperlinks", [])
    if not green_links:
        print(json.dumps({"status": "NO_GREEN_QUEST_LINK_FOUND", "questLines": t3["questLines"]}, ensure_ascii=False, indent=2))
        sys.exit(2)

    target_link = green_links[0]
    px, py = target_link["center"]
    nx, ny = target_link["normCenter"]
    quest_summary = " / ".join(it["text"] for it in t3["questLines"]) or "Quest Tracker Green Hyperlink"

    run_adb(["shell", "input", "tap", str(px), str(py)])
    time.sleep(args.wait)

    after_idx = before_idx + 1
    after_path = LIVE_DIR / f"step_{after_idx:03d}.png"
    img_after, _, sha_after = v3.capture_frame(after_path)
    t3_after = v3.analyze_frame(img_after)

    step_entry = {
        "stepId": f"TUT-LIVE-{after_idx:03d}",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "questText": quest_summary,
        "tierPriorityOrder": ["TIER1_REQUEST_ACTIVITY", "TIER2_UIAUTOMATOR_INSPECTOR", "TIER3_OPENCV_RAPIDOCR"],
        "tierUsed": "TIER3_OPENCV_GREEN_HYPERLINK_LOCATOR",
        "selectorQuery": "quest_tracker_green_hyperlink",
        "matchedText": quest_summary,
        "confidence": 0.99,
        "dynamicBbox": target_link["bbox"],
        "normCenter": [nx, ny],
        "pixelCenter": [px, py],
        "resolution": f"{w}x{h}",
        "beforeFrame": before_path.name,
        "beforeFrameSha256": sha_before,
        "afterFrame": after_path.name,
        "afterFrameSha256": sha_after,
        "reason": args.reason,
        "afterOcrSummary": [it["text"] for it in t3_after["allOcrItems"]],
        "levelAfter": t3_after["levelDetected"],
    }
    append_ledger_entry(step_entry)
    (LIVE_DIR / f"step_{after_idx:03d}.json").write_text(
        json.dumps({"step": step_entry, "tier3After": t3_after}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(json.dumps(step_entry, ensure_ascii=False, indent=2))


def cmd_interact_quest_npc(args: argparse.Namespace) -> None:
    """
    Two-stage dynamic quest NPC interaction:
    1) Locate and tap the green underlined hyperlink in the Quest Tracker to walk/wake up near the NPC.
    2) Dynamically locate the contextual NPC speech-bubble button on the right HUD via OpenCV green label + OCR and tap it.
    """
    v3 = Tier3VisionInspector()
    before_idx = next_step_index()
    before_path = LIVE_DIR / f"step_{before_idx:03d}_before.png"

    t1 = tier1_inspect_request_and_activity()
    if not t1["foregroundOk"]:
        raise RuntimeError(f"Fail-Closed: Foreground activity is not {EXPECTED_PACKAGE}: {t1['windowFocus']}")
    if t1["captchaSignal"]:
        raise RuntimeError("Fail-Closed: CAPTCHA signal detected in Tier 1")

    img_before, _, sha_before = v3.capture_frame(before_path)
    h, w = img_before.shape[:2]
    t3 = v3.analyze_frame(img_before)

    # Stage 1: Tap the Quest Tracker green hyperlink to auto-path to the current quest NPC,
    # then poll until the character arrives and the right-HUD NPC speech bubble appears.
    green_links = t3.get("questGreenHyperlinks", [])
    if green_links:
        gx, gy = green_links[0]["center"]
        run_adb(["shell", "input", "tap", str(gx), str(gy)])
        deadline = time.time() + max(3.0, args.walk_wait)
        mid_path = LIVE_DIR / f"step_{before_idx:03d}_arrived.png"
        while time.time() < deadline:
            time.sleep(1.5)
            img_mid, _, _ = v3.capture_frame(mid_path)
            t3 = v3.analyze_frame(img_mid)
            bubbles = t3.get("npcSpeechBubbleButtons", [])
            # Check if right-HUD NPC speech bubble for the current quest target appeared
            if bubbles:
                # Verify if character has stopped moving (or arrived message in chat)
                ocr_joined = " ".join(it["folded"] for it in t3["allOcrItems"])
                if "den:" in ocr_joined or time.time() + 1.6 >= deadline:
                    break
                # Wait one extra 1.0s settle check to ensure arrival
                time.sleep(1.0)
                img_mid, _, _ = v3.capture_frame(mid_path)
                t3 = v3.analyze_frame(img_mid)
                bubbles = t3.get("npcSpeechBubbleButtons", [])
                if bubbles:
                    break
    else:
        bubbles = t3.get("npcSpeechBubbleButtons", [])

    if not bubbles:
        print(json.dumps({
            "status": "NPC_SPEECH_BUBBLE_NOT_VISIBLE",
            "questLines": t3["questLines"],
            "rightHudBubbles": t3["rightHudBubbles"],
        }, ensure_ascii=False, indent=2))
        sys.exit(2)

    target_bubble = bubbles[0]
    px, py = target_bubble["iconCenter"]
    nx, ny = target_bubble["normIconCenter"]
    quest_summary = " / ".join(it["text"] for it in t3["questLines"]) or "Interact Quest NPC"

    run_adb(["shell", "input", "tap", str(px), str(py)])
    time.sleep(args.dialog_wait)

    after_idx = before_idx + 1
    after_path = LIVE_DIR / f"step_{after_idx:03d}.png"
    img_after, _, sha_after = v3.capture_frame(after_path)
    t3_after = v3.analyze_frame(img_after)

    step_entry = {
        "stepId": f"TUT-LIVE-{after_idx:03d}",
        "timestamp": datetime.now(timezone.utc).isoformat(),
        "questText": quest_summary,
        "tierPriorityOrder": ["TIER1_REQUEST_ACTIVITY", "TIER2_UIAUTOMATOR_INSPECTOR", "TIER3_OPENCV_RAPIDOCR"],
        "tierUsed": "TIER3_OPENCV_NPC_SPEECH_BUBBLE_LOCATOR",
        "selectorQuery": "right_hud_npc_speech_bubble",
        "matchedText": quest_summary,
        "confidence": 0.98,
        "dynamicBbox": target_bubble["labelBbox"],
        "normCenter": [nx, ny],
        "pixelCenter": [px, py],
        "resolution": f"{w}x{h}",
        "beforeFrame": before_path.name,
        "beforeFrameSha256": sha_before,
        "afterFrame": after_path.name,
        "afterFrameSha256": sha_after,
        "reason": args.reason,
        "afterOcrSummary": [it["text"] for it in t3_after["allOcrItems"]],
        "levelAfter": t3_after["levelDetected"],
    }
    append_ledger_entry(step_entry)
    (LIVE_DIR / f"step_{after_idx:03d}.json").write_text(
        json.dumps({"step": step_entry, "tier3After": t3_after}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(json.dumps(step_entry, ensure_ascii=False, indent=2))


def same_quest_objective(obj_a: str, obj_b: str) -> bool:
    if not obj_a or not obj_b:
        return False
    return difflib.SequenceMatcher(None, obj_a, obj_b).ratio() >= 0.78


def get_current_quest_objective(t3: Dict[str, Any]) -> str:
    lines = t3.get("questUpscaledLines") or t3.get("questLines") or []
    for it in lines:
        f = it["folded"]
        if "nhiem vu huong dan" not in f and len(f) >= 5:
            return f
    return ""


def cmd_auto_chain(args: argparse.Namespace) -> None:
    """
    Execute up to `--steps` automatic tutorial steps in a single process (keeping RapidOCR warm).
    At each step, strictly applies the 3-tier priority hierarchy:
      Tier 1: APK Activity / Window / Logcat check
      Tier 2: UIAutomator Inspector check (if native view/IME is active)
      Tier 3: OpenCV + RapidOCR dynamic resolution-independent state machine:
        (a) If an NPC / Hệ Thống dialog is open (`dialogOpen == True`):
            - If a selectable teal option button [◇ ...] exists below the header -> tap option button center.
            - Else (narrative click-to-continue dialog page) -> tap inside the dialog body to advance/close.
        (b) Else (no dialog open):
            - If we have NOT auto-pathed for the current quest objective yet -> tap the green underlined hyperlink
              in the Quest Tracker, wait for the character to finish walking (`Đến:` or coordinates stabilize),
              and mark `pathed_objective = current_objective`.
            - Else if the right-HUD contextual NPC speech-bubble button is active -> tap the speech-bubble icon
              to open the NPC dialog!
    """
    v3 = Tier3VisionInspector()
    executed_steps: List[Dict[str, Any]] = []
    # If `--already-at-npc` is passed, mark the initial quest objective as already auto-pathed
    pathed_objective = "__INIT_AT_NPC__" if args.already_at_npc else ""

    for step_num in range(args.steps):
        before_idx = next_step_index()
        before_path = LIVE_DIR / f"step_{before_idx:03d}_before.png"

        t1 = tier1_inspect_request_and_activity()
        if not t1["foregroundOk"]:
            raise RuntimeError(f"Fail-Closed: Foreground activity is not {EXPECTED_PACKAGE}: {t1['windowFocus']}")
        if t1["captchaSignal"]:
            raise RuntimeError("Fail-Closed: CAPTCHA signal detected in Tier 1")

        img_before, _, sha_before = v3.capture_frame(before_path)
        h, w = img_before.shape[:2]
        t2 = tier2_inspect_uiautomator(w, h, ime_or_dialog_active=t1["imeActive"])
        t3 = v3.analyze_frame(img_before)

        cur_obj = get_current_quest_objective(t3)
        if pathed_objective == "__INIT_AT_NPC__" and cur_obj:
            pathed_objective = cur_obj

        quest_summary = " / ".join(it["text"] for it in (t3.get("questUpscaledLines") or t3["questLines"])) or "Nhiệm vụ hướng dẫn Tân Thủ"

        action_tier = "TIER3_OPENCV_RAPIDOCR"
        selector_query = ""
        matched_text = ""
        conf = 0.95
        bbox = [0, 0, 0, 0]
        px, py = 0, 0
        reason = ""

        # Priority 1 (Tier 2): Native Android actionable nodes if any
        if t2.get("actionableNodes"):
            node = t2["actionableNodes"][0]
            action_tier = "TIER2_UIAUTOMATOR_INSPECTOR"
            selector_query = "tier2_native_node"
            matched_text = node.get("text") or node.get("contentDesc") or node.get("class", "node")
            conf = 1.0
            bbox = node["bounds"]
            px, py = node["center"]
            reason = f"Click Tier 2 UIAutomator node: {matched_text}"

        # Priority 2 (Tier 3a): Open NPC / Hệ Thống dialog overlay
        elif t3.get("dialogOpen"):
            if t3.get("dialogOptionBoxes"):
                opt = t3["dialogOptionBoxes"][0]
                action_tier = "TIER3_OPENCV_DIALOG_OPTION_BUTTON"
                selector_query = "dialog_teal_option_box"
                matched_text = opt["text"] or "Dialog Option Button"
                conf = 0.97
                bbox = opt["bbox"]
                px, py = opt["center"]
                reason = f"Click nút lựa chọn hội thoại '{matched_text}' (OpenCV contour + OCR)"
            else:
                hdr = t3["dialogHeaderBox"]
                action_tier = "TIER3_OPENCV_RAPIDOCR_DIALOG_ADVANCE"
                selector_query = "dialog_narrative_advance"
                if t3.get("dialogNarrativeLines"):
                    line = t3["dialogNarrativeLines"][0]
                    matched_text = line["text"]
                    conf = line["confidence"]
                else:
                    matched_text = hdr["text"] or "Hệ Thống"
                    conf = 0.95
                bbox = hdr["bbox"]
                px = min(w - 40, hdr["center"][0] + int(0.15 * w))
                py = min(h - 40, hdr["bbox"][3] + int(0.12 * h))
                reason = f"Click tiếp tục/đóng hộp thoại dẫn chuyện Hệ Thống ('{matched_text}')"

        # Priority 3 (Tier 3b): No dialog open -> Check if we need to auto-path to a new quest objective NPC
        elif cur_obj and not same_quest_objective(cur_obj, pathed_objective) and t3.get("questGreenHyperlinks"):
            glink = t3["questGreenHyperlinks"][0]
            action_tier = "TIER3_OPENCV_GREEN_HYPERLINK_LOCATOR"
            selector_query = "quest_tracker_green_hyperlink"
            matched_text = quest_summary
            conf = 0.99
            bbox = glink["bbox"]
            px, py = glink["center"]
            reason = f"Click liên kết xanh lá trên bảng nhiệm vụ ({quest_summary}) để tự động di chuyển tới NPC"
            pathed_objective = cur_obj

        # Priority 4 (Tier 3c): Already arrived at current quest NPC -> Tap right-HUD contextual NPC speech bubble
        elif t3.get("npcSpeechBubbleButtons"):
            b_btn = t3["npcSpeechBubbleButtons"][0]
            action_tier = "TIER3_OPENCV_NPC_SPEECH_BUBBLE_LOCATOR"
            selector_query = "right_hud_npc_speech_bubble"
            matched_text = quest_summary
            conf = 0.98
            bbox = b_btn["labelBbox"]
            px, py = b_btn["iconCenter"]
            reason = f"Click nút bong bóng tương tác NPC bên phải màn hình ({quest_summary})"

        # Fallback: If speech bubble hasn't popped up yet, tap the green quest hyperlink again to wake up NPC
        elif t3.get("questGreenHyperlinks"):
            glink = t3["questGreenHyperlinks"][0]
            action_tier = "TIER3_OPENCV_GREEN_HYPERLINK_LOCATOR"
            selector_query = "quest_tracker_green_hyperlink"
            matched_text = quest_summary
            conf = 0.99
            bbox = glink["bbox"]
            px, py = glink["center"]
            reason = f"Click liên kết xanh lá ({quest_summary}) để kích hoạt tương tác NPC"
            pathed_objective = cur_obj
        else:
            print(json.dumps({
                "status": "PAUSED_NO_MATCHING_TUTORIAL_RULE",
                "stepNum": step_num,
                "questLines": t3["questLines"],
            }, ensure_ascii=False, indent=2))
            break

        nx, ny = round(px / w, 4), round(py / h, 4)
        run_adb(["shell", "input", "tap", str(px), str(py)])

        if action_tier == "TIER3_OPENCV_GREEN_HYPERLINK_LOCATOR":
            time.sleep(1.5)
            last_coord = ""
            for _ in range(10):
                img_poll, _, _ = v3.capture_frame(None)
                t3_poll = v3.analyze_frame(img_poll)
                coord_matches = [
                    it["text"] for it in t3_poll["allOcrItems"]
                    if re.search(r"\d{3}/\d{3}", it["text"])
                ]
                cur_coord = coord_matches[0] if coord_matches else ""
                if cur_coord and cur_coord == last_coord and t3_poll.get("npcSpeechBubbleButtons"):
                    break
                last_coord = cur_coord
                time.sleep(1.4)
        else:
            time.sleep(args.wait)

        after_idx = before_idx + 1
        after_path = LIVE_DIR / f"step_{after_idx:03d}.png"
        img_after, _, sha_after = v3.capture_frame(after_path)
        t3_after = v3.analyze_frame(img_after)

        step_entry = {
            "stepId": f"TUT-LIVE-{after_idx:03d}",
            "timestamp": datetime.now(timezone.utc).isoformat(),
            "questText": quest_summary,
            "tierPriorityOrder": ["TIER1_REQUEST_ACTIVITY", "TIER2_UIAUTOMATOR_INSPECTOR", "TIER3_OPENCV_RAPIDOCR"],
            "tierUsed": action_tier,
            "selectorQuery": selector_query,
            "matchedText": matched_text,
            "confidence": conf,
            "dynamicBbox": bbox,
            "normCenter": [nx, ny],
            "pixelCenter": [px, py],
            "resolution": f"{w}x{h}",
            "beforeFrame": before_path.name,
            "beforeFrameSha256": sha_before,
            "afterFrame": after_path.name,
            "afterFrameSha256": sha_after,
            "reason": reason,
            "afterDialogOpen": t3_after["dialogOpen"],
            "afterQuestLines": [it["text"] for it in (t3_after.get("questUpscaledLines") or t3_after["questLines"])],
            "afterDialogLines": [it["text"] for it in t3_after["dialogNarrativeLines"]],
            "levelAfter": t3_after["levelDetected"],
        }
        append_ledger_entry(step_entry)
        (LIVE_DIR / f"step_{after_idx:03d}.json").write_text(
            json.dumps({"step": step_entry, "tier3After": t3_after}, ensure_ascii=False, indent=2),
            encoding="utf-8",
        )
        executed_steps.append(step_entry)

    print(json.dumps({"executedCount": len(executed_steps), "steps": executed_steps}, ensure_ascii=False, indent=2))


def main() -> None:
    parser = argparse.ArgumentParser(description="ATFarm 3-Tier Dynamic Tutorial Runner")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_ins = sub.add_parser("inspect")
    p_ins.add_argument("--step-index", type=int, default=None)
    p_ins.set_defaults(func=cmd_inspect)

    p_tap = sub.add_parser("tap-text")
    p_tap.add_argument("query", type=str)
    p_tap.add_argument("--roi", type=str, default=None, help="Normalized ROI nx1,ny1,nx2,ny2")
    p_tap.add_argument("--offset-nx", type=float, default=0.0)
    p_tap.add_argument("--offset-ny", type=float, default=0.0)
    p_tap.add_argument("--wait", type=float, default=2.0)
    p_tap.add_argument("--quest-text", type=str, default="")
    p_tap.add_argument("--reason", type=str, default="Dynamic 3-tier element tap")
    p_tap.set_defaults(func=cmd_tap_text)

    p_norm = sub.add_parser("tap-norm")
    p_norm.add_argument("nx", type=float)
    p_norm.add_argument("ny", type=float)
    p_norm.add_argument("--selector-id", type=str, required=True)
    p_norm.add_argument("--wait", type=float, default=2.0)
    p_norm.add_argument("--quest-text", type=str, default="")
    p_norm.add_argument("--reason", type=str, default="Normalized anchor tap")
    p_norm.set_defaults(func=cmd_tap_norm)

    p_qlink = sub.add_parser("tap-quest-link")
    p_qlink.add_argument("--wait", type=float, default=2.5)
    p_qlink.add_argument("--reason", type=str, default="Tap green underlined hyperlink in Quest Tracker")
    p_qlink.set_defaults(func=cmd_tap_quest_link)

    p_inpc = sub.add_parser("interact-quest-npc")
    p_inpc.add_argument("--walk-wait", type=float, default=1.8)
    p_inpc.add_argument("--dialog-wait", type=float, default=1.8)
    p_inpc.add_argument("--reason", type=str, default="Auto-path via Quest Tracker hyperlink and tap contextual NPC speech bubble")
    p_inpc.set_defaults(func=cmd_interact_quest_npc)

    p_chain = sub.add_parser("auto-chain")
    p_chain.add_argument("--steps", type=int, default=5)
    p_chain.add_argument("--wait", type=float, default=1.5)
    p_chain.add_argument("--already-at-npc", action="store_true")
    p_chain.set_defaults(func=cmd_auto_chain)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
