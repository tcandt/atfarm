// Prevents console window on Windows in both debug and release
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use atfarm_contracts::{
    DeviceLogEntry, DeviceRuntimeView, GameTelemetryPayload, InstanceProfile, LogCategory,
    LogLevel, TaskStatusUpdate, WorldSnapshot,
};
use atfarm_desktop_host::{
    AccountDetails, AccountsConfig, AppProfile, AppRegistry, DesktopAppHost, EmulatorDevice,
    FactionManifest, LdPlayerController, LdPlayerSettings, NvBatNhaLonConfig, NvBnctConfig,
    NvChinhTuyenConfig, NvPhuConfig, NvSuMonConfig, RunnerLogEvent, SectDefinition,
    TaskCustomOptions,
};
use atfarm_diagnostics::LogHubEvent;
use atfarm_runtime::ReconcilerEvent;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use tauri::{Emitter, Manager};
use tokio::sync::mpsc;

static SPEC25_UI_EVIDENCE: std::sync::Mutex<Option<serde_json::Value>> = std::sync::Mutex::new(None);

fn place_left_of_emulator(window: &tauri::WebviewWindow) -> Result<(), String> {
    use atfarm_desktop_host::ldplayer::{app_position_left_of, visible_window_rect};
    let emulator = visible_window_rect("LDPlayer-1")?;
    window.unmaximize().map_err(|e| e.to_string())?;
    window.unminimize().map_err(|e| e.to_string())?;
    window.set_size(tauri::Size::Logical(tauri::LogicalSize { width: 780.0, height: 900.0 }))
        .map_err(|e| e.to_string())?;
    // Moving between monitors can change DPI and therefore the outer frame width.
    for _ in 0..3 {
        let size = window.outer_size().map_err(|e| e.to_string())?;
        let (x, y) = app_position_left_of(emulator, size.width)?;
        window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }))
            .map_err(|e| e.to_string())?;
        let actual = window.outer_position().map_err(|e| e.to_string())?;
        let actual_size = window.outer_size().map_err(|e| e.to_string())?;
        if actual.x.checked_add_unsigned(actual_size.width) == Some(emulator[0])
            && actual.y == emulator[1] {
            window.show().map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
    Err("ATFarm window placement could not be confirmed".into())
}

/// Diagnostic DOM observations only; never used as automation/business state.
#[tauri::command]
fn spec25_record_ui_evidence(state: serde_json::Value) -> Result<(), String> {
    if !state.is_object() || state.to_string().len() > 65_536 {
        return Err("Invalid UI evidence".into());
    }
    *SPEC25_UI_EVIDENCE.lock().map_err(|e| e.to_string())? = Some(serde_json::json!({
        "captured_at_ms": atfarm_diagnostics::current_epoch_ms(), "state": state,
    }));
    Ok(())
}

// =========================================================================
// SPEC_01 Standard Tauri IPC Commands (Section 7.3)
// =========================================================================

#[tauri::command(rename_all = "snake_case")]
async fn scan_devices(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<Vec<DeviceRuntimeView>, String> {
    host.spec01_scan_devices(&app_id).await
}

#[tauri::command(rename_all = "snake_case")]
async fn toggle_device_enabled(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
    enabled: bool,
) -> Result<DeviceRuntimeView, String> {
    host.spec01_toggle_device_enabled(&app_id, &device_id, enabled)
        .await
}

#[tauri::command(rename_all = "snake_case")]
async fn toggle_all_devices(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    enabled: bool,
) -> Result<Vec<DeviceRuntimeView>, String> {
    host.spec01_toggle_all_devices(&app_id, enabled).await
}

#[tauri::command(rename_all = "snake_case")]
async fn toggle_instance_task(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
    task_id: String,
    enabled: bool,
) -> Result<DeviceRuntimeView, String> {
    host.spec01_toggle_instance_task(&app_id, &device_id, &task_id, enabled)
        .await
}

#[tauri::command(rename_all = "snake_case")]
async fn get_instance_profile(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
) -> Result<InstanceProfile, String> {
    host.spec01_get_instance_profile(&app_id, &device_id).await
}

#[tauri::command(rename_all = "snake_case")]
async fn arrange_emulator_windows(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
) -> Result<String, String> {
    host.spec01_arrange_emulator_windows().await
}

#[tauri::command(rename_all = "snake_case")]
fn get_device_logs(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    device_id: Option<String>,
    limit: Option<usize>,
) -> Vec<DeviceLogEntry> {
    host.spec01_get_device_logs(device_id.as_deref(), limit)
}

#[tauri::command(rename_all = "snake_case")]
fn clear_device_logs(host: tauri::State<'_, Arc<DesktopAppHost>>, device_id: Option<String>) {
    host.spec01_clear_device_logs(device_id.as_deref());
}

// =========================================================================
// SPEC_02 Extended Tauri IPC Commands (Section 6.2)
// =========================================================================

#[tauri::command(rename_all = "snake_case")]
fn get_game_telemetry(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: Option<String>,
) -> Result<GameTelemetryPayload, String> {
    host.spec02_get_game_telemetry(&app_id, device_id.as_deref())
}

#[tauri::command(rename_all = "snake_case")]
fn get_latest_world_snapshot(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    device_id: String,
) -> Option<WorldSnapshot> {
    host.spec02_get_latest_world_snapshot(&device_id)
}

// =========================================================================
// SPEC_03 Extended Tauri IPC Commands (Section 6.1)
// =========================================================================

#[tauri::command(rename_all = "snake_case")]
fn get_instance_task_statuses(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    device_id: String,
) -> Vec<TaskStatusUpdate> {
    host.spec03_get_instance_task_statuses(&device_id)
}

#[tauri::command(rename_all = "snake_case")]
async fn save_instance_utilities(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
    utilities: serde_json::Value,
) -> Result<InstanceProfile, String> {
    host.spec03_save_instance_utilities(&app_id, &device_id, utilities)
        .await
}

#[tauri::command(rename_all = "snake_case")]
async fn save_instance_task_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String, device_id: String, task_id: String, config: serde_json::Value,
) -> Result<InstanceProfile, String> {
    host.device_reconciler.save_instance_task_config(&app_id, &device_id, &task_id, config)
        .await.map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "snake_case")]
