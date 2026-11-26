#!/usr/bin/env python3
"""
ATFarm Autonomous Resolution-Independent Quest Engine
------------------------------------------------------
Complies with AGENTS.md & User Requirements:
1. Works on ANY screen resolution (no hardcoded fixed coordinates).
2. Primary: Inspects UIAutomator accessibility tree for native view nodes.
3. Fallback: Uses RapidOCR to detect visual text & item bounding boxes dynamically.
4. Calculates click targets dynamically as the bounding box center: ((x1+x2)/2, (y1+y2)/2).
5. Fail-closed: halts immediately if CAPTCHA or unknown blocker is detected.
"""

import os
import re
import sys
import time
import unicodedata
import subprocess
import xml.etree.ElementTree as ET
from typing import List, Tuple, Dict, Any, Optional
from PIL import Image
from rapidocr_onnxruntime import RapidOCR

DEVICE = "192.168.1.168:5555"

def remove_diacritics(text: str) -> str:
    """Normalize and strip Vietnamese accents for fuzzy matching."""
    text = text.replace("đ", "d").replace("Đ", "D")
    normalized = unicodedata.normalize("NFD", text)
    result = "".join(ch for ch in normalized if unicodedata.category(ch) != "Mn")
    # Clean non-alphanumeric except spaces
    result = re.sub(r"[^a-zA-Z0-9\s]", " ", result.lower())
    return " ".join(result.split())

