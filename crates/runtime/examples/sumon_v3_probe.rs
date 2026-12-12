//! Bounded read-only V3 facts. No gameplay or workflow activation.
use atfarm_contracts::TelemetryManifest;
use atfarm_device_adb::{AdbProcessMemoryClient, ProcessMemoryClient};
use atfarm_runtime::{memory_provider::LiveMemoryStateProvider, mission_hook::GameStateProvider};

#[tokio::main]
async fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len()!=2 { return Err("sumon_v3_probe <explicit-pin-profile> <output.json>".into()); }
    let root=std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let raw=std::fs::read_to_string(root.join("profiles/kht2/telemetry.json")).map_err(|e|e.to_string())?;
    let mut manifest=TelemetryManifest::from_json_value(&serde_json::from_str(&raw).map_err(|e|e.to_string())?);
    manifest.apply_explicit_kht2_pin_profile(&args[0])?;
    let serial="emulator-5556";
    let client=std::sync::Arc::new(AdbProcessMemoryClient::new("C:/LDPlayer/LDPlayer9/adb.exe"));
    let pid=client.pidof(serial,&manifest.target_package).await?.ok_or("No game PID")?;
    let mapping=client.find_library_mapping(serial,pid,&manifest.native_library).await?.ok_or("No mapping")?;
    let hash=client.sha256_file_cached("ld-1",serial,&mapping.lib_path).await?;
    if !manifest.is_sha256_allowed(&hash) { return Err("Pin rejected before RAM reads".into()); }
    let provider=LiveMemoryStateProvider::new("ld-1",serial,&manifest.target_package,pid,mapping.base_va,true,manifest.clone(),client.clone());
    provider.sanity_probe().await?;
    let mut samples=vec![];
    for _ in 0..3 {
        if client.pidof(serial,&manifest.target_package).await? != Some(pid) { return Err("Session changed".into()); }
        let s=provider.read_snapshot().await?;
        samples.push(serde_json::json!({
            "at_ms":s.captured_at_ms,"integrity_ok":s.integrity_ok,"map":s.map_id,"level":s.level,
            "cash":s.cash,"legacy_gold_getcash":s.gold,"premium_gold_coin":s.gold_coin,
            "inventory_observed_at_ms":s.inventory_observed_at_ms,
            "required_item_count":atfarm_task_engine::data_kb::prerequisites::inventory_count(&s,"Phá Ma Chú"),
            "missions":s.active_missions,"ktask":s.ktask_vars,
            "warnings":atfarm_task_engine::goals::sumon::workflow::prerequisite_warnings(&s),
            "latency_ms":s.read_latency_ms,"daily_completed":s.sumon_daily_completed,
            "daily_accepted":s.sumon_daily_accepted,"server_day":s.sumon_server_day,
        }));
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
    let result=serde_json::json!({"mode":"read_only_observation","game_actions":0,
        "pin_profile":args[0],"sha256":hash,"pid":pid,"base_va":mapping.base_va,"samples":samples});
    let out=root.join(&args[1]);
    if let Some(parent)=out.parent() { std::fs::create_dir_all(parent).map_err(|e|e.to_string())?; }
    std::fs::write(out,serde_json::to_vec_pretty(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    println!("Read-only evidence saved; samples={}",result["samples"].as_array().unwrap().len());
    client.reset_device_stream(serial).await;
    Ok(())
}