async fn save_instance_pin_profile(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
    pin_profile: String,
) -> Result<InstanceProfile, String> {
    host.save_instance_pin_profile(&app_id, &device_id, &pin_profile)
        .await
}

#[tauri::command(rename_all = "snake_case")]
async fn save_instance_sumon_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device_id: String,
    config: serde_json::Value,
) -> Result<InstanceProfile, String> {
    host.spec13_save_instance_sumon_config(&app_id, &device_id, config)
        .await
}

#[tauri::command(rename_all = "snake_case")]
fn trigger_sell_bag_now(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    device_id: String,
) -> serde_json::Value {
    host.spec21_trigger_sell_bag_now(&device_id)
}

#[tauri::command(rename_all = "snake_case")]
fn trigger_sell_bag_all(host: tauri::State<'_, Arc<DesktopAppHost>>) -> serde_json::Value {
    host.spec21_trigger_sell_bag_all()
}

#[tauri::command]
fn invoke_ipc(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    method: String,
    params: serde_json::Value,
    correlation_id: String,
) -> Result<serde_json::Value, String> {
    host.invoke_ipc(&method, params, &correlation_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profile_registry(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
) -> Result<AppRegistry, String> {
    host.profile_store.get_registry()
}

#[tauri::command]
fn load_app_profile(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<AppProfile, String> {
    let profile = host.profile_store.get_app_profile(&app_id)?;
    host.log_hub.emit_system(
        LogLevel::Info,
        LogCategory::System,
        format!(
            "Đã nạp hồ sơ ứng dụng '{}' ({})",
            profile.name, profile.package
        ),
    );
    Ok(profile)
}

#[tauri::command]
fn get_accounts_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<AccountsConfig, String> {
    host.profile_store.get_accounts(&app_id)
}

#[tauri::command]
fn save_accounts_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: AccountsConfig,
) -> Result<(), String> {
    host.profile_store.save_accounts(&app_id, &config)
}

#[tauri::command]
fn get_factions_list(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<Vec<FactionManifest>, String> {
    host.profile_store.get_factions(&app_id)
}

#[tauri::command]
fn get_telemetry_data(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<serde_json::Value, String> {
    host.profile_store.get_telemetry(&app_id)
}

#[tauri::command]
async fn scan_emulators(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    target_package: Option<String>,
) -> Result<Vec<EmulatorDevice>, String> {
    host.emulator_manager
        .scan_devices(target_package.as_deref())
        .await
}

#[tauri::command]
async fn ensure_app_launched(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    serial: String,
    package: String,
    activity: Option<String>,
) -> Result<bool, String> {
    host.emulator_manager
        .ensure_app_foreground(&serial, &package, activity.as_deref())
        .await
}

#[tauri::command]
async fn tap_device(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    serial: String,
    x: i32,
    y: i32,
) -> Result<(), String> {
    host.emulator_manager.tap(&serial, x, y).await
}

#[tauri::command]
async fn start_runner(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    serial: String,
    scenario_ids: Vec<String>,
    account_override: Option<AccountDetails>,
    task_options: Option<TaskCustomOptions>,
) -> Result<(), String> {
    host.scenario_runner
        .start_runner(app_id, serial, scenario_ids, account_override, task_options)
        .await
}

#[tauri::command]
async fn stop_runner(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    serial: String,
) -> Result<(), String> {
    host.scenario_runner.stop_runner(&serial).await;
    Ok(())
}

#[tauri::command]
async fn toggle_pause_runner(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    serial: String,
) -> Result<bool, String> {
    host.scenario_runner.toggle_pause(&serial).await
}

#[tauri::command]
fn window_minimize(window: tauri::WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(window: tauri::WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn win_toggle_maximize(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_close(window: tauri::WebviewWindow) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn app_exit(app_handle: tauri::AppHandle) {
    app_handle.exit(0);
}

#[tauri::command]
fn win_close_or_exit(
    app_handle: tauri::AppHandle,
    window: tauri::WebviewWindow,
    mode: String,
) -> Result<(), String> {
    if mode == "launcher" {
        app_handle.exit(0);
        Ok(())
    } else {
        window
            .emit("navigate_to_launcher", ())
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn ldplayer_get_settings(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
) -> Result<serde_json::Value, String> {
    let settings = host.profile_store.get_ldplayer_settings();
    let detected = LdPlayerController::detect_ldconsole_path(settings.custom_path.as_deref());
    let detected_str = detected.map(|p| p.to_string_lossy().to_string());
    let is_avail = detected_str.is_some();
    Ok(serde_json::json!({
        "settings": settings,
        "detectedPath": detected_str,
        "isAvailable": is_avail
    }))
}

#[tauri::command]
fn ldplayer_save_settings(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    settings: LdPlayerSettings,
) -> Result<(), String> {
    host.profile_store.save_ldplayer_settings(&settings)?;
    host.emulator_manager
        .update_ld_path(settings.custom_path.as_deref());
    if let Some(detected) =
        LdPlayerController::detect_ldconsole_path(settings.custom_path.as_deref())
    {
        host.log_hub.emit_system(
            LogLevel::Info,
            LogCategory::Emulator,
            format!(
                "[LDPlayer] Đã nhận diện controller: {}",
                detected.to_string_lossy()
            ),
        );
    }
    Ok(())
}

#[tauri::command]
async fn ldplayer_sort_windows(host: tauri::State<'_, Arc<DesktopAppHost>>) -> Result<(), String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.sort_windows().await
}

#[tauri::command]
async fn ldplayer_modify_device(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    index: u32,
    width: u32,
    height: u32,
    dpi: u32,
    root: bool,
) -> Result<(), String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.modify(index, width, height, dpi, root).await
}

#[tauri::command]
async fn ldplayer_launch_device(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    index: u32,
) -> Result<String, String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.launch(index).await
}

#[tauri::command]
fn get_sect_registry(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<Vec<SectDefinition>, String> {
    host.profile_store.get_sect_registry(&app_id)
}

#[tauri::command]
fn get_nv_chinhtuyen_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<NvChinhTuyenConfig, String> {
    host.profile_store.get_nv_chinhtuyen_config(&app_id)
}

#[tauri::command]
fn save_nv_chinhtuyen_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: NvChinhTuyenConfig,
) -> Result<(), String> {
    host.profile_store
        .save_nv_chinhtuyen_config(&app_id, &config)
}

#[tauri::command]
fn get_sumon_monsters(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<Vec<String>, String> {
    host.profile_store.get_sumon_monsters(&app_id)
}

#[tauri::command]
fn get_nv_sumon_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<NvSuMonConfig, String> {
    host.profile_store.get_nv_sumon_config(&app_id)
}

#[tauri::command]
fn save_nv_sumon_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: NvSuMonConfig,
) -> Result<(), String> {
    host.profile_store.save_nv_sumon_config(&app_id, &config)
}

#[tauri::command]
fn get_nv_batnha_lon_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<NvBatNhaLonConfig, String> {
    host.profile_store.get_nv_batnha_lon_config(&app_id)
}

#[tauri::command]
fn save_nv_batnha_lon_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: NvBatNhaLonConfig,
) -> Result<(), String> {
    host.profile_store
        .save_nv_batnha_lon_config(&app_id, &config)
}

#[tauri::command]
fn get_nv_bnct_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<NvBnctConfig, String> {
    host.profile_store.get_nv_bnct_config(&app_id)
}

#[tauri::command]
fn save_nv_bnct_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: NvBnctConfig,
) -> Result<(), String> {
    host.profile_store.save_nv_bnct_config(&app_id, &config)
}

#[tauri::command]
fn get_nv_phu_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<NvPhuConfig, String> {
    host.profile_store.get_nv_phu_config(&app_id)
}

#[tauri::command]
fn save_nv_phu_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: NvPhuConfig,
) -> Result<(), String> {
    host.profile_store.save_nv_phu_config(&app_id, &config)
}

#[tauri::command]
async fn ld_quit_one(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    index: u32,
) -> Result<(), String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.quit(index).await
}

#[tauri::command]
async fn ld_quit_all(host: tauri::State<'_, Arc<DesktopAppHost>>) -> Result<(), String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.quit_all().await
}

#[tauri::command]
async fn ld_install_apk(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    index: Option<u32>,
    serial: String,
    apk_path: String,
) -> Result<String, String> {
    let ctrl = host.emulator_manager.ld_controller.read().await;
    ctrl.install_apk(index, &serial, &apk_path, &host.emulator_manager.adb_path)
        .await
}

#[tauri::command]
fn ld_show_window(hwnd: i64) -> Result<(), String> {
    LdPlayerController::show_window(hwnd)
}

#[tauri::command]
fn ld_hide_window(hwnd: i64) -> Result<(), String> {
    LdPlayerController::hide_window(hwnd)
}

#[tauri::command]
async fn pick_apk_file() -> Option<String> {
    LdPlayerController::pick_apk_file().await
}

#[tauri::command]
fn profile_copy_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    from_device: String,
    to_devices: Vec<String>,
) -> Result<String, String> {
    host.profile_store
        .copy_device_config(&app_id, &from_device, &to_devices)
}

#[tauri::command]
fn profile_reset_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    device: String,
) -> Result<String, String> {
    host.profile_store.reset_device_config(&app_id, &device)
}

#[tauri::command]
fn get_utilities_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<serde_json::Value, String> {
    host.profile_store.get_utilities_config(&app_id)
}

#[tauri::command]
fn save_utilities_config(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
    config: serde_json::Value,
) -> Result<(), String> {
    host.profile_store.save_utilities_config(&app_id, &config)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir =
        env::var("ATFARM_DATA_DIR").unwrap_or_else(|_| "artifacts/runtime-data".to_string());

    let (log_tx, mut log_rx) = mpsc::unbounded_channel::<RunnerLogEvent>();

    let host = match DesktopAppHost::initialize_default(&data_dir, log_tx) {
        Ok(h) => Arc::new(h),
        Err(e) => {
            eprintln!("ATFarm host initialization error: {e}");
            std::process::exit(1);
        }
    };

    if args.iter().any(|a| a == "--snapshot-json") {
        let snap = host.runtime.runtime_snapshot();
        println!(
            "{}",
            serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string())
        );
        host.runtime.shutdown();
        return;
    }

    let host_state = host.clone();

    tauri::Builder::default()
        .manage(host_state)
        .invoke_handler(tauri::generate_handler![
            scan_devices,
            toggle_device_enabled,
            toggle_all_devices,
            toggle_instance_task,
            get_instance_profile,
            arrange_emulator_windows,
            get_device_logs,
            clear_device_logs,
            get_game_telemetry,
            get_latest_world_snapshot,
            get_instance_task_statuses,
            save_instance_utilities,
            save_instance_task_config,
            save_instance_sumon_config,
            save_instance_pin_profile,
            trigger_sell_bag_now,
            trigger_sell_bag_all,
            invoke_ipc,
            spec25_record_ui_evidence,
            get_profile_registry,
            load_app_profile,
            get_accounts_config,
            save_accounts_config,
            get_factions_list,
            get_telemetry_data,
            scan_emulators,
            ensure_app_launched,
            tap_device,
            start_runner,
            stop_runner,
            toggle_pause_runner,
            window_minimize,
            window_toggle_maximize,
            window_close,
            app_exit,
            win_minimize,
            win_toggle_maximize,
            win_close_or_exit,
            ldplayer_get_settings,
            ldplayer_save_settings,
            ldplayer_sort_windows,
            ldplayer_modify_device,
            ldplayer_launch_device,
            get_sect_registry,
            get_nv_chinhtuyen_config,
            save_nv_chinhtuyen_config,
            get_sumon_monsters,
            get_nv_sumon_config,
            save_nv_sumon_config,
            get_nv_batnha_lon_config,
            save_nv_batnha_lon_config,
            get_nv_bnct_config,
            save_nv_bnct_config,
            get_nv_phu_config,
            save_nv_phu_config,
            ld_quit_one,
            ld_quit_all,
            ld_install_apk,
            ld_show_window,
            ld_hide_window,
            pick_apk_file,
            profile_copy_config,
            profile_reset_config,
            get_utilities_config,
            save_utilities_config
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            if let Some(request) = std::env::args().find_map(|a| a.strip_prefix("--manual-qa=").map(str::to_owned)) {
                if let Some((device, serial)) = request.split_once(',') {
                    let device = device.to_owned();
                    let serial = serial.to_owned();
                    let observer = handle.state::<Arc<DesktopAppHost>>().inner().clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(error) = observer.run_manual_quest_observer(&device, &serial).await {
                            observer.log_hub.emit(
                                Some(&device), &device, LogLevel::Error, LogCategory::Session,
                                format!("MANUAL_QA: {error}"));
                            // Never leave the last observation looking live after read failure.
                            if !error.starts_with("MANUAL_QA_STOPPED_ON_CONTROLLER") {
                                observer.telemetry_hub.update_runtime(atfarm_contracts::GameRuntimeTelemetry::unattached(
                                    &device, "libMyGame.so", atfarm_diagnostics::current_epoch_ms()));
                            }
                        }
                    });
                }
            }

            // Default Compact V5 size 480x820 with safe min size (allow Maximize/Restore on Windows)
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.set_min_size(Some(tauri::Size::Logical(tauri::LogicalSize {
                    width: 480.0,
                    height: 680.0,
                })));
                let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
                    width: 480.0,
                    height: 820.0,
                }));
            }

            // Background task forward log events to frontend
            let handle_logs = handle.clone();
            tauri::async_runtime::spawn(async move {
                while let Some(log_event) = log_rx.recv().await {
                    let _ = handle_logs.emit("runner_log", &log_event);
                }
            });

            // SPEC_01: Forward DeviceReconciler events (`device:state-changed`, `device:list-updated`)
            let host_for_reconciler = handle.state::<Arc<DesktopAppHost>>().inner().clone();
            let handle_rec = handle.clone();
            let mut rec_rx = host_for_reconciler.device_reconciler.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = rec_rx.recv().await {
                    match ev {
                        ReconcilerEvent::StateChanged(view) => {
                            let _ = handle_rec.emit("device:state-changed", &view);
                        }
                        ReconcilerEvent::ListUpdated(list) => {
                            let _ = handle_rec.emit("device:list-updated", &list);
                        }
                    }
                }
            });

            // SPEC_01: Forward DeviceLogHub events (`log:entry`, `log:entry-updated`)
            let handle_hub = handle.clone();
            let mut hub_rx = host_for_reconciler.log_hub.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = hub_rx.recv().await {
                    match ev {
                        LogHubEvent::New(entry) => {
                            let _ = handle_hub.emit("log:entry", &entry);
                        }
                        LogHubEvent::Updated(entry) => {
                            let _ = handle_hub.emit("log:entry-updated", &entry);
                        }
                    }
                }
            });

            // SPEC_02: Forward GameTelemetryHub events (`game:snapshot-updated`, throttled >= 1000ms)
            let handle_telem = handle.clone();
            let mut telem_rx = host_for_reconciler.telemetry_hub.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = telem_rx.recv().await {
                    let _ = handle_telem.emit("game:snapshot-updated", &ev);
                }
            });

            // SPEC_03: Forward TaskStatusHub events (`task:status-updated`)
            let handle_tasks = handle.clone();
            let mut tasks_rx = host_for_reconciler.task_status_hub.subscribe();
            tauri::async_runtime::spawn(async move {
                while let Ok(ev) = tasks_rx.recv().await {
                    let _ = handle_tasks.emit("task:status-updated", &ev);
                }
            });

            // SPEC_01: Background Scanner every 2500ms with diff-only emit (Section 3.4)
            let host_for_scanner = host_for_reconciler.clone();
            tauri::async_runtime::spawn(async move {
                host_for_scanner.register_known_apps_in_reconciler().await;
                let default_app = host_for_scanner
                    .profile_store
                    .get_registry()
                    .map(|r| r.default_app_id)
                    .unwrap_or_else(|_| "kht2".to_string());
                let _ = host_for_scanner.spec01_scan_devices(&default_app).await;
                let mut interval =
                    tokio::time::interval(std::time::Duration::from_millis(2500));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                interval.tick().await;
                loop {
                    interval.tick().await;
                    let _ = host_for_scanner.spec01_scan_devices(&default_app).await;
                }
            });

            // Optional test control server (includes SPEC_01 E2E inspection/control hooks)
            let host_for_http = host_for_reconciler.clone();
            thread::spawn(move || {
                if let Ok(listener) = TcpListener::bind("127.0.0.1:4820") {
                    println!("[ATFarm Control Server] Listening on http://127.0.0.1:4820");
                    for mut s in listener.incoming().flatten() {
                        let mut buf = [0u8; 4096];
                        if let Ok(n) = s.read(&mut buf) {
                            let req = String::from_utf8_lossy(&buf[..n]);
                            if let Some(first_line) = req.lines().next() {
                                let parts: Vec<&str> = first_line.split_whitespace().collect();
                                if parts.len() >= 2 {
                                    let path = parts[1];
                                    if let Some(api_path) = path.strip_prefix("/api/spec01/") {
                                        let json_body = handle_spec01_http_api(
                                            &host_for_http,
                                            api_path,
                                        );
                                        let resp = format!(
                                            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                            json_body.len(),
                                            json_body
                                        );
                                        let _ = s.write_all(resp.as_bytes());
                                        continue;
                                    }
                                    if let Some(api_path) = path.strip_prefix("/api/spec02/") {
                                        let json_body = handle_spec02_http_api(
                                            &host_for_http,
                                            api_path,
                                        );
                                        let resp = format!(
                                            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                            json_body.len(),
                                            json_body
                                        );
                                        let _ = s.write_all(resp.as_bytes());
                                        continue;
                                    }
                                    if let Some(api_path) = path.strip_prefix("/api/spec03/") {
                                        let json_body = handle_spec03_http_api(
                                            &host_for_http,
                                            api_path,
                                        );
                                        let resp = format!(
                                            "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                            json_body.len(),
                                            json_body
                                        );
                                        let _ = s.write_all(resp.as_bytes());
                                        continue;
                                    }
                                    if let Some(route) = path.strip_prefix("/api/spec25/") {
                                        let data = match route {
                                            "ui-evidence" => SPEC25_UI_EVIDENCE.lock().ok()
                                                .and_then(|v| v.clone()).ok_or_else(|| "No DOM evidence received".to_string()),
                                            "catalog" => host_for_http.invoke_ipc("get_kht2_task_catalog", serde_json::json!({}), "spec25-e2e")
                                                .map_err(|e| e.to_string()),
                                            "kb" => host_for_http.invoke_ipc("get_quest_monster_book", serde_json::json!({}), "spec25-e2e")
                                                .map_err(|e| e.to_string()),
                                            _ => Err("Unknown SPEC_25 route".to_string()),
                                        };
                                        let json_body = match data {
                                            Ok(data) => serde_json::json!({"ok": true, "data": data}),
                                            Err(error) => serde_json::json!({"ok": false, "error": error}),
                                        }.to_string();
                                        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", json_body.len(), json_body);
                                        continue;
                                    }
                                    if let Some(action) = path.strip_prefix("/action/") {
                                        println!("[ACTION RECEIVED]: {action}");
                                        let mut eval_info = "window_not_found".to_string();
                                        if let Some(window) = handle.get_webview_window("main") {
                                            if action == "spec25-place-window" {
                                                if let Err(error) = place_left_of_emulator(&window) {
                                                    let body = format!("Window placement failed: {error}");
                                                    let _ = write!(s, "HTTP/1.1 409 Conflict\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
                                                    continue;
                                                }
                                            } else if action == "spec25-report-ui" {
                                                let _ = window.eval(r#"(() => {
                                                  const text = sel => document.querySelector(sel)?.innerText ?? null;
                                                  window.__TAURI_INTERNALS__.invoke('spec25_record_ui_evidence', {state: {
                                                    row_text: text('[data-testid="device-row-ld-1"]'),
                                                    task_config_ids: Array.from(document.querySelectorAll('[data-testid^="task-config-"]')).map(e => e.dataset.testid),
                                                    info_text: text('[data-testid="spec25-live-telemetry"]'),
                                                    kb_text: text('[data-testid="quest-monster-kb"]'),
                                                    active_tab: text('.atf-tab-btn-active')
                                                  }});
                                                })()"#);
                                            } else if action == "resize-window" {
                                                let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
                                                    width: 780.0,
                                                    height: 820.0,
                                                }));
                                            } else if action == "win-minimize" {
                                                let _ = window.minimize();
                                            } else if action == "win-maximize" {
                                                if window.is_maximized().unwrap_or(false) {
                                                    let _ = window.unmaximize();
                                                } else {
                                                    let _ = window.maximize();
                                                }
                                            } else if action == "win-close" {
                                                let _ = window.emit("navigate_to_launcher", ());
                                            }
                                            let is_min = window.is_minimized().unwrap_or(false);
                                            let is_max = window.is_maximized().unwrap_or(false);
                                            let sz = window.outer_size().unwrap_or_default();
                                            let js = format!(
                                                "window.location.hash = '{action}'; window.dispatchEvent(new CustomEvent('atfarm-test-action', {{ detail: {{ type: '{action}' }} }}))"
                                            );
                                            let res = window.eval(&js);
                                            eval_info = format!("res={res:?}, min={is_min}, max={is_max}, size={}x{}", sz.width, sz.height);
                                            println!("[EVAL RESULT]: {eval_info}");
                                        }
                                        let body = format!("Action: {action} | Eval: {eval_info}");
                                        let resp = format!(
                                            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                            body.len(),
                                            body
                                        );
                                        let _ = s.write_all(resp.as_bytes());
                                        continue;
                                    }
                                }
                            }
                            let resp = "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nOK";
                            let _ = s.write_all(resp.as_bytes());
                        }
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    host.runtime.shutdown();
}

