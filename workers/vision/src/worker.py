#!/usr/bin/env python3
"""
ATFarm Vision Worker (Local IPC over stdin/stdout JSON lines).
Strictly matches crates/vision-client contracts (ATF-11-01..ATF-11-05):
- Long-lived process (never spawns a new Python process per image).
- Emits VisionHandshake on startup.
- Preserves requestId and frameId correlation.
- Uses RapidOCR (onnxruntime) when available; reports degraded status if missing.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import time
from pathlib import Path
from typing import Any

WORKER_VERSION = "0.1.0"
MIN_VERIFIED_CONFIDENCE = 0.85
MIN_UNCERTAIN_CONFIDENCE = 0.50


class VisionEngine:
    def __init__(self) -> None:
        self.engine = None
        self.status = "ready"
        self.engine_name = "rapidocr-onnxruntime"
        self.reason: str | None = None
        try:
            from PIL import Image  # noqa: F401
            from rapidocr_onnxruntime import RapidOCR

            self.engine = RapidOCR()
        except Exception as exc:
            self.status = "degraded"
            self.reason = f"Missing vision dependency: {exc}"

    def handshake_dict(self) -> dict[str, Any]:
        return {
            "schemaVersion": 1,
            "workerVersion": WORKER_VERSION,
            "status": self.status,
            "engine": self.engine_name,
            "reason": self.reason,
        }

    def verify_model_hash(self, model_path: str, expected_sha256: str) -> bool:
        p = Path(model_path)
        if not p.is_file():
            return False
        digest = hashlib.sha256(p.read_bytes()).hexdigest()
        return digest.lower() == expected_sha256.lower()

    def process_ocr_request(self, req: dict[str, Any]) -> dict[str, Any]:
        t0 = time.perf_counter()
        request_id = str(req.get("requestId", ""))
        frame_id = str(req.get("frameId", ""))
        field = str(req.get("field", "unknown"))

        if self.status != "ready" and not req.get("syntheticText"):
            return {
                "requestId": request_id,
                "frameId": frame_id,
                "field": field,
                "rawText": None,
                "confidence": 0.0,
                "quality": "unknown",
                "latencyMs": int((time.perf_counter() - t0) * 1000),
                "error": self.reason or "Vision worker degraded",
            }

        # Deterministic fixture injection for unit/offline testing
        if req.get("syntheticText") is not None:
            raw_text = str(req["syntheticText"]).strip()
            conf = float(req.get("syntheticConfidence", 0.98))
            qual = self._classify_quality(raw_text, conf)
            return {
                "requestId": request_id,
                "frameId": frame_id,
                "field": field,
                "rawText": raw_text if raw_text else None,
                "confidence": conf,
                "quality": qual,
                "latencyMs": max(1, int((time.perf_counter() - t0) * 1000)),
                "error": None,
            }

        image_path = req.get("imagePath")
        if not image_path or not os.path.isfile(image_path):
            return {
                "requestId": request_id,
                "frameId": frame_id,
                "field": field,
                "rawText": None,
                "confidence": 0.0,
                "quality": "unknown",
                "latencyMs": int((time.perf_counter() - t0) * 1000),
                "error": "IMAGE_FILE_MISSING",
            }

        try:
            from PIL import Image
            import numpy as np

            with Image.open(image_path) as im:
                rgb = im.convert("RGB")
                crop_spec = req.get("crop")
                if isinstance(crop_spec, dict):
                    x = int(crop_spec.get("x", 0))
                    y = int(crop_spec.get("y", 0))
                    w = int(crop_spec.get("width", rgb.width))
                    h = int(crop_spec.get("height", rgb.height))
                    if w < 4 or h < 4:
                        return {
                            "requestId": request_id,
                            "frameId": frame_id,
                            "field": field,
                            "rawText": None,
                            "confidence": 0.0,
                            "quality": "unknown",
                            "latencyMs": int((time.perf_counter() - t0) * 1000),
                            "error": "TINY_CROP_REJECTED",
                        }
                    rgb = rgb.crop((x, y, min(rgb.width, x + w), min(rgb.height, y + h)))
                arr = np.array(rgb)

            result, _ = self.engine(arr)
            if not result:
                return {
                    "requestId": request_id,
                    "frameId": frame_id,
                    "field": field,
                    "rawText": None,
                    "confidence": 0.0,
                    "quality": "unknown",
                    "latencyMs": int((time.perf_counter() - t0) * 1000),
                    "error": None,
                }

            texts = [str(item[1]).strip() for item in result if str(item[1]).strip()]
            scores = [float(item[2]) for item in result]
            joined = " ".join(texts)
            avg_conf = sum(scores) / len(scores) if scores else 0.0
            qual = self._classify_quality(joined, avg_conf)
            return {
                "requestId": request_id,
                "frameId": frame_id,
                "field": field,
                "rawText": joined if joined else None,
                "confidence": round(avg_conf, 4),
                "quality": qual,
                "latencyMs": max(1, int((time.perf_counter() - t0) * 1000)),
                "error": None,
            }
        except Exception as exc:
            return {
                "requestId": request_id,
                "frameId": frame_id,
                "field": field,
                "rawText": None,
                "confidence": 0.0,
                "quality": "unknown",
                "latencyMs": int((time.perf_counter() - t0) * 1000),
                "error": str(exc),
            }

    @staticmethod
    def _classify_quality(raw_text: str | None, confidence: float) -> str:
        if not raw_text:
            return "unknown"
        if confidence >= MIN_VERIFIED_CONFIDENCE:
            return "verified"
        if confidence >= MIN_UNCERTAIN_CONFIDENCE:
            return "uncertain"
        return "unknown"


def run_ipc_loop() -> int:
    engine = VisionEngine()
    sys.stdout.write(json.dumps(engine.handshake_dict(), ensure_ascii=False) + "\n")
    sys.stdout.flush()

    for line in sys.stdin:
        raw = line.strip()
        if not raw:
            continue
        try:
            req = json.loads(raw)
        except json.JSONDecodeError as exc:
            err_resp = {
                "requestId": "",
                "frameId": "",
                "field": "unknown",
                "rawText": None,
                "confidence": 0.0,
                "quality": "unknown",
                "latencyMs": 0,
                "error": f"INVALID_JSON: {exc}",
            }
            sys.stdout.write(json.dumps(err_resp, ensure_ascii=False) + "\n")
            sys.stdout.flush()
            continue

        if req.get("command") == "shutdown":
            break

        resp = engine.process_ocr_request(req)
        sys.stdout.write(json.dumps(resp, ensure_ascii=False) + "\n")
        sys.stdout.flush()

    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="ATFarm Vision IPC Worker")
    parser.add_argument("--ipc", action="store_true", help="Run stdio JSON-lines IPC loop")
    parser.add_argument("--handshake-only", action="store_true", help="Print handshake JSON and exit")
    args = parser.parse_args()

    if args.handshake_only:
        engine = VisionEngine()
        print(json.dumps(engine.handshake_dict(), ensure_ascii=False))
        return 0

    return run_ipc_loop()


if __name__ == "__main__":
    raise SystemExit(main())
