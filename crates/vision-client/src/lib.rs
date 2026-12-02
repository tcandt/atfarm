use atfarm_contracts::{ObservationQuality, ServiceError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::sync::{Arc, Mutex};

pub const MAX_VISION_IPC_RESPONSE_BYTES: usize = 65_536;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropBox {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionHandshake {
    pub schema_version: u32,
    pub worker_version: String,
    pub status: String, // "ready" | "degraded"
    pub engine: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrCropRequest {
    pub request_id: String,
    pub frame_id: String,
    pub field: String,
    pub image_path: Option<String>,
    pub crop: Option<CropBox>,
    pub synthetic_text: Option<String>,
    pub synthetic_confidence: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrCropResponse {
    pub request_id: String,
    pub frame_id: String,
    pub field: String,
    pub raw_text: Option<String>,
    pub confidence: f64,
    pub quality: ObservationQuality,
    pub latency_ms: u64,
    pub error: Option<String>,
}

/// Validates IPC correlation between request and response and enforces payload size bounds (ATF-11-02).
pub fn validate_ipc_response(
    req: &OcrCropRequest,
    raw_json_len: usize,
    resp: &OcrCropResponse,
    correlation_id: &str,
) -> Result<(), ServiceError> {
    if raw_json_len > MAX_VISION_IPC_RESPONSE_BYTES {
        return Err(ServiceError::new(
            "VISION_IPC_OVERSIZED_RESPONSE",
            format!("Phản hồi từ vision worker vượt quá {MAX_VISION_IPC_RESPONSE_BYTES} bytes"),
            false,
            correlation_id,
        ));
    }
    if resp.request_id != req.request_id {
        return Err(ServiceError::new(
            "VISION_IPC_REQUEST_ID_MISMATCH",
            format!(
                "Sai lệch request_id từ vision worker (mong đợi {}, nhận {})",
                req.request_id, resp.request_id
            ),
            false,
            correlation_id,
        ));
    }
    if resp.frame_id != req.frame_id {
        return Err(ServiceError::new(
            "VISION_IPC_FRAME_ID_MISMATCH",
            format!(
                "Sai lệch frame_id từ vision worker (mong đợi {}, nhận {})",
                req.frame_id, resp.frame_id
            ),
            false,
            correlation_id,
        ));
    }
    Ok(())
}

/// Verifies local model SHA-256 against manifest hash before loading (ATF-11-05).
pub fn verify_model_integrity(
    model_bytes: &[u8],
    expected_sha256: &str,
    correlation_id: &str,
) -> Result<String, ServiceError> {
    if model_bytes.is_empty() {
        return Err(ServiceError::new(
            "VISION_MODEL_MISSING",
            "Tệp model OCR rỗng hoặc không tồn tại",
            false,
            correlation_id,
        ));
    }
    let mut hasher = Sha256::new();
    hasher.update(model_bytes);
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(ServiceError::new(
            "VISION_MODEL_HASH_MISMATCH",
            format!(
                "SHA-256 của model không khớp manifest (mong đợi {expected_sha256}, thực tế {actual})"
            ),
            false,
            correlation_id,
        ));
    }
    Ok(actual)
}

pub trait VisionWorkerClient: Send + Sync {
    fn is_spawned(&self) -> bool;
    fn handshake(&self, correlation_id: &str) -> Result<VisionHandshake, ServiceError>;
    fn ocr_crop(
        &self,
        req: &OcrCropRequest,
        correlation_id: &str,
    ) -> Result<OcrCropResponse, ServiceError>;
    fn shutdown(&self);
}

/// Supervised long-lived Python worker process with lazy spawn and bounded restart (ATF-11-01, ATF-11-04, ATF-24-01).
#[derive(Clone)]
pub struct SupervisedPythonVisionClient {
    inner: Arc<Mutex<PythonProcessState>>,
    python_bin: String,
    worker_script: String,
    max_restarts: u32,
}

struct PythonProcessState {
    child: Option<Child>,
    restart_count: u32,
    last_handshake: Option<VisionHandshake>,
}

impl SupervisedPythonVisionClient {
    pub fn new(
        python_bin: impl Into<String>,
        worker_script: impl Into<String>,
        max_restarts: u32,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(PythonProcessState {
                child: None,
                restart_count: 0,
                last_handshake: None,
            })),
            python_bin: python_bin.into(),
            worker_script: worker_script.into(),
            max_restarts,
        }
    }

    fn ensure_spawned_locked(
        &self,
        state: &mut PythonProcessState,
        correlation_id: &str,
    ) -> Result<VisionHandshake, ServiceError> {
        if let Some(ref mut child) = state.child {
            if let Ok(None) = child.try_wait() {
                if let Some(ref hs) = state.last_handshake {
                    return Ok(hs.clone());
                }
            } else {
                state.child = None;
                state.last_handshake = None;
                if state.restart_count >= self.max_restarts {
                    return Err(ServiceError::new(
                        "VISION_WORKER_RESTART_EXHAUSTED",
                        "Vision worker đã vượt quá giới hạn khởi động lại",
                        false,
                        correlation_id,
                    ));
                }
                state.restart_count += 1;
            }
        }

        if !Path::new(&self.worker_script).exists() {
            return Err(ServiceError::new(
                "VISION_WORKER_SCRIPT_MISSING",
                format!("Không tìm thấy script worker tại {}", self.worker_script),
                false,
                correlation_id,
            ));
        }

        let mut cmd = Command::new(&self.python_bin);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let mut child = cmd
            .arg(&self.worker_script)
            .arg("--ipc")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                ServiceError::new(
                    "VISION_WORKER_SPAWN_FAILED",
                    format!("Không thể khởi chạy Python vision worker: {e}"),
                    true,
                    correlation_id,
                )
            })?;

        let stdout = child.stdout.take().ok_or_else(|| {
            ServiceError::new(
                "VISION_WORKER_STDOUT_MISSING",
                "Không mở được stdout của vision worker",
                false,
                correlation_id,
            )
        })?;
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).map_err(|e| {
            ServiceError::new(
                "VISION_HANDSHAKE_READ_FAILED",
                format!("Không đọc được handshake từ vision worker: {e}"),
                true,
                correlation_id,
            )
        })?;
        child.stdout = Some(reader.into_inner());

        let handshake: VisionHandshake = serde_json::from_str(line.trim()).map_err(|e| {
            ServiceError::new(
                "VISION_HANDSHAKE_INVALID",
                format!("Handshake JSON không hợp lệ: {e}"),
                false,
                correlation_id,
            )
        })?;

        state.last_handshake = Some(handshake.clone());
        state.child = Some(child);
        Ok(handshake)
    }
}

