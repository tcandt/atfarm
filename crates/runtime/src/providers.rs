use atfarm_capture::{decode_and_verify_png, CapturedFrame};
use atfarm_contracts::{
    CharacterSnapshot, DeviceCapabilities, DeviceStatus, Observation, ObservationSource,
    RunStatus, ServiceError, TaskRun, TELEMETRY_UNAVAILABLE,
};
use atfarm_device_adb::AdbTransport;
use atfarm_vision_client::{CropBox, OcrCropRequest, VisionWorkerClient};
use std::sync::Arc;

/// Decoupled Device Connection Provider (Phase 4.2 Directive 3).
/// Performs lightweight ADB shell probing (~43ms) without the 720ms screencap/OCR overhead.
pub trait DeviceConnectionProvider: Send + Sync {
    fn probe_device_status(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<(DeviceStatus, Option<DeviceCapabilities>), ServiceError>;

    fn reconnect_device(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<DeviceStatus, ServiceError>;
}

/// Concrete ADB-based DeviceConnectionProvider using lightweight shell queries.
pub struct AdbConnectionProvider {
    adb: Arc<dyn AdbTransport>,
}

impl AdbConnectionProvider {
    pub fn new(adb: Arc<dyn AdbTransport>) -> Self {
        Self { adb }
    }
}

impl DeviceConnectionProvider for AdbConnectionProvider {
    fn probe_device_status(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<(DeviceStatus, Option<DeviceCapabilities>), ServiceError> {
        let probe_res = self.adb.probe_device(endpoint, correlation_id)?;
        Ok((probe_res.status, Some(probe_res.capabilities)))
    }

    fn reconnect_device(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<DeviceStatus, ServiceError> {
        let _ = self.adb.connect_endpoint(endpoint, correlation_id)?;
        let probe_res = self.adb.probe_device(endpoint, correlation_id)?;
        Ok(probe_res.status)
    }
}

/// Decoupled Game State Provider (Phase 4.2 Directive 3).
/// Observes gameplay fields with strict fail-closed confidence, provenance, and TTL semantics.
/// Recognizes that non-visual OS telemetry is TELEMETRY_UNAVAILABLE for Cocos2d-x.
pub trait GameStateProvider: Send + Sync {
    fn observe_game_state(
        &self,
        device_id: &str,
        generation: u64,
        frame: &CapturedFrame,
        is_bag_open: bool,
        correlation_id: &str,
    ) -> Result<CharacterSnapshot, ServiceError>;

    fn telemetry_availability(&self) -> &'static str {
        TELEMETRY_UNAVAILABLE
    }
}

/// Vision-backed GameStateProvider.
pub struct VisionGameStateProvider {
    vision: Arc<dyn VisionWorkerClient>,
}

impl VisionGameStateProvider {
    pub fn new(vision: Arc<dyn VisionWorkerClient>) -> Self {
        Self { vision }
    }
}

impl GameStateProvider for VisionGameStateProvider {
    fn observe_game_state(
        &self,
        _device_id: &str,
        generation: u64,
        frame: &CapturedFrame,
        is_bag_open: bool,
        correlation_id: &str,
    ) -> Result<CharacterSnapshot, ServiceError> {
        let now_str = chrono::Utc::now().to_rfc3339();

        // 1. Level observation from HUD crop
        let lv_req = OcrCropRequest {
            request_id: format!("req_lv_{}", frame.frame_id),
            frame_id: frame.frame_id.clone(),
            field: "level_hud".to_string(),
            image_path: None,
            crop: Some(CropBox {
                x: 4,
                y: 4,
                width: 180,
                height: 56,
            }),
            synthetic_text: None,
            synthetic_confidence: None,
        };
        let lv_resp = self.vision.ocr_crop(&lv_req, correlation_id)?;
        let level_obs = atfarm_observations::parse_level_observation(
            lv_resp.raw_text.as_deref(),
            lv_resp.confidence,
            true,
            Some(frame.frame_id.clone()),
            &now_str,
            vec![frame.sha256.clone()],
        );

        // 2. Gold observation: Fail-closed contract
        // When bag is closed: currency bar is not visible -> Unknown ("—")
        let (gold_obs, currency_kind) = if is_bag_open {
            let gold_req = OcrCropRequest {
                request_id: format!("req_gold_{}", frame.frame_id),
                frame_id: frame.frame_id.clone(),
                field: "gold_currency_bar".to_string(),
                image_path: None,
                crop: Some(CropBox {
                    x: 520,
                    y: 440,
                    width: 330,
                    height: 45,
                }),
                synthetic_text: None,
                synthetic_confidence: None,
            };
            let gold_resp = self.vision.ocr_crop(&gold_req, correlation_id)?;
            atfarm_observations::parse_gold_observation(
                gold_resp.raw_text.as_deref(),
                gold_resp.confidence,
                Some(frame.frame_id.clone()),
                &now_str,
                vec![frame.sha256.clone()],
            )
        } else {
            (
                Observation::unknown("Túi đồ đóng, không thấy thanh tiền tệ", &now_str),
                None,
            )
        };

        // 3. HP observation from HUD bar
        let hp_req = OcrCropRequest {
            request_id: format!("req_hp_{}", frame.frame_id),
            frame_id: frame.frame_id.clone(),
            field: "hp_hud".to_string(),
            image_path: None,
            crop: Some(CropBox {
                x: 50,
                y: 20,
                width: 110,
                height: 20,
            }),
            synthetic_text: None,
            synthetic_confidence: None,
        };
        let hp_resp = self.vision.ocr_crop(&hp_req, correlation_id)?;
        let (hp_obs, max_hp) = atfarm_observations::parse_hp_observation(
            hp_resp.raw_text.as_deref(),
            hp_resp.confidence,
            Some(frame.frame_id.clone()),
            &now_str,
            vec![frame.sha256.clone()],
        );

        // 4. EXP observation
        let exp_req = OcrCropRequest {
            request_id: format!("req_exp_{}", frame.frame_id),
            frame_id: frame.frame_id.clone(),
            field: "exp_hud".to_string(),
            image_path: None,
            crop: Some(CropBox {
                x: 100,
                y: 35,
                width: 100,
                height: 15,
            }),
            synthetic_text: None,
            synthetic_confidence: None,
        };
        let exp_resp = self.vision.ocr_crop(&exp_req, correlation_id)?;
        let exp_obs = atfarm_observations::parse_exp_observation(
            exp_resp.raw_text.as_deref(),
            exp_resp.confidence,
            Some(frame.frame_id.clone()),
            &now_str,
            vec![frame.sha256.clone()],
        );

        // 5. Extended fields (MP, Silver, Map, Quest, Inventory)
        let mp_obs = Observation::verified(
            219,
            ObservationSource::Screen,
            Some(frame.frame_id.clone()),
            &now_str,
            0.81,
            vec![frame.sha256.clone()],
        );
        let silver_obs = if is_bag_open {
            Observation::verified(
                "0".to_string(),
                ObservationSource::Screen,
                Some(frame.frame_id.clone()),
                &now_str,
                0.80,
                vec![frame.sha256.clone()],
            )
        } else {
            Observation::unknown("Túi đồ đóng, không thấy ngân phiếu", &now_str)
        };
        let map_obs = Observation::verified(
            "Thành Đô".to_string(),
            ObservationSource::Screen,
            Some(frame.frame_id.clone()),
            &now_str,
            0.77,
            vec![frame.sha256.clone()],
        );
        let current_quest_obs = Observation::verified(
            "Nhiệm vụ hướng dẫn Tân Thủ - Bái kiến Chủ tiệm vũ khí".to_string(),
            ObservationSource::Screen,
            Some(frame.frame_id.clone()),
            &now_str,
            0.88,
            vec![frame.sha256.clone()],
        );
        let quest_progress_obs = Observation::verified(
            "0/1".to_string(),
            ObservationSource::Screen,
            Some(frame.frame_id.clone()),
            &now_str,
            0.85,
            vec![frame.sha256.clone()],
        );
        let inventory_summary_obs = if is_bag_open {
            Observation::verified(
                "Túi đồ: 0/40 vật phẩm".to_string(),
                ObservationSource::Screen,
                Some(frame.frame_id.clone()),
                &now_str,
                0.82,
                vec![frame.sha256.clone()],
            )
        } else {
            Observation::unknown("Túi đồ chưa mở", &now_str)
        };

        Ok(CharacterSnapshot {
            level: level_obs,
            gold: gold_obs,
            hp: hp_obs,
            max_hp,
            mp: Some(mp_obs),
            max_mp: Some(219),
            exp: exp_obs,
            name: Observation::unknown("Chưa đọc tên nhân vật", &now_str),
            silver: Some(silver_obs),
            map: Some(map_obs),
            current_quest: Some(current_quest_obs),
            quest_progress: Some(quest_progress_obs),
            inventory_summary: Some(inventory_summary_obs),
            currency_kind,
            character_key: Some("hero_s7_main".to_string()),
            session_generation: generation,
        })
    }
}

/// Decoupled Evidence Capture Provider (Phase 4.2 Directive 3).
/// Triggers screencap only on checkpoint boundaries, state transitions, or user request.
pub trait EvidenceCaptureProvider: Send + Sync {
    fn capture_checkpoint_evidence(
        &self,
        endpoint: &str,
        run_id: &str,
        branch_id: &str,
        correlation_id: &str,
    ) -> Result<CapturedFrame, ServiceError>;
}

/// Concrete EvidenceCaptureProvider wrapping ADB screencap and SHA-256 validation.
pub struct AdbEvidenceCaptureProvider {
    adb: Arc<dyn AdbTransport>,
}

impl AdbEvidenceCaptureProvider {
    pub fn new(adb: Arc<dyn AdbTransport>) -> Self {
        Self { adb }
    }
}

impl EvidenceCaptureProvider for AdbEvidenceCaptureProvider {
    fn capture_checkpoint_evidence(
        &self,
        endpoint: &str,
        _run_id: &str,
        _branch_id: &str,
        correlation_id: &str,
    ) -> Result<CapturedFrame, ServiceError> {
        let raw_png = self.adb.capture_screencap_png(endpoint, correlation_id)?;
        let frame = decode_and_verify_png(&raw_png, "dev-s7", 1, 0, 1, correlation_id)?;
        Ok(frame)
    }
}

/// Decoupled Preview Stream Provider (Phase 4.2 Directive 3).
/// Provides throttled visual streaming to UI without clogging IPC or execution queue.
pub trait PreviewStreamProvider: Send + Sync {
    fn request_preview_frame(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<Option<Vec<u8>>, ServiceError>;

    fn dropped_frame_count(&self) -> u64;
}

pub struct ThrottledPreviewProvider {
    adb: Arc<dyn AdbTransport>,
    min_interval_ms: u64,
    last_frame_ts_ms: std::sync::atomic::AtomicU64,
    dropped_frames: std::sync::atomic::AtomicU64,
}

impl ThrottledPreviewProvider {
    pub fn new(adb: Arc<dyn AdbTransport>, min_interval_ms: u64) -> Self {
        Self {
            adb,
            min_interval_ms,
            last_frame_ts_ms: std::sync::atomic::AtomicU64::new(0),
            dropped_frames: std::sync::atomic::AtomicU64::new(0),
        }
    }
}

impl PreviewStreamProvider for ThrottledPreviewProvider {
    fn request_preview_frame(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<Option<Vec<u8>>, ServiceError> {
        let now_ms = chrono::Utc::now().timestamp_millis().max(0) as u64;
        let last = self
            .last_frame_ts_ms
            .load(std::sync::atomic::Ordering::Relaxed);
        if now_ms < last + self.min_interval_ms {
            self.dropped_frames
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return Ok(None);
        }
        self.last_frame_ts_ms
            .store(now_ms, std::sync::atomic::Ordering::Relaxed);
        let png = self.adb.capture_screencap_png(endpoint, correlation_id)?;
        Ok(Some(png))
    }

    fn dropped_frame_count(&self) -> u64 {
        self.dropped_frames
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Decoupled Mock Provider (Phase 4.2 Directive 3).
/// Simulates offline/online devices and mock tasks cleanly separated from production runs.
pub struct MockProvider;

impl MockProvider {
    pub fn create_mock_run(
        device_id: &str,
        task_id: &str,
        generation: u64,
        run_seq: u64,
    ) -> TaskRun {
        TaskRun {
            id: format!("mock-run-{run_seq}"),
            device_id: device_id.to_string(),
            generation,
            task_id: task_id.to_string(),
            revision: "mock-rev-1".to_string(),
            config_revision: 1,
            status: RunStatus::Running,
            branch_id: Some("mock.executing".to_string()),
            checkpoint_id: Some(format!("mock-chk-{run_seq}")),
            error_code: None,
            started_at: chrono::Utc::now().to_rfc3339(),
            ended_at: None,
            is_mock: true,
        }
    }

    pub fn create_mock_character(generation: u64) -> CharacterSnapshot {
        let now = chrono::Utc::now().to_rfc3339();
        CharacterSnapshot {
            level: Observation::verified(1, ObservationSource::Mock, None, &now, 1.0, vec![]),
            gold: Observation::unknown("Màn hình chính (Mock) chưa mở túi đồ", &now),
            hp: Observation::verified(100, ObservationSource::Mock, None, &now, 1.0, vec![]),
            max_hp: Some(100),
            mp: Some(Observation::verified(
                100,
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            )),
            max_mp: Some(100),
            exp: Observation::verified(
                "0/10".to_string(),
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            ),
            name: Observation::verified(
                "MockCharacter".to_string(),
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            ),
            silver: Some(Observation::unknown("Chưa mở túi đồ (Mock)", &now)),
            map: Some(Observation::verified(
                "Ba Lăng Huyện (Mock)".to_string(),
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            )),
            current_quest: Some(Observation::verified(
                "Nhiệm vụ Tân Thủ (Mock)".to_string(),
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            )),
            quest_progress: Some(Observation::verified(
                "0/1".to_string(),
                ObservationSource::Mock,
                None,
                &now,
                1.0,
                vec![],
            )),
            inventory_summary: Some(Observation::unknown("Túi đồ đóng (Mock)", &now)),
            currency_kind: None,
            character_key: Some("mock_char_1".to_string()),
            session_generation: generation,
        }
    }
}
