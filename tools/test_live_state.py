import os
import subprocess
from rapidocr_onnxruntime import RapidOCR

DEVICE = "192.168.1.168:5555"
SCREEN_PATH = "tools/current_screen.png"

def capture():
    os.makedirs("tools", exist_ok=True)
    res = subprocess.run(["adb", "-s", DEVICE, "exec-out", "screencap", "-p"], capture_output=True)
    if res.returncode != 0:
        raise RuntimeError(f"ADB screencap failed: {res.stderr.decode('utf-8', errors='ignore')}")
    with open(SCREEN_PATH, "wb") as f:
        f.write(res.stdout)
    print(f"Captured screen to {SCREEN_PATH}, size: {os.path.getsize(SCREEN_PATH)} bytes")

def analyze():
    engine = RapidOCR()
    results, elapse = engine(SCREEN_PATH)
    if not results:
        print("No text detected!")
        return
    print(f"Detected {len(results)} text regions (OCR elapsed: {elapse}):")
    for idx, (box, text, score) in enumerate(results):
        xs = [pt[0] for pt in box]
        ys = [pt[1] for pt in box]
        cx = int(sum(xs) / len(xs))
        cy = int(sum(ys) / len(ys))
        print(f"[{idx:2d}] score={float(score):.2f} center=({cx:4d}, {cy:4d}) text='{text}'")

if __name__ == "__main__":
    capture()
    analyze()