impl VisionWorkerClient for SupervisedPythonVisionClient {
    fn is_spawned(&self) -> bool {
        self.inner.lock().unwrap().child.is_some()
    }

    fn handshake(&self, correlation_id: &str) -> Result<VisionHandshake, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        self.ensure_spawned_locked(&mut guard, correlation_id)
    }

    fn ocr_crop(
        &self,
        req: &OcrCropRequest,
        correlation_id: &str,
    ) -> Result<OcrCropResponse, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        let hs = self.ensure_spawned_locked(&mut guard, correlation_id)?;
        if hs.status != "ready" {
            return Err(ServiceError::new(
                "VISION_WORKER_DEGRADED",
                hs.reason
                    .unwrap_or_else(|| "Vision worker đang ở trạng thái degraded".to_string()),
                false,
                correlation_id,
            ));
        }

        let payload = serde_json::to_string(req).map_err(|e| {
            ServiceError::new("JSON_SERIALIZE_ERROR", e.to_string(), false, correlation_id)
        })?;

        let write_res = {
            let child = guard.child.as_mut().unwrap();
            if let Some(ref mut stdin) = child.stdin {
                writeln!(stdin, "{payload}").and_then(|_| stdin.flush())
            } else {
                Ok(())
            }
        };
        if let Err(e) = write_res {
            guard.child = None;
            return Err(ServiceError::new(
                "VISION_WORKER_WRITE_FAILED",
                format!("Vision worker đóng pipe khi gửi yêu cầu: {e}"),
                true,
                correlation_id,
            ));
        }

        let mut resp_line = String::new();
        let read_res = {
            let child = guard.child.as_mut().unwrap();
            let stdout = child.stdout.take().unwrap();
            let mut reader = BufReader::new(stdout);
            let res = reader.read_line(&mut resp_line);
            child.stdout = Some(reader.into_inner());
            res
        };
        let bytes_read = match read_res {
            Ok(n) => n,
            Err(e) => {
                guard.child = None;
                return Err(ServiceError::new(
                    "VISION_WORKER_CRASHED",
                    format!("Vision worker thoát đột ngột khi đang xử lý: {e}"),
                    true,
                    correlation_id,
                ));
            }
        };

        if bytes_read == 0 {
            guard.child = None;
            return Err(ServiceError::new(
                "VISION_WORKER_CRASHED",
                "Vision worker đóng kết nối (EOF) trong khi suy luận",
                true,
                correlation_id,
            ));
        }

        let resp: OcrCropResponse = serde_json::from_str(resp_line.trim()).map_err(|e| {
            ServiceError::new(
                "VISION_RESPONSE_PARSE_FAILED",
                format!("Phản hồi JSON từ vision worker không hợp lệ: {e}"),
                false,
                correlation_id,
            )
        })?;

        validate_ipc_response(req, resp_line.len(), &resp, correlation_id)?;
        Ok(resp)
    }

    fn shutdown(&self) {
        let mut guard = self.inner.lock().unwrap();
        if let Some(mut child) = guard.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        guard.last_handshake = None;
    }
}