fn percent_decode_query_value(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(h), Some(l)) = (
                    (bytes[i + 1] as char).to_digit(16),
                    (bytes[i + 2] as char).to_digit(16),
                ) {
                    out.push(((h << 4) | l) as u8);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_query_params(query: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(percent_decode_query_value(k), percent_decode_query_value(v));
        }
    }
    map
}

fn handle_spec01_http_api(host: &Arc<DesktopAppHost>, api_path: &str) -> String {
    let (route, query) = api_path.split_once('?').unwrap_or((api_path, ""));
    let params = parse_query_params(query);
    let app_id = params
        .get("app_id")
        .cloned()
        .unwrap_or_else(|| "kht2".to_string());

    let result: Result<serde_json::Value, String> = match route {
        "scan" => tauri::async_runtime::block_on(host.spec01_scan_devices(&app_id))
            .map(|v| serde_json::to_value(v).unwrap_or_default()),
        "devices" => {
            let v = tauri::async_runtime::block_on(host.device_reconciler.list_device_views());
            Ok(serde_json::to_value(v).unwrap_or_default())
        }
        "toggle-device" => {
            let device_id = params
                .get("device_id")
                .cloned()
                .unwrap_or_else(|| "ld-0".to_string());
            let enabled = params
                .get("enabled")
                .map(|s| s == "true" || s == "1")
                .unwrap_or(false);
            tauri::async_runtime::block_on(
                host.spec01_toggle_device_enabled(&app_id, &device_id, enabled),
            )
            .map(|v| serde_json::to_value(v).unwrap_or_default())
        }
        "toggle-task" => {
            let device_id = params
                .get("device_id")
                .cloned()
                .unwrap_or_else(|| "ld-0".to_string());
            let task_id = params
                .get("task_id")
                .cloned()
                .unwrap_or_else(|| "nv-chinhtuyen".to_string());
            let enabled = params
                .get("enabled")
                .map(|s| s == "true" || s == "1")
                .unwrap_or(false);
            tauri::async_runtime::block_on(
                host.spec01_toggle_instance_task(&app_id, &device_id, &task_id, enabled),
            )
            .map(|v| serde_json::to_value(v).unwrap_or_default())
        }
        "profile" => {
            let device_id = params
                .get("device_id")
                .cloned()
                .unwrap_or_else(|| "ld-0".to_string());
            tauri::async_runtime::block_on(host.spec01_get_instance_profile(&app_id, &device_id))
                .map(|v| serde_json::to_value(v).unwrap_or_default())
        }
        "logs" => {
            let device_id = params.get("device_id").map(|s| s.as_str());
            let limit = params.get("limit").and_then(|s| s.parse::<usize>().ok());
            let logs = host.spec01_get_device_logs(device_id, limit);
            Ok(serde_json::to_value(logs).unwrap_or_default())
        }
        "clear-logs" => {
            let device_id = params.get("device_id").map(|s| s.as_str());
            host.spec01_clear_device_logs(device_id);
            Ok(serde_json::json!({ "ok": true }))
        }
        "arrange" => tauri::async_runtime::block_on(host.spec01_arrange_emulator_windows())
            .map(|msg| serde_json::json!({ "message": msg })),
        _ => Err(format!("Unknown SPEC_01 route: {route}")),
    };

    match result {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }).to_string(),
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    }
}

