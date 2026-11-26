import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
from worker import VisionEngine  # noqa: E402


class TestVisionWorker(unittest.TestCase):
    def test_handshake_and_synthetic_correlation_atf_11_01_to_11_03(self) -> None:
        eng = VisionEngine()
        hs = eng.handshake_dict()
        self.assertEqual(hs["schemaVersion"], 1)
        self.assertIn(hs["status"], ("ready", "degraded"))

        req = {
            "requestId": "req-101",
            "frameId": "frm-909",
            "field": "level",
            "syntheticText": "Lv.10",
            "syntheticConfidence": 0.96,
        }
        resp = eng.process_ocr_request(req)
        self.assertEqual(resp["requestId"], "req-101")
        self.assertEqual(resp["frameId"], "frm-909")
        self.assertEqual(resp["rawText"], "Lv.10")
        self.assertEqual(resp["quality"], "verified")

    def test_low_confidence_and_missing_image_fail_closed_atf_11_03(self) -> None:
        eng = VisionEngine()
        resp_low = eng.process_ocr_request(
            {
                "requestId": "req-102",
                "frameId": "frm-910",
                "field": "gold",
                "syntheticText": "128650",
                "syntheticConfidence": 0.30,
            }
        )
        self.assertEqual(resp_low["quality"], "unknown")

        resp_missing = eng.process_ocr_request(
            {
                "requestId": "req-103",
                "frameId": "frm-911",
                "field": "level",
                "imagePath": "non_existent_frame.png",
            }
        )
        self.assertEqual(resp_missing["quality"], "unknown")
        self.assertEqual(resp_missing["error"], "IMAGE_FILE_MISSING")

    def test_model_hash_verification_atf_11_05(self) -> None:
        eng = VisionEngine()
        with tempfile.TemporaryDirectory() as tmp:
            model_file = Path(tmp) / "dummy.onnx"
            model_file.write_bytes(b"ONNX_WEIGHTS_V1")
            digest = hashlib.sha256(b"ONNX_WEIGHTS_V1").hexdigest()
            self.assertTrue(eng.verify_model_hash(str(model_file), digest))
            self.assertFalse(eng.verify_model_hash(str(model_file), "0000" * 16))


if __name__ == "__main__":
    unittest.main()