/// Deterministic Fake Vision Worker Client for unit/integration tests (ATF-11-01..11-05, ATF-24-01).
#[derive(Clone, Default)]
pub struct FakeVisionWorkerClient {
    inner: Arc<Mutex<FakeVisionState>>,
}

struct FakeVisionState {
    spawned: bool,
    degraded_reason: Option<String>,
    simulate_crash_once: bool,
    simulate_unresponsive: bool,
    restart_count: u32,
    max_restarts: u32,
    canned_responses: HashMap<(String, String), (Option<String>, f64)>,
}

impl Default for FakeVisionState {
    fn default() -> Self {
        Self {
            spawned: false,
            degraded_reason: None,
            simulate_crash_once: false,
            simulate_unresponsive: false,
            restart_count: 0,
            max_restarts: 3,
            canned_responses: HashMap::new(),
        }
    }
}

impl FakeVisionWorkerClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_canned_ocr(&self, frame_id: &str, field: &str, text: Option<&str>, confidence: f64) {
        let mut guard = self.inner.lock().unwrap();
        guard.canned_responses.insert(
            (frame_id.to_string(), field.to_string()),
            (text.map(String::from), confidence),
        );
    }

    pub fn set_degraded(&self, reason: Option<&str>) {
        let mut guard = self.inner.lock().unwrap();
        guard.degraded_reason = reason.map(String::from);
    }

    pub fn set_simulate_crash_once(&self, crash: bool) {
        let mut guard = self.inner.lock().unwrap();
        guard.simulate_crash_once = crash;
    }

    pub fn set_simulate_unresponsive(&self, unresponsive: bool) {
        let mut guard = self.inner.lock().unwrap();
        guard.simulate_unresponsive = unresponsive;
    }

    pub fn restart_count(&self) -> u32 {
        self.inner.lock().unwrap().restart_count
    }
}

impl VisionWorkerClient for FakeVisionWorkerClient {
    fn is_spawned(&self) -> bool {
        self.inner.lock().unwrap().spawned
    }

