// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use atfarm_desktop_host::DesktopAppHost;
use std::env;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use tauri::Manager;

#[tauri::command]
fn invoke_ipc(
    host: tauri::State<Arc<DesktopAppHost>>,
    method: String,
    params: serde_json::Value,
    correlation_id: String,
) -> Result<serde_json::Value, String> {
    host.invoke_ipc(&method, params, &correlation_id)
        .map_err(|e| e.to_string())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let data_dir = env::var("ATFARM_DATA_DIR").unwrap_or_else(|_| "artifacts/runtime-data".to_string());
    let host = match DesktopAppHost::initialize_default(&data_dir) {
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
        .invoke_handler(tauri::generate_handler![invoke_ipc])
        .setup(|app| {
            let handle = app.handle().clone();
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
                                                }
                                                let js = format!(
                                                    "window.location.hash = '{action}'; window.dispatchEvent(new CustomEvent('atfarm-test-action', {{ detail: {{ type: '{action}' }} }}))"
                                                );
                                                let res = window.eval(&js);
                                                eval_info = format!("{res:?}");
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
