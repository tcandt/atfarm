// Prevents console window on Windows in both debug and release
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use atfarm_desktop_host::{
    AccountDetails, AccountsConfig, AppProfile, AppRegistry, DesktopAppHost, EmulatorDevice,
    FactionManifest, LdPlayerController, LdPlayerSettings, NvBatNhaLonConfig, NvBnctConfig,
    NvChinhTuyenConfig, NvPhuConfig, NvSuMonConfig, RunnerLogEvent, SectDefinition,
    TaskCustomOptions,
};
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use tauri::{Emitter, Manager};
use tokio::sync::mpsc;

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
fn get_profile_registry(host: tauri::State<'_, Arc<DesktopAppHost>>) -> Result<AppRegistry, String> {
    host.profile_store.get_registry()
}

#[tauri::command]
fn load_app_profile(
    host: tauri::State<'_, Arc<DesktopAppHost>>,
    app_id: String,
) -> Result<AppProfile, String> {
    host.profile_store.get_app_profile(&app_id)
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
fn window_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(window: tauri::Window) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn win_toggle_maximize(window: tauri::Window) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_close(window: tauri::Window) -> Result<(), String> {
    window.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn app_exit(app_handle: tauri::AppHandle) {
    app_handle.exit(0);
}

#[tauri::command]
fn win_close_or_exit(
    app_handle: tauri::AppHandle,
    window: tauri::Window,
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
fn ldplayer_get_settings(host: tauri::State<'_, Arc<DesktopAppHost>>) -> Result<serde_json::Value, String> {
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
    host.emulator_manager.update_ld_path(settings.custom_path.as_deref());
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
    host.profile_store.save_nv_chinhtuyen_config(&app_id, &config)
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
    host.profile_store.save_nv_batnha_lon_config(&app_id, &config)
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
    let data_dir = env::var("ATFARM_DATA_DIR")
        .unwrap_or_else(|_| "artifacts/runtime-data".to_string());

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
            invoke_ipc,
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

            // Lock horizontal width to 480px and safe minHeight 680px in Rust
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.set_min_size(Some(tauri::Size::Logical(tauri::LogicalSize {
                    width: 480.0,
                    height: 680.0,
                })));
                let _ = window.set_max_size(Some(tauri::Size::Logical(tauri::LogicalSize {
                    width: 480.0,
                    height: 2160.0,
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

            // Optional test control server
            thread::spawn(move || {
                if let Ok(listener) = TcpListener::bind("127.0.0.1:4820") {
                    println!("[ATFarm Control Server] Listening on http://127.0.0.1:4820");
                    for stream in listener.incoming() {
                        if let Ok(mut s) = stream {
                            let mut buf = [0u8; 1024];
                            if let Ok(n) = s.read(&mut buf) {
                                let req = String::from_utf8_lossy(&buf[..n]);
                                if let Some(first_line) = req.lines().next() {
                                    let parts: Vec<&str> = first_line.split_whitespace().collect();
                                    if parts.len() >= 2 {
                                        let path = parts[1];
                                        if let Some(action) = path.strip_prefix("/action/") {
                                            println!("[ACTION RECEIVED]: {action}");
                                            let mut eval_info = "window_not_found".to_string();
                                            if let Some(window) = handle.get_webview_window("main") {
                                                if action == "resize-window" {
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
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");

    host.runtime.shutdown();
}
