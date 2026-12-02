use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::sleep;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdInstanceInfo {
    pub index: u32,
    pub name: String,
    #[serde(rename = "topHwnd")]
    pub top_hwnd: i64,
    #[serde(rename = "bindHwnd")]
    pub bind_hwnd: i64,
    #[serde(rename = "isRunning")]
    pub is_running: bool,
    pub pid: i32,
    #[serde(rename = "vboxPid")]
    pub vbox_pid: i32,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LdPlayerSettings {
    #[serde(rename = "customPath", default)]
    pub custom_path: Option<String>,
    #[serde(rename = "fixedWidth", default = "default_width")]
    pub fixed_width: u32,
    #[serde(rename = "fixedHeight", default = "default_height")]
    pub fixed_height: u32,
    #[serde(rename = "fixedDpi", default = "default_dpi")]
    pub fixed_dpi: u32,
    #[serde(rename = "autoRoot", default = "default_true")]
    pub auto_root: bool,
    #[serde(rename = "autoSortWnd", default = "default_true")]
    pub auto_sort_wnd: bool,
}

fn default_width() -> u32 {
    1280
}
fn default_height() -> u32 {
    720
}
fn default_dpi() -> u32 {
    240
}
fn default_true() -> bool {
    true
}

impl Default for LdPlayerSettings {
    fn default() -> Self {
        Self {
            custom_path: None,
            fixed_width: 1280,
            fixed_height: 720,
            fixed_dpi: 240,
            auto_root: true,
            auto_sort_wnd: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LdPlayerController {
    pub ldconsole_path: Option<PathBuf>,
}

impl LdPlayerController {
    pub fn new(custom_path: Option<&str>) -> Self {
        let path = Self::detect_ldconsole_path(custom_path);
        Self {
            ldconsole_path: path,
        }
    }

    fn new_cmd<P: AsRef<Path>>(exe: P) -> Command {
        let p = exe.as_ref();
        let mut cmd = Command::new(p);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        if let Some(parent) = p.parent() {
            if parent.is_dir() {
                cmd.current_dir(parent);
            }
        }
        cmd
    }

    /// Tự động dò tìm đường dẫn ldconsole.exe theo thứ tự ưu tiên:
    /// 1. Đường dẫn tùy chọn do người dùng thiết lập
    /// 2. Windows Registry (HKCU / HKLM -> InstallDir)
    /// 3. Quét các ổ đĩa và thư mục phổ biến
    pub fn detect_ldconsole_path(custom_path: Option<&str>) -> Option<PathBuf> {
        // 1. Kiểm tra custom_path từ cấu hình
        if let Some(cp) = custom_path {
            let p = PathBuf::from(cp);
            if p.is_file() && p.file_name().and_then(|s| s.to_str()) == Some("ldconsole.exe") {
                return Some(p);
            }
            let candidate = p.join("ldconsole.exe");
            if candidate.exists() {
                return Some(candidate);
            }
        }

        // 2. Đọc Windows Registry
        #[cfg(target_os = "windows")]
        {
            let reg_keys = [
                r"HKCU\Software\XuanZhi\LDPlayer9",
                r"HKCU\Software\XuanZhi\LDPlayer",
                r"HKLM\SOFTWARE\XuanZhi\LDPlayer9",
                r"HKLM\SOFTWARE\XuanZhi\LDPlayer",
                r"HKLM\SOFTWARE\WOW6432Node\XuanZhi\LDPlayer9",
                r"HKLM\SOFTWARE\WOW6432Node\XuanZhi\LDPlayer",
            ];

            for key in &reg_keys {
                let mut cmd = std::process::Command::new("reg");
                cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
                cmd.arg("query").arg(key).arg("/v").arg("InstallDir");

                if let Ok(output) = cmd.output() {
                    if output.status.success() {
                        let text = String::from_utf8_lossy(&output.stdout);
                        for line in text.lines() {
                            if line.contains("REG_SZ") {
                                if let Some((_, dir)) = line.split_once("REG_SZ") {
                                    let trimmed = dir.trim().trim_matches('"');
                                    let candidate = PathBuf::from(trimmed).join("ldconsole.exe");
                                    if candidate.exists() {
                                        return Some(candidate);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Quét các ổ đĩa và đường dẫn mặc định
        let drives = ["C:", "D:", "E:", "F:"];
        let subpaths = [
            r"LDPlayer\LDPlayer9\ldconsole.exe",
            r"LDPlayer\LDPlayer4.0\ldconsole.exe",
            r"LDPlayer\LDPlayer\ldconsole.exe",
            r"XuanZhi\LDPlayer9\ldconsole.exe",
            r"XuanZhi\LDPlayer\ldconsole.exe",
            r"leidian\LDPlayer9\ldconsole.exe",
            r"Program Files\LDPlayer\LDPlayer9\ldconsole.exe",
            r"Program Files (x86)\LDPlayer\LDPlayer9\ldconsole.exe",
        ];

        for drive in &drives {
            for sub in &subpaths {
                let p = PathBuf::from(format!(r"{drive}\{sub}"));
                if p.exists() {
                    return Some(p);
                }
            }
        }

        None
    }

    /// Lấy danh sách đầy đủ tất cả giả lập qua `ldconsole.exe list2`
    pub async fn list2(&self) -> Result<Vec<LdInstanceInfo>, String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe của LDPlayer trên hệ thống.".to_string())?;

        let output = Self::new_cmd(exe)
            .arg("list2")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi chạy ldconsole list2: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("ldconsole list2 lỗi: {err}"));
        }

        let out_str = String::from_utf8_lossy(&output.stdout);
        let mut list = Vec::new();

        for line in out_str.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let parts: Vec<&str> = trimmed.split(',').collect();
            if parts.len() < 10 {
                continue;
            }

            let index = parts[0].trim().parse::<u32>().unwrap_or(0);
            let name = parts[1].trim().to_string();
            let top_hwnd = parts[2].trim().parse::<i64>().unwrap_or(0);
            let bind_hwnd = parts[3].trim().parse::<i64>().unwrap_or(0);
            let is_running = parts[4].trim() == "1";
            let pid = parts[5].trim().parse::<i32>().unwrap_or(-1);
            let vbox_pid = parts[6].trim().parse::<i32>().unwrap_or(-1);
            let width = parts[7].trim().parse::<u32>().unwrap_or(1280);
            let height = parts[8].trim().parse::<u32>().unwrap_or(720);
            let dpi = parts[9].trim().parse::<u32>().unwrap_or(240);

            list.push(LdInstanceInfo {
                index,
                name,
                top_hwnd,
                bind_hwnd,
                is_running,
                pid,
                vbox_pid,
                width,
                height,
                dpi,
            });
        }

        Ok(list)
    }

    /// Chuẩn hóa độ phân giải và bật quyền root cho giả lập LDPlayer
    pub async fn modify(
        &self,
        index: u32,
        width: u32,
        height: u32,
        dpi: u32,
        root: bool,
    ) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let res_arg = format!("{width},{height},{dpi}");
        let root_arg = if root { "1" } else { "0" };

        let output = Self::new_cmd(exe)
            .arg("modify")
            .arg("--index")
            .arg(index.to_string())
            .arg("--resolution")
            .arg(res_arg)
            .arg("--root")
            .arg(root_arg)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi modify LDPlayer #{index}: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi modify LDPlayer #{index}: {err}"));
        }
        Ok(())
    }

    /// Khởi chạy một giả lập theo index với cơ chế kiểm tra và tự động fallback
    pub async fn launch(&self, index: u32) -> Result<String, String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let ld_dir = exe.parent().map(|p| p.to_path_buf());

        // 1. Gọi ldconsole launch --index <idx>
        let mut cmd = Self::new_cmd(exe);
        if let Some(ref d) = ld_dir {
            cmd.current_dir(d);
        }
        let out = cmd
            .arg("launch")
            .arg("--index")
            .arg(index.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi gọi ldconsole launch: {e}"))?;

        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();

        // 2. Chờ 3 giây kiểm tra xem tiến trình máy ảo có đang chạy không
        tokio::time::sleep(tokio::time::Duration::from_millis(3000)).await;

        let running = if let Ok(instances) = self.list2().await {
            instances.iter().any(|i| i.index == index && i.is_running)
        } else {
            false
        };

        let mut detail = format!(
            "ldconsole launch #{index} (exit: {:?}, stdout: '{}', stderr: '{}')",
            out.status.code(),
            stdout,
            stderr
        );

        // 3. Nếu chưa chạy, tự động fallback gọi trực tiếp dnplayer.exe index=<idx>
        if !running {
            if let Some(ref parent) = ld_dir {
                let dnplayer = parent.join("dnplayer.exe");
                if dnplayer.exists() {
                    let mut fallback = Self::new_cmd(&dnplayer);
                    fallback.current_dir(parent);
                    fallback.arg(format!("index={index}"));
                    match fallback.spawn() {
                        Ok(_) => {
                            detail.push_str(&format!(
                                " | Fallback trực tiếp gọi dnplayer.exe index={index} thành công."
                            ));
                        }
                        Err(e) => {
                            detail.push_str(&format!(" | Fallback dnplayer.exe thất bại: {e}"));
                        }
                    }
                }
            }
        } else {
            detail.push_str(" | Máy ảo đã nhận diện đang chạy (is_running = true).");
        }

        Ok(detail)
    }

    /// Dừng / Đóng giả lập
    pub async fn quit(&self, index: u32) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let output = Self::new_cmd(exe)
            .arg("quit")
            .arg("--index")
            .arg(index.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi quit LDPlayer #{index}: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi quit LDPlayer #{index}: {err}"));
        }
        Ok(())
    }

    /// Tắt toàn bộ giả lập đang chạy
    pub async fn quit_all(&self) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let output = Self::new_cmd(exe)
            .arg("quitall")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi quitall LDPlayer: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi quitall LDPlayer: {err}"));
        }
        Ok(())
    }

    /// Cài đặt file APK vào giả lập qua `ldconsole.exe installapp` hoặc `adb install -r`
    pub async fn install_apk(
        &self,
        index: Option<u32>,
        serial: &str,
        apk_path: &str,
        adb_path: &str,
    ) -> Result<String, String> {
        if !Path::new(apk_path).exists() {
            return Err(format!("Không tìm thấy file APK tại: {apk_path}"));
        }

        if let (Some(idx), Some(exe)) = (index, self.ldconsole_path.as_ref()) {
            let output = Self::new_cmd(exe)
                .arg("installapp")
                .arg("--index")
                .arg(idx.to_string())
                .arg("--filename")
                .arg(apk_path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .output()
                .await;

            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if out.status.success() && !stderr.to_lowercase().contains("error") {
                    return Ok(format!(
                        "Đã cài APK qua ldconsole installapp #{idx}: {stdout}"
                    ));
                }
            }
        }

        // Fallback: adb -s <serial> install -r <apk_path>
        let mut cmd = Command::new(adb_path);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000);
        let out = cmd
            .arg("-s")
            .arg(serial)
            .arg("install")
            .arg("-r")
            .arg(apk_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi chạy adb install: {e}"))?;

        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if out.status.success() {
            Ok(format!("Cài đặt APK thành công ({serial}): {stdout}"))
        } else {
            Err(format!("Cài APK thất bại ({serial}): {stderr} {stdout}"))
        }
    }

    /// Hiện / Đưa cửa sổ LDPlayer lên trước màn hình
    pub fn show_window(hwnd: i64) -> Result<(), String> {
        if hwnd == 0 {
            return Err("Giả lập chưa có HWND (có thể đang Offline).".to_string());
        }
        #[cfg(target_os = "windows")]
        unsafe {
            #[link(name = "user32")]
            extern "system" {
                fn IsWindow(hwnd: isize) -> i32;
                fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
                fn SetForegroundWindow(hwnd: isize) -> i32;
            }
            let h = hwnd as isize;
            if IsWindow(h) == 0 {
                return Err(format!("HWND {hwnd} không còn hợp lệ."));
            }
            ShowWindow(h, 9); // SW_RESTORE
            SetForegroundWindow(h);
        }
        Ok(())
    }

    /// Ẩn cửa sổ LDPlayer
    pub fn hide_window(hwnd: i64) -> Result<(), String> {
        if hwnd == 0 {
            return Err("Giả lập chưa có HWND (có thể đang Offline).".to_string());
        }
        #[cfg(target_os = "windows")]
        unsafe {
            #[link(name = "user32")]
            extern "system" {
                fn IsWindow(hwnd: isize) -> i32;
                fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
            }
            let h = hwnd as isize;
            if IsWindow(h) == 0 {
                return Err(format!("HWND {hwnd} không còn hợp lệ."));
            }
            ShowWindow(h, 0); // SW_HIDE
        }
        Ok(())
    }

    /// Mở hộp thoại chọn file .apk trên Windows
    pub async fn pick_apk_file() -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            let ps_script = "Add-Type -AssemblyName System.Windows.Forms; $f = New-Object System.Windows.Forms.OpenFileDialog; $f.Filter = 'Android APK (*.apk)|*.apk|All files (*.*)|*.*'; $f.Title = 'Chọn file APK X86 để cài đặt'; if ($f.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $f.FileName }";
            let mut cmd = Command::new("powershell");
            cmd.creation_flags(0x08000000);
            cmd.arg("-NoProfile")
                .arg("-STA")
                .arg("-Command")
                .arg(ps_script)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if let Ok(out) = cmd.output().await {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(s);
                }
            }
        }
        None
    }

    /// Tự động sắp xếp lại các cửa sổ giả lập trên màn hình
    pub async fn sort_windows(&self) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let output = Self::new_cmd(exe)
            .arg("sortWnd")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Lỗi sortWnd: {e}"))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Lỗi sortWnd: {err}"));
        }
        Ok(())
    }

    /// Chờ thiết bị hoàn tất khởi động (`sys.boot_completed == "1"`)
    pub async fn wait_for_boot(
        &self,
        adb_path: &str,
        serial: &str,
        timeout_secs: u64,
    ) -> Result<(), String> {
        let start = std::time::Instant::now();
        let timeout = Duration::from_secs(timeout_secs);

        while start.elapsed() < timeout {
            // Nếu là địa chỉ IP:port (vd 127.0.0.1:5555), chủ động connect
            if serial.contains(':') {
                let mut cmd = Command::new(adb_path);
                #[cfg(target_os = "windows")]
                cmd.creation_flags(0x08000000);
                let _ = cmd.arg("connect").arg(serial).output().await;
            }

            let mut cmd = Command::new(adb_path);
            #[cfg(target_os = "windows")]
            cmd.creation_flags(0x08000000);
            cmd.arg("-s")
                .arg(serial)
                .arg("shell")
                .arg("getprop")
                .arg("sys.boot_completed");

            if let Ok(out) = cmd.output().await {
                let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if val == "1" {
                    return Ok(());
                }
            }

            sleep(Duration::from_millis(1500)).await;
        }

        Err(format!(
            "Hết thời gian chờ giả lập {serial} khởi động ({timeout_secs}s)"
        ))
    }
}
