use crate::ldplayer::LdPlayerController;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorDevice {
    pub serial: String,
    pub label: String,
    pub status: String, // "online" | "offline" | "booting" | "unauthorized"
    pub model: Option<String>,
    pub product: Option<String>,
    #[serde(rename = "foregroundPackage")]
    pub foreground_package: Option<String>,
    #[serde(rename = "isGameRunning")]
    pub is_game_running: bool,
    #[serde(default)]
    pub armed: bool,
    #[serde(rename = "ldIndex", default)]
    pub ld_index: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub dpi: Option<u32>,
    #[serde(rename = "topHwnd", default)]
    pub top_hwnd: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct EmulatorManager {
    pub adb_path: String,
    pub ld_controller: Arc<RwLock<LdPlayerController>>,
}

impl Default for EmulatorManager {
    fn default() -> Self {
        Self::new()
    }
}

impl EmulatorManager {
    pub fn new() -> Self {
        Self::new_with_ld(None)
    }

    pub fn new_with_ld(custom_ld_path: Option<&str>) -> Self {
        let controller = LdPlayerController::new(custom_ld_path);
        let adb_path = std::env::var("ADB_PATH").unwrap_or_else(|_| {
            if let Some(ref ld_exe) = controller.ldconsole_path {
                if let Some(sibling_adb) = ld_exe.parent().map(|d| d.join("adb.exe")) {
                    if sibling_adb.exists() {
                        return sibling_adb.to_string_lossy().to_string();
                    }
                }
            }
            "adb".to_string()
        });
        let ld_controller = Arc::new(RwLock::new(controller));
        Self {
            adb_path,
            ld_controller,
        }
    }

    pub fn update_ld_path(&self, custom_path: Option<&str>) {
        if let Ok(mut guard) = self.ld_controller.try_write() {
            *guard = LdPlayerController::new(custom_path);
        }
    }

    fn new_cmd(&self) -> Command {
        let mut cmd = Command::new(&self.adb_path);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        cmd
    }

    /// Quét danh sách thiết bị/giả lập kết hợp qua `ldconsole.exe list2` và `adb devices -l`
    pub async fn scan_devices(&self, target_package: Option<&str>) -> Result<Vec<EmulatorDevice>, String> {
        // 1. Quét danh sách thiết bị online từ ADB
        let adb_output = self.new_cmd()
            .arg("devices")
            .arg("-l")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await;

        let mut adb_devices: HashMap<String, (String, Option<String>, Option<String>)> = HashMap::new();
        if let Ok(out) = adb_output {
            if out.status.success() {
                let out_str = String::from_utf8_lossy(&out.stdout);
                for line in out_str.lines() {
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with("List of devices") {
                        continue;
                    }
                    let parts: Vec<&str> = trimmed.split_whitespace().collect();
                    if parts.is_empty() {
                        continue;
                    }
                    let serial = parts[0].to_string();
                    let state_raw = parts.get(1).copied().unwrap_or("offline");
                    let status = match state_raw {
                        "device" => "online",
                        "unauthorized" => "unauthorized",
                        _ => "offline",
                    }.to_string();

                    let mut model = None;
                    let mut product = None;
                    for part in parts.iter().skip(2) {
                        if let Some(m) = part.strip_prefix("model:") {
                            model = Some(m.to_string());
                        } else if let Some(p) = part.strip_prefix("product:") {
                            product = Some(p.to_string());
                        }
                    }
                    adb_devices.insert(serial, (status, model, product));
                }
            }
        }

        let mut devices = Vec::new();
        let mut matched_adb_serials = std::collections::HashSet::new();

        // 2. Quét danh sách đầy đủ các máy ảo LDPlayer qua ldconsole list2
        let ld_list = self.ld_controller.read().await.list2().await.unwrap_or_default();

        for inst in ld_list {
            let idx = inst.index;
            let ip_serial = format!("127.0.0.1:{}", 5555 + idx * 2);
            let emu_serial = format!("emulator-{}", 5554 + idx * 2);

            // Kiểm tra xem máy ảo này có đang online trong ADB hay không
            let (is_online, active_serial, model, product) = if let Some((st, m, p)) = adb_devices.get(&ip_serial) {
                matched_adb_serials.insert(ip_serial.clone());
                (st == "online", ip_serial.clone(), m.clone(), p.clone())
            } else if let Some((st, m, p)) = adb_devices.get(&emu_serial) {
                matched_adb_serials.insert(emu_serial.clone());
                (st == "online", emu_serial.clone(), m.clone(), p.clone())
            } else if inst.is_running {
                // Đang chạy nhưng chưa hiện trong ADB -> thử adb connect
                let _ = self.connect_device(&ip_serial).await;
                (true, ip_serial.clone(), None, None)
            } else {
                (false, ip_serial.clone(), None, None)
            };

            let status = if is_online {
                "online".to_string()
            } else {
                "offline".to_string()
            };

            let label = format!("{} ({})", inst.name, active_serial);

            let mut fg_pkg = None;
            let mut is_running_game = false;

            if status == "online" {
                if let Some(target) = target_package {
                    let fg_res = self.check_foreground(&active_serial).await.unwrap_or_default();
                    if let Some(ref f) = fg_res {
                        if f.contains(target) {
                            is_running_game = true;
                        }
                    }
                    fg_pkg = fg_res;
                }
            }

            devices.push(EmulatorDevice {
                serial: active_serial,
                label,
                status,
                model,
                product,
                foreground_package: fg_pkg,
                is_game_running: is_running_game,
                armed: false,
                ld_index: Some(inst.index),
                width: Some(inst.width),
                height: Some(inst.height),
                dpi: Some(inst.dpi),
                top_hwnd: Some(inst.top_hwnd),
            });
        }

        // 3. Bổ sung các thiết bị ADB độc lập khác (ví dụ điện thoại thật)
        for (serial, (st, model, product)) in adb_devices {
            if !matched_adb_serials.contains(&serial) {
                let label = if let Some(ref m) = model {
                    format!("{m} ({serial})")
                } else {
                    format!("Thiết bị ({serial})")
                };

                let mut fg_pkg = None;
                let mut is_running_game = false;

                if st == "online" {
                    if let Some(target) = target_package {
                        let fg_res = self.check_foreground(&serial).await.unwrap_or_default();
                        if let Some(ref f) = fg_res {
                            if f.contains(target) {
                                is_running_game = true;
                            }
                        }
                        fg_pkg = fg_res;
                    }
                }

                devices.push(EmulatorDevice {
                    serial,
                    label,
                    status: st,
                    model,
                    product,
                    foreground_package: fg_pkg,
                    is_game_running: is_running_game,
                    armed: false,
                    ld_index: None,
                    width: None,
                    height: None,
                    dpi: None,
                    top_hwnd: None,
                });
            }
        }

        Ok(devices)
    }

    pub async fn connect_device(&self, serial: &str) -> Result<String, String> {
        let output = self.new_cmd()
            .arg("connect")
            .arg(serial)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi kết nối adb connect {serial}: {e}"))?;

        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub async fn check_foreground(&self, serial: &str) -> Result<Option<String>, String> {
        let output = self.new_cmd()
            .arg("-s")
            .arg(serial)
            .arg("shell")
            .arg("dumpsys")
            .arg("window")
            .arg("displays")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi kiểm tra foreground {serial}: {e}"))?;

        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.contains("mCurrentFocus") || line.contains("mFocusedApp") {
                if let Some(start) = line.find('{') {
                    if let Some(end) = line[start..].find('}') {
                        let token = &line[start + 1..start + end];
                        let parts: Vec<&str> = token.split_whitespace().collect();
                        if let Some(pkg_act) = parts.last() {
                            return Ok(Some(pkg_act.to_string()));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    pub async fn ensure_app_foreground(
        &self,
        serial: &str,
        package: &str,
        activity: Option<&str>,
    ) -> Result<bool, String> {
        // Kiểm tra xem đã foreground chưa
        if let Ok(Some(current)) = self.check_foreground(serial).await {
            if current.contains(package) {
                return Ok(true);
            }
        }

        // Nếu chưa, khởi chạy bằng am start
        let mut cmd = self.new_cmd();
        cmd.arg("-s").arg(serial).arg("shell");

        if let Some(act) = activity {
            let full_target = if act.contains('/') {
                act.to_string()
            } else {
                format!("{package}/{act}")
            };
            cmd.arg("am").arg("start").arg("-n").arg(full_target);
        } else {
            cmd.arg("monkey")
                .arg("-p")
                .arg(package)
                .arg("-c")
                .arg("android.intent.category.LAUNCHER")
                .arg("1");
        }

        let output = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi khởi chạy app trên {serial}: {e}"))?;

        let res_str = String::from_utf8_lossy(&output.stdout);
        if res_str.contains("Error") {
            return Err(format!("Lỗi khởi chạy {package}: {res_str}"));
        }

        Ok(true)
    }

    pub async fn tap(&self, serial: &str, x: i32, y: i32) -> Result<(), String> {
        let output = self.new_cmd()
            .arg("-s")
            .arg(serial)
            .arg("shell")
            .arg("input")
            .arg("tap")
            .arg(x.to_string())
            .arg(y.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi tap trên {serial}: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi adb input tap: {err}"));
        }
        Ok(())
    }

    pub async fn input_text(&self, serial: &str, text: &str) -> Result<(), String> {
        let escaped = text.replace(' ', "%s");
        let output = self.new_cmd()
            .arg("-s")
            .arg(serial)
            .arg("shell")
            .arg("input")
            .arg("text")
            .arg(escaped)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi gõ chữ trên {serial}: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi adb input text: {err}"));
        }
        Ok(())
    }

    pub async fn input_key(&self, serial: &str, key_code: i32) -> Result<(), String> {
        let output = self.new_cmd()
            .arg("-s")
            .arg(serial)
            .arg("shell")
            .arg("input")
            .arg("keyevent")
            .arg(key_code.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi keyevent trên {serial}: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi adb input keyevent: {err}"));
        }
        Ok(())
    }
}
