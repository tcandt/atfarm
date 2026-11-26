use atfarm_contracts::ServiceError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedFrame {
    pub frame_id: String,
    pub sha256: String,
    pub device_id: String,
    pub session_generation: u64,
    pub monotonic_capture_ms: u64,
    pub captured_at: String,
    pub width: u32,
    pub height: u32,
    pub rotation: u32,
    pub is_landscape: bool,
    pub byte_len: usize,
    pub relative_evidence_path: Option<String>,
}

/// Decodes and validates a PNG buffer, extracting dimensions and SHA-256 frame_id (ATF-10-01).
pub fn decode_and_verify_png(
    bytes: &[u8],
    device_id: &str,
    session_generation: u64,
    monotonic_capture_ms: u64,
    rotation: u32,
    correlation_id: &str,
) -> Result<CapturedFrame, ServiceError> {
    if bytes.len() < 33 || &bytes[0..8] != PNG_SIGNATURE {
        return Err(ServiceError::new(
            "INVALID_PNG_HEADER",
            "Dữ liệu ảnh chụp không có chữ ký PNG hợp lệ",
            true,
            correlation_id,
        ));
    }

    // IHDR chunk starts at byte 8: 4-byte length (13), 4-byte type "IHDR", 4-byte width, 4-byte height
    let ihdr_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if ihdr_len != 13 || &bytes[12..16] != b"IHDR" {
        return Err(ServiceError::new(
            "INVALID_PNG_IHDR",
            "Chunk IHDR của PNG bị hỏng",
            true,
            correlation_id,
        ));
    }

    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(ServiceError::new(
            "INVALID_PNG_DIMENSIONS",
            format!("Kích thước PNG không hợp lệ: {width}x{height}"),
            false,
            correlation_id,
        ));
    }

    // Check for IEND chunk near the end of the buffer to detect truncated PNGs (ATF-10-01-T02)
    let tail_start = bytes.len().saturating_sub(16);
    if !bytes[tail_start..].windows(4).any(|w| w == b"IEND") {
        return Err(ServiceError::new(
            "TRUNCATED_PNG_STREAM",
            "Dữ liệu PNG bị cắt cụt (thiếu chunk IEND)",
            true,
            correlation_id,
        ));
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256 = hex::encode(hasher.finalize());
    let frame_id = format!("frm_{}", &sha256[0..16]);

    Ok(CapturedFrame {
        frame_id,
        sha256,
        device_id: device_id.to_string(),
        session_generation,
        monotonic_capture_ms,
        captured_at: chrono::Utc::now().to_rfc3339(),
        width,
        height,
        rotation,
        is_landscape: width >= height,
        byte_len: bytes.len(),
        relative_evidence_path: None,
    })
}

/// Verifies frame freshness against active session generation and max age window (ATF-10-02, E2E-006).
pub fn ensure_frame_fresh(
    frame: &CapturedFrame,
    active_generation: u64,
    now_monotonic_ms: u64,
    max_age_ms: u64,
    correlation_id: &str,
) -> Result<(), ServiceError> {
    if frame.session_generation != active_generation {
        return Err(ServiceError::new(
            "STALE_FRAME_GENERATION",
            format!(
                "Frame thuộc session generation cũ ({} != {active_generation})",
                frame.session_generation
            ),
            true,
            correlation_id,
        ));
    }
    if now_monotonic_ms.saturating_sub(frame.monotonic_capture_ms) > max_age_ms {
        return Err(ServiceError::new(
            "STALE_FRAME_EXPIRED",
            "Frame đã quá thời hạn tươi cho phép",
            true,
            correlation_id,
        ));
    }
    Ok(())
}

/// Manages bounded capture queue, geometry cache invalidation on orientation change, and storage quota (ATF-10-03..10-05).
#[derive(Clone)]
pub struct CapturePipeline {
    inner: Arc<Mutex<CapturePipelineState>>,
    evidence_root: PathBuf,
}

struct CapturePipelineState {
    pub max_in_flight: usize,
    pub current_in_flight: usize,
    pub quota_bytes: u64,
    pub used_bytes: u64,
    pub last_geometry: Option<(u32, u32, u32)>, // (width, height, rotation)
    pub geometry_epoch: u64,
}

impl CapturePipeline {
    pub fn new(
        evidence_root: impl Into<PathBuf>,
        max_in_flight: usize,
        quota_bytes: u64,
    ) -> Self {
        Self {
            inner: Arc::new(Mutex::new(CapturePipelineState {
                max_in_flight: max_in_flight.max(1),
                current_in_flight: 0,
                quota_bytes,
                used_bytes: 0,
                last_geometry: None,
                geometry_epoch: 0,
            })),
            evidence_root: evidence_root.into(),
        }
    }