fn handle_spec02_http_api(host: &Arc<DesktopAppHost>, api_path: &str) -> String {
    let (route, query) = api_path.split_once('?').unwrap_or((api_path, ""));
    let params = parse_query_params(query);
    let app_id = params
        .get("app_id")
        .cloned()
        .unwrap_or_else(|| "kht2".to_string());

    let result: Result<serde_json::Value, String> = match route {
        "telemetry" => {
            let device_id = params.get("device_id").map(|s| s.as_str());
            host.spec02_get_game_telemetry(&app_id, device_id)
                .map(|v| serde_json::to_value(v).unwrap_or_default())
        }
        "snapshot" => {
            let device_id = params
                .get("device_id")
                .cloned()
                .unwrap_or_else(|| "ld-1".to_string());
            let snap = host.spec02_get_latest_world_snapshot(&device_id);
            Ok(serde_json::to_value(snap).unwrap_or_default())
        }
        _ => Err(format!("Unknown SPEC_02 route: {route}")),
    };

    match result {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }).to_string(),
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    }
}

fn handle_spec03_http_api(host: &Arc<DesktopAppHost>, api_path: &str) -> String {
    let (route, query) = api_path.split_once('?').unwrap_or((api_path, ""));
    let params = parse_query_params(query);
    let app_id = params
        .get("app_id")
        .cloned()
        .unwrap_or_else(|| "kht2".to_string());
    let device_id = params
        .get("device_id")
        .cloned()
        .unwrap_or_else(|| "ld-1".to_string());

    let result: Result<serde_json::Value, String> = match route {
        "task-statuses" => {
            let list = host.spec03_get_instance_task_statuses(&device_id);
            Ok(serde_json::to_value(list).unwrap_or_default())
        }
        "save-utilities" => {
            let parsed_util: Result<serde_json::Value, String> =
                if let Some(raw_json) = params.get("utilities_json") {
                    serde_json::from_str::<serde_json::Value>(raw_json)
                        .map_err(|e| format!("Invalid utilities_json: {e}"))
                } else {
                    let repair_pct = params
                        .get("repair_durability_pct")
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(10);
                    let wait_regen_pct = params
                        .get("wait_regen_pct")
                        .and_then(|s| s.parse::<u8>().ok())
                        .unwrap_or(85);
                    Ok(serde_json::json!({
                        "page1": {
                            "repair_enabled": true,
                            "repair_durability_pct": repair_pct,
                            "wait_regen_enabled": true,
                            "wait_regen_pct": wait_regen_pct,
                            "pk_peace": true,
                            "use_free_buff": true
                        }
                    }))
                };
            match parsed_util {
                Ok(utilities) => tauri::async_runtime::block_on(
                    host.spec03_save_instance_utilities(&app_id, &device_id, utilities),
                )
                .map(|p| serde_json::to_value(p).unwrap_or_default()),
                Err(e) => Err(e),
            }
        }
        "save-task-config" => {
            match (params.get("task_id"), params.get("config_json")) {
                (Some(task_id), Some(raw)) => match serde_json::from_str::<serde_json::Value>(raw) {
                    Ok(config) => tauri::async_runtime::block_on(
                        host.device_reconciler.save_instance_task_config(
                            &app_id, &device_id, task_id, config),
                    ).map(|profile| serde_json::to_value(profile).unwrap_or_default())
                        .map_err(|error| error.to_string()),
                    Err(error) => Err(format!("Invalid config_json: {error}")),
                },
                _ => Err("Missing task_id or config_json".into()),
            }
        }
        "save-sumon-config" => {
            if let Some(raw_json) = params.get("config_json") {
                match serde_json::from_str::<serde_json::Value>(raw_json) {
                    Ok(cfg_val) => tauri::async_runtime::block_on(
                        host.spec13_save_instance_sumon_config(&app_id, &device_id, cfg_val),
                    )
                    .map(|p| serde_json::to_value(p).unwrap_or_default()),
                    Err(e) => Err(format!("Invalid config_json: {e}")),
                }
            } else {
                Err("Missing config_json".to_string())
            }
        }
        "trigger-sell-bag" => Ok(host.spec21_trigger_sell_bag_now(&device_id)),
        "trigger-sell-bag-all" => Ok(host.spec21_trigger_sell_bag_all()),
        "simulate-unknown" => {
            let reason_code = params
                .get("reason_code")
                .cloned()
                .unwrap_or_else(|| "SIMULATED_UNKNOWN_MODAL".to_string());
            let detail = params
                .get("detail")
                .cloned()
                .unwrap_or_else(|| "E2E-14 simulated unknown state escalation".to_string());
            host.quest_engine_hook
                .trigger_simulated_unknown(&device_id, reason_code, detail);
            Ok(serde_json::json!({ "triggered": true, "device_id": device_id }))
        }
        "forensics" => {
            let dirs: Vec<String> = host
                .quest_engine_hook
                .forensic_writer()
                .list_pack_dirs()
                .into_iter()
                .map(|p| atfarm_diagnostics::clean_display_path(&p))
                .collect();
            Ok(serde_json::to_value(dirs).unwrap_or_default())
        }
        _ => Err(format!("Unknown SPEC_03 route: {route}")),
    };

    match result {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }).to_string(),
        Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
    }
}
