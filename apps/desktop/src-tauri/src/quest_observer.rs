//! Explicit MANUAL_QA session. No auth runner, action driver or Auto loop.
use crate::DesktopAppHost;
use atfarm_contracts::{GameRuntimeTelemetry, InstanceProfile, TelemetryManifest};
use atfarm_device_adb::{AdbProcessMemoryClient, ProcessMemoryClient};
use atfarm_runtime::{MemoryGameStateProvider, LiveMemoryStateProvider};
use std::{sync::Arc, time::Duration};

impl DesktopAppHost {
    pub async fn run_manual_quest_observer(&self, device_id: &str, serial: &str) -> Result<(), String> {
        let profile = self.spec01_get_instance_profile("kht2", device_id).await?;
        let candidates = InstanceProfile::ld_adb_candidates(profile.ld_index);
        if profile.enabled || (serial != candidates.0 && serial != candidates.1) {
            return Err("MANUAL_QA_REQUIRES_DISABLED_MATCHING_DEVICE".into());
        }
        let pin = profile.extensions.get("kht2_pin_profile").and_then(|v| v.as_str())
            .ok_or("MANUAL_QA_REQUIRES_EXPLICIT_PIN")?.to_owned();
        let mut manifest = TelemetryManifest::from_json_value(&self.profile_store.get_telemetry("kht2")?);
        manifest.apply_explicit_kht2_pin_profile(&pin)?;
        let client = Arc::new(AdbProcessMemoryClient::new(&self.emulator_manager.adb_path));
        let pid = client.pidof(serial, &manifest.target_package).await?.ok_or("No existing game PID")?;
        let mapping = client.find_library_mapping(serial, pid, &manifest.native_library)
            .await?.ok_or("No existing library mapping")?;
        let hash = client.sha256_file_cached(device_id, serial, &mapping.lib_path).await?;
        if !manifest.is_sha256_allowed(&hash) { return Err("MANUAL_QA_PIN_REJECTED".into()); }
        let provider = LiveMemoryStateProvider::new(
            device_id, serial, &manifest.target_package, pid, mapping.base_va,
            true, manifest.clone(), client.clone(),
        );
        let result = async {
            provider.sanity_probe().await?;
            let session_key = format!("manual-qa:{}", uuid::Uuid::new_v4());
            for workflow in &atfarm_task_engine::data_kb::main_workflows::WorkflowCatalog::global().workflows {
                let definition = serde_json::to_value(workflow).map_err(|e| e.to_string())?;
                self.quest_evidence_store.register_quest_workflow(workflow.quest_id, workflow.version, &definition)?;
            }
            let mut safety = atfarm_task_engine::auto_ai::event_safety::EventSafetySession::default();
            loop {
                let profile = self.spec01_get_instance_profile("kht2", device_id).await?;
                if profile.enabled || profile.extensions.get("kht2_pin_profile").and_then(|v| v.as_str()) != Some(&pin) {
                    return Err("MANUAL_QA_STOPPED_ON_CONTROLLER_OR_PIN_CHANGE".into());
                }
                if client.pidof(serial, &manifest.target_package).await? != Some(pid)
                    || client.find_library_mapping(serial, pid, &manifest.native_library).await?.as_ref() != Some(&mapping)
                { return Err("MANUAL_QA_GAME_SESSION_CHANGED".into()); }
                let mut snapshot = provider.read_snapshot().await?;
                snapshot.observation_mode = Some("MANUAL_QA".into());
                safety.observe(&mut snapshot);
                if let Some(state) = snapshot.main_quest.as_mut() {
                    let receipt = self.quest_evidence_store.record_quest_checkpoint(
                        &atfarm_store::quest_execution::QuestCheckpointInput {
                            device_id, session_key: &session_key, character_key: None,
                            level: snapshot.level, map_id: snapshot.map_id, observation: state,
                            evidence_ref: "MANUAL_QA_READ_ONLY_PROVIDER",
                        })?;
                    state.checkpoint_saved_at_ms = Some(receipt.captured_at_ms);
                }
                // Recheck before publication; an Auto checkbox change ends this observer.
                if self.spec01_get_instance_profile("kht2", device_id).await?.enabled {
                    return Err("MANUAL_QA_STOPPED_ON_CONTROLLER_CHANGE".into());
                }
                let mut runtime = GameRuntimeTelemetry::unattached(
                    device_id, &manifest.native_library, snapshot.captured_at_ms);
                runtime.attached = true;
                runtime.pid = Some(pid);
                runtime.lib_path = Some(mapping.lib_path.clone());
                runtime.lib_base_va = Some(mapping.base_va);
                runtime.lib_base_va_hex = Some(format!("0x{:x}", mapping.base_va));
                runtime.sha256_actual = Some(hash.clone());
                runtime.sha256_verified = true;
                runtime.sha256_status = "verified".into();
                runtime.sanity_probe_ok = snapshot.integrity_ok;
                self.telemetry_hub.publish_snapshot(device_id, snapshot, Some(runtime), false);
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }.await;
        client.reset_device_stream(serial).await;
        result
    }
}