    pub fn try_acquire_slot(&self, correlation_id: &str) -> Result<(), ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        if guard.current_in_flight >= guard.max_in_flight {
            return Err(ServiceError::new(
                "CAPTURE_BACKPRESSURE_BUSY",
                "Hàng đợi chụp màn hình đã đầy, từ chối yêu cầu trùng lặp",
                true,
                correlation_id,
            ));
        }
        guard.current_in_flight += 1;
        Ok(())
    }

    pub fn release_slot(&self) {
        let mut guard = self.inner.lock().unwrap();
        guard.current_in_flight = guard.current_in_flight.saturating_sub(1);
    }

    /// Updates orientation/geometry and bumps `geometry_epoch` when rotation or resolution changes (ATF-10-03).
    pub fn observe_geometry(&self, frame: &CapturedFrame) -> (u64, bool) {
        let mut guard = self.inner.lock().unwrap();
        let current = (frame.width, frame.height, frame.rotation);
        let changed = guard.last_geometry != Some(current);
        if changed {
            guard.last_geometry = Some(current);
            guard.geometry_epoch += 1;
        }
        (guard.geometry_epoch, changed)
    }

    /// Persists digest-addressed evidence atomically if within quota (ATF-10-05).
    pub fn persist_frame_evidence(
        &self,
        frame: &mut CapturedFrame,
        png_bytes: &[u8],
        correlation_id: &str,
    ) -> Result<String, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        let needed = png_bytes.len() as u64;
        if guard.used_bytes + needed > guard.quota_bytes {
            return Err(ServiceError::new(
                "EVIDENCE_QUOTA_EXCEEDED",
                format!(
                    "Đã vượt hạn mức lưu trữ ảnh evidence ({} / {} bytes)",
                    guard.used_bytes + needed,
                    guard.quota_bytes
                ),
                false,
                correlation_id,
            ));
        }

        let frames_dir = self.evidence_root.join("frames");
        fs::create_dir_all(&frames_dir).map_err(|e| {
            ServiceError::new("EVIDENCE_DIR_ERROR", e.to_string(), false, correlation_id)
        })?;

        let rel_path = format!("frames/{}.png", frame.sha256);
        let full_path = self.evidence_root.join(&rel_path);
        let tmp_path = full_path.with_extension("png.tmp");
        fs::write(&tmp_path, png_bytes).map_err(|e| {
            ServiceError::new("EVIDENCE_WRITE_ERROR", e.to_string(), false, correlation_id)
        })?;
        fs::rename(&tmp_path, &full_path).map_err(|e| {
            ServiceError::new("EVIDENCE_RENAME_ERROR", e.to_string(), false, correlation_id)
        })?;

        guard.used_bytes += needed;
        frame.relative_evidence_path = Some(rel_path.clone());
        Ok(rel_path)
    }

    pub fn free_used_bytes(&self, bytes: u64) {
        let mut guard = self.inner.lock().unwrap();
        guard.used_bytes = guard.used_bytes.saturating_sub(bytes);
    }

    pub fn evidence_root(&self) -> &Path {
        &self.evidence_root
    }
}

/// Builds a minimal valid 960x540 (or custom WxH) PNG in memory for deterministic tests.
pub fn make_minimal_valid_png(width: u32, height: u32) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(PNG_SIGNATURE);
    // IHDR length = 13
    buf.extend_from_slice(&13u32.to_be_bytes());
    buf.extend_from_slice(b"IHDR");
    buf.extend_from_slice(&width.to_be_bytes());
    buf.extend_from_slice(&height.to_be_bytes());
    buf.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    buf.extend_from_slice(&0u32.to_be_bytes()); // dummy CRC
    // IEND
    buf.extend_from_slice(&0u32.to_be_bytes());
    buf.extend_from_slice(b"IEND");
    buf.extend_from_slice(&0u32.to_be_bytes());
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_decode_and_freshness_and_quota_atf_10_01_to_10_05() {
        let png = make_minimal_valid_png(960, 540);
        let mut frame =
            decode_and_verify_png(&png, "dev-s7", 2, 1000, 1, "corr-1").unwrap();
        assert_eq!(frame.width, 960);
        assert_eq!(frame.height, 540);
        assert!(frame.is_landscape);

        // Truncated PNG rejected (ATF-10-01-T02)
        let truncated = &png[0..30];
        assert_eq!(
            decode_and_verify_png(truncated, "dev-s7", 2, 1000, 1, "corr-2")
                .unwrap_err()
                .code,
            "INVALID_PNG_HEADER"
        );
        let without_iend = &png[0..png.len() - 8];
        assert_eq!(
            decode_and_verify_png(without_iend, "dev-s7", 2, 1000, 1, "corr-3")
                .unwrap_err()
                .code,
            "TRUNCATED_PNG_STREAM"
        );

        // Freshness check (ATF-10-02)
        assert!(ensure_frame_fresh(&frame, 2, 2500, 5000, "corr-4").is_ok());
        assert_eq!(
            ensure_frame_fresh(&frame, 3, 2500, 5000, "corr-5")
                .unwrap_err()
                .code,
            "STALE_FRAME_GENERATION"
        );
        assert_eq!(
            ensure_frame_fresh(&frame, 2, 9000, 5000, "corr-6")
                .unwrap_err()
                .code,
            "STALE_FRAME_EXPIRED"
        );

        // Backpressure and quota (ATF-10-04, ATF-10-05)
        let tmp = TempDir::new().unwrap();
        let pipeline = CapturePipeline::new(tmp.path(), 1, 80);
        pipeline.try_acquire_slot("corr-7").unwrap();
        assert_eq!(
            pipeline.try_acquire_slot("corr-8").unwrap_err().code,
            "CAPTURE_BACKPRESSURE_BUSY"
        );
        pipeline.release_slot();

        let rel = pipeline
            .persist_frame_evidence(&mut frame, &png, "corr-9")
            .unwrap();
        assert!(tmp.path().join(rel).exists());

        // Quota exceeded on second write
        assert_eq!(
            pipeline
                .persist_frame_evidence(&mut frame, &png, "corr-10")
                .unwrap_err()
                .code,
            "EVIDENCE_QUOTA_EXCEEDED"
        );
        pipeline.free_used_bytes(png.len() as u64);
        assert!(pipeline
            .persist_frame_evidence(&mut frame, &png, "corr-11")
            .is_ok());
    }
}