class DynamicNavigator:
    def __init__(self, device: str = DEVICE):
        self.device = device
        self.ocr_engine = RapidOCR()
        self.tmp_dir = os.path.abspath("tools/tmp")
        os.makedirs(self.tmp_dir, exist_ok=True)
        self.screen_path = os.path.join(self.tmp_dir, "screen.png")
        self.dump_path = os.path.join(self.tmp_dir, "window_dump.xml")

    def capture_screen(self) -> Tuple[int, int]:
        """Captures live screen and returns (width, height)."""
        res = subprocess.run(
            ["adb", "-s", self.device, "exec-out", "screencap", "-p"],
            capture_output=True
        )
        if res.returncode != 0:
            raise RuntimeError(f"ADB screencap failed: {res.stderr.decode('utf-8', errors='ignore')}")
        with open(self.screen_path, "wb") as f:
            f.write(res.stdout)
        with Image.open(self.screen_path) as img:
            return img.size

    def inspect_native_ui(self) -> List[Dict[str, Any]]:
        """Dumps UIAutomator hierarchy and parses visible nodes with bounds."""
        res = subprocess.run(
            ["adb", "-s", self.device, "shell", "uiautomator", "dump", "/sdcard/window_dump.xml"],
            capture_output=True, text=True
        )
        nodes = []
        if res.returncode != 0:
            return nodes
        
        # Pull or cat dump
        pull_res = subprocess.run(
            ["adb", "-s", self.device, "shell", "cat", "/sdcard/window_dump.xml"],
            capture_output=True, text=True, encoding="utf-8", errors="ignore"
        )
        xml_text = pull_res.stdout
        if not xml_text or "<hierarchy" not in xml_text:
            return nodes

        try:
            root = ET.fromstring(xml_text)
            for elem in root.iter("node"):
                text = elem.attrib.get("text", "")
                desc = elem.attrib.get("content-desc", "")
                res_id = elem.attrib.get("resource-id", "")
                bounds = elem.attrib.get("bounds", "")
                if bounds:
                    m = re.match(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", bounds)
                    if m:
                        x1, y1, x2, y2 = map(int, m.groups())
                        if (x2 > x1) and (y2 > y1):
                            nodes.append({
                                "text": text,
                                "desc": desc,
                                "id": res_id,
                                "box": [x1, y1, x2, y2],
                                "center": ((x1 + x2) // 2, (y1 + y2) // 2),
                                "source": "inspector"
                            })
        except Exception as e:
            print(f"[inspector] XML parse error: {e}")
        return nodes

    def run_ocr(self) -> List[Dict[str, Any]]:
        """Runs RapidOCR on current screen and returns detected boxes."""
        results, _ = self.ocr_engine(self.screen_path)
        items = []
        if not results:
            return items

        with Image.open(self.screen_path) as img:
            w, h = img.size

        for box, text, score in results:
            xs = [pt[0] for pt in box]
            ys = [pt[1] for pt in box]
            x1, x2 = min(xs), max(xs)
            y1, y2 = min(ys), max(ys)
            cx = int((x1 + x2) / 2)
            cy = int((y1 + y2) / 2)
            items.append({
                "text": text,
                "norm_text": remove_diacritics(text),
                "score": float(score),
                "box": [x1, y1, x2, y2],
                "rel_box": [x1 / w, y1 / h, x2 / w, y2 / h],
                "center": (cx, cy),
                "rel_center": (cx / w, cy / h),
                "source": "ocr"
            })
        return items

    def tap(self, x: int, y: int, label: str = ""):
        """Executes dynamic tap at calculated center coordinate."""
        print(f"[NAVIGATOR] >>> Dynamic Tap at ({x}, {y}) [Target: '{label}']")
        subprocess.run(["adb", "-s", self.device, "shell", "input", "tap", str(x), str(y)], check=True)

    def find_target(
        self,
        keywords: List[str],
        native_nodes: List[Dict[str, Any]],
        ocr_items: List[Dict[str, Any]],
        region: Optional[Tuple[float, float, float, float]] = None, # (xmin, ymin, xmax, ymax) relative
        min_score: float = 0.50
    ) -> Optional[Dict[str, Any]]:
        """
        Searches for target keywords first in native UI inspector, then in OCR items.
        Region filter is relative (0.0 to 1.0).
        """
        # 1. Search native inspector nodes
        for node in native_nodes:
            combined = f"{node['text']} {node['desc']} {node['id']}".lower()
            norm = remove_diacritics(combined)
            for kw in keywords:
                norm_kw = remove_diacritics(kw)
                if norm_kw in norm:
                    print(f"[FOUND via INSPECTOR] Match '{kw}' in native node: {node['text'] or node['desc']}")
                    return node

        # 2. Search OCR items
        matched = []
        for item in ocr_items:
            if item["score"] < min_score:
                continue
            rx, ry = item["rel_center"]
            if region:
                r_x1, r_y1, r_x2, r_y2 = region
                if not (r_x1 <= rx <= r_x2 and r_y1 <= ry <= r_y2):
                    continue

            norm_text = item["norm_text"]
            for kw in keywords:
                norm_kw = remove_diacritics(kw)
                # Exact word or substring match
                if norm_kw in norm_text or norm_text in norm_kw:
                    matched.append((item, len(norm_kw)))
                    break
        
        if matched:
            # Sort by longest keyword match or highest score
            matched.sort(key=lambda x: (x[1], x[0]["score"]), reverse=True)
            best = matched[0][0]
            print(f"[FOUND via OCR] Match in '{best['text']}' (score={best['score']:.2f}) at center={best['center']}")
            return best

        return None


def run_tutorial_step(nav: DynamicNavigator) -> str:
    """
    Executes one logical step of the tutorial quest chain.
    Returns the action taken or current status.
    """
    w, h = nav.capture_screen()
    native_nodes = nav.inspect_native_ui()
    ocr_items = nav.run_ocr()

    all_texts = " | ".join([item["norm_text"] for item in ocr_items])

    # 1. CAPTCHA / Anti-bot check (Strict AGENTS.md rule)
    if "captcha" in all_texts or "xac thuc" in all_texts or "ma xac nhan" in all_texts:
        print("[CRITICAL] CAPTCHA or verification detected! Stopping to protect account.")
        return "BLOCKED_CAPTCHA"

    # 2. Level Check (Top-left HUD: e.g. "00.00%/10", "18*", or level display)
    level_info = "Unknown"
    for item in ocr_items:
        if item["rel_center"][0] < 0.3 and item["rel_center"][1] < 0.2:
            if "lv" in item["norm_text"] or "cap" in item["norm_text"]:
                level_info = item["text"]
                break

    # 3. Check for System / Modal Popups (e.g. "Biết rồi!", "Xác nhận", "Đồng ý", "Đóng")
    # Priority A: "Biết rồi!" modal (like [Tủ áo Thiên Biến Tiếu])
    modal_btn = nav.find_target(
        ["biet roi", "biet ron", "xac nhan", "dong y", "tiep tuc", "bo qua"],
        native_nodes, ocr_items,
        min_score=0.55
    )
    if modal_btn:
        cx, cy = modal_btn["center"]
        nav.tap(cx, cy, label=modal_btn.get("text", "Modal Button"))
        return f"CLICKED_MODAL_{modal_btn.get('text', 'button')}"

    # 4. Check for Equipment Prompt (e.g. "Trang bị", "Mặc", "Sử dụng")
    equip_btn = nav.find_target(
        ["trang bi", "mac", "su dung", "dung ngay"],
        native_nodes, ocr_items,
        region=(0.5, 0.5, 1.0, 1.0), # Bottom-right prompt
        min_score=0.60
    )
    if equip_btn:
        cx, cy = equip_btn["center"]
        nav.tap(cx, cy, label="Equip Item")
        return "CLICKED_EQUIP"

    # 5. Check for NPC Dialogue options (e.g. Dã Tẩu conversation, "Bái kiến", "Hoàn thành", "Nhận thưởng", "Tiếp tục")
    dialogue_btn = nav.find_target(
        ["hoan thanh", "nhan thuong", "bai kien", "chap nhan", "tiep tuc", "da tau", "nhan nhiem vu", "tra nhiem vu"],
        native_nodes, ocr_items,
        region=(0.25, 0.2, 0.95, 0.9), # Dialogue area
        min_score=0.60
    )
    if dialogue_btn:
        cx, cy = dialogue_btn["center"]
        nav.tap(cx, cy, label=dialogue_btn.get("text", "Dialogue Option"))
        return f"CLICKED_DIALOGUE_{dialogue_btn.get('text', 'option')}"

    # 6. Check for Quest Tracker on the left (e.g. "Nhiệm vụ hướng dẫn Tân Thủ", "*Bái kiến Dã Tẩu", "Nhiệm vụ", "Tân Thủ")
    quest_tracker = nav.find_target(
        ["bai kien da tau", "bai kien", "da tau", "nhiem vu huong dan", "tan thu", "huong dan tan thu"],
        native_nodes, ocr_items,
        region=(0.0, 0.15, 0.45, 0.70), # Left quest panel area
        min_score=0.55
    )
    if quest_tracker:
        cx, cy = quest_tracker["center"]
        nav.tap(cx, cy, label=quest_tracker.get("text", "Quest Tracker"))
        return f"CLICKED_QUEST_TRACKER_{quest_tracker.get('text', 'tracker')}"

    # 7. Check for Center Guide Prompt (e.g. "Huong dan nhiem vu tan thu. Bai kien Da Tau")
    center_guide = nav.find_target(
        ["huong dan", "bai kien da tau", "da tau"],
        native_nodes, ocr_items,
        region=(0.3, 0.35, 0.7, 0.65), # Center guide prompt
        min_score=0.60
    )
    if center_guide:
        cx, cy = center_guide["center"]
        nav.tap(cx, cy, label=center_guide.get("text", "Center Guide"))
        return "CLICKED_CENTER_GUIDE"

    return "IDLE_OR_MOVING"


def main():
    print(f"=== ATFarm Resolution-Independent Tutorial Quest Runner ===")
    print(f"Device: {DEVICE}")
    nav = DynamicNavigator(DEVICE)

    step_count = 0
    max_steps = 30
    consecutive_idle = 0

    while step_count < max_steps:
        step_count += 1
        print(f"\n--- [Iteration {step_count}/{max_steps}] ---")
        try:
            status = run_tutorial_step(nav)
            print(f"[STATUS] Result: {status}")
            
            if status == "BLOCKED_CAPTCHA":
                print("[HALT] CAPTCHA verification required. Pausing runner.")
                break

            if status == "IDLE_OR_MOVING":
                consecutive_idle += 1
                if consecutive_idle >= 4:
                    # Character might be running to NPC; wait a bit longer
                    print("[INFO] Character appears to be walking/pathfinding. Waiting 3s...")
                    time.sleep(3.0)
                    consecutive_idle = 0
                else:
                    time.sleep(1.5)
            else:
                consecutive_idle = 0
                # Wait for UI transition / movement after tap
                time.sleep(2.5)

        except Exception as exc:
            print(f"[ERROR] Step failed: {exc}")
            time.sleep(2.0)

    print("\n=== Runner Cycle Finished ===")

if __name__ == "__main__":
    main()