    fn handshake(&self, _correlation_id: &str) -> Result<VisionHandshake, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        guard.spawned = true;
        if let Some(ref reason) = guard.degraded_reason {
            Ok(VisionHandshake {
                schema_version: 1,
                worker_version: "0.1.0".to_string(),
                status: "degraded".to_string(),
                engine: "fake-rapidocr".to_string(),
                reason: Some(reason.clone()),
            })
        } else {
            Ok(VisionHandshake {
                schema_version: 1,
                worker_version: "0.1.0".to_string(),
                status: "ready".to_string(),
                engine: "fake-rapidocr".to_string(),
                reason: None,
            })
        }
    }

    fn ocr_crop(
        &self,
        req: &OcrCropRequest,
        correlation_id: &str,
    ) -> Result<OcrCropResponse, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        guard.spawned = true;

        if guard.simulate_unresponsive {
            return Err(ServiceError::new(
                "VISION_WORKER_TIMEOUT",
                "Vision worker không phản hồi trong thời gian giới hạn",
                true,
                correlation_id,
            ));
        }

        if let Some(ref reason) = guard.degraded_reason {
            return Err(ServiceError::new(
                "VISION_WORKER_DEGRADED",
                reason.clone(),
                false,
                correlation_id,
            ));
        }

        if guard.simulate_crash_once {
            guard.simulate_crash_once = false;
            guard.spawned = false;
            if guard.restart_count >= guard.max_restarts {
                return Err(ServiceError::new(
                    "VISION_WORKER_RESTART_EXHAUSTED",
                    "Vision worker vượt giới hạn khởi động lại",
                    false,
                    correlation_id,
                ));
            }
            guard.restart_count += 1;
            return Err(ServiceError::new(
                "VISION_WORKER_CRASHED",
                "Vision worker thoát đột ngột trong khi suy luận",
                true,
                correlation_id,
            ));
        }

        let (raw_text, confidence) = if let Some(ref syn) = req.synthetic_text {
            (
                Some(syn.clone()),
                req.synthetic_confidence.unwrap_or(0.98),
            )
        } else if let Some((txt, conf)) = guard
            .canned_responses
            .get(&(req.frame_id.clone(), req.field.clone()))
        {
            (txt.clone(), *conf)
        } else {
            (None, 0.0)
        };

        let quality = if raw_text.is_some() && confidence >= 0.85 {
            ObservationQuality::Verified
        } else if raw_text.is_some() && confidence >= 0.50 {
            ObservationQuality::Uncertain
        } else {
            ObservationQuality::Unknown
        };

        let resp = OcrCropResponse {
            request_id: req.request_id.clone(),
            frame_id: req.frame_id.clone(),
            field: req.field.clone(),
            raw_text,
            confidence,
            quality,
            latency_ms: 12,
            error: None,
        };
        validate_ipc_response(req, 128, &resp, correlation_id)?;
        Ok(resp)
    }

    fn shutdown(&self) {
        let mut guard = self.inner.lock().unwrap();
        guard.spawned = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lazy_startup_and_crash_recovery_atf_11_01_to_11_05_atf_24_01() {
        let client = FakeVisionWorkerClient::new();
        assert!(!client.is_spawned(), "Worker must be lazy-loaded (ATF-24-01)");

        // Degraded state when dependency missing (ATF-11-01-T02)
        client.set_degraded(Some("Missing rapidocr_onnxruntime"));
        let req = OcrCropRequest {
            request_id: "req-1".to_string(),
            frame_id: "frm-1".to_string(),
            field: "level".to_string(),
            image_path: None,
            crop: None,
            synthetic_text: Some("Lv.10".to_string()),
            synthetic_confidence: Some(0.99),
        };
        assert_eq!(
            client.ocr_crop(&req, "c1").unwrap_err().code,
            "VISION_WORKER_DEGRADED"
        );

        // Recover after installing dependency (ATF-11-01-T03)
        client.set_degraded(None);
        client.set_simulate_crash_once(true);
        assert_eq!(
            client.ocr_crop(&req, "c2").unwrap_err().code,
            "VISION_WORKER_CRASHED"
        );
        assert_eq!(client.restart_count(), 1);

        // Subsequent request succeeds after restart (ATF-11-04-T03)
        let resp = client.ocr_crop(&req, "c3").unwrap();
        assert_eq!(resp.raw_text.as_deref(), Some("Lv.10"));
        assert_eq!(resp.quality, ObservationQuality::Verified);

        // Wrong correlation rejected (ATF-11-02-T02)
        let mut bad_resp = resp.clone();
        bad_resp.frame_id = "frm-wrong".to_string();
        assert_eq!(
            validate_ipc_response(&req, 120, &bad_resp, "c4")
                .unwrap_err()
                .code,
            "VISION_IPC_FRAME_ID_MISMATCH"
        );

        // Model integrity check (ATF-11-05)
        let model_bytes = b"ONNX_MODEL_WEIGHTS";
        let mut hasher = Sha256::new();
        hasher.update(model_bytes);
        let expected_hash = hex::encode(hasher.finalize());
        assert!(verify_model_integrity(model_bytes, &expected_hash, "c5").is_ok());
        assert_eq!(
            verify_model_integrity(model_bytes, "0000", "c6")
                .unwrap_err()
                .code,
            "VISION_MODEL_HASH_MISMATCH"
        );
    }
}
