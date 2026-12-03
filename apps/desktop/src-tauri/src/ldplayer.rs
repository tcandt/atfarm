use async_trait::async_trait;
use atfarm_contracts::{EmulatorRecord, InstanceProfile};
use atfarm_device_adb::run_silent_command;
use atfarm_runtime::EmulatorController;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::RwLock;
use tokio::time::sleep;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

impl LdInstanceInfo {
    pub fn to_emulator_record(&self) -> EmulatorRecord {
        EmulatorRecord {
            device_id: InstanceProfile::stable_ld_device_id(self.index),
            ld_index: self.index,
            display_name: self.name.clone(),
            powered_on: self.is_running,
            pid: if self.pid > 0 {
                Some(self.pid as u32)
            } else {
                None
            },
            top_hwnd: if self.top_hwnd > 0 {
                Some(self.top_hwnd as isize)
            } else {
                None
            },
            adb_serial: None,
        }
    }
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

/// Decodes raw bytes from `ldconsole.exe` supporting valid UTF-8 and Windows ANSI codepage fallback.
pub fn decode_ldconsole_bytes(raw: &[u8]) -> String {
    if let Ok(utf8) = std::str::from_utf8(raw) {
        return utf8.to_string();
    }

    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn MultiByteToWideChar(
                code_page: u32,
                dw_flags: u32,
                lp_multi_byte_str: *const u8,
                cb_multi_byte: i32,
                lp_wide_char_str: *mut u16,
                cch_wide_char: i32,
            ) -> i32;
        }
        const CP_ACP: u32 = 0;
        if !raw.is_empty() && raw.len() <= i32::MAX as usize {
            unsafe {
                let needed = MultiByteToWideChar(
                    CP_ACP,
                    0,
                    raw.as_ptr(),
                    raw.len() as i32,
                    std::ptr::null_mut(),
                    0,
                );
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = MultiByteToWideChar(
                        CP_ACP,
                        0,
                        raw.as_ptr(),
                        raw.len() as i32,
                        wide.as_mut_ptr(),
                        needed,
                    );
                    if written > 0 {
                        return String::from_utf16_lossy(&wide[..written as usize]);
                    }
                }
            }
        }
    }

    String::from_utf8_lossy(raw).to_string()
}

/// Safely parses `ldconsole list2` output from BOTH ends so titles containing commas `,` and
/// Vietnamese UTF-8 characters parse without panic or dropped entries (Section 3.2, U01).
/// Supports both 10-column (LDPlayer 9) and 7-column (LDPlayer 4 / standard) formats.
pub fn parse_list2_bytes(raw: &[u8]) -> Vec<LdInstanceInfo> {
    let text = decode_ldconsole_bytes(raw);
    parse_list2_text(&text)
}

pub fn parse_list2_text(text: &str) -> Vec<LdInstanceInfo> {
    let mut list = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(info) = parse_list2_line(trimmed) {
            list.push(info);
        }
    }
    list
}

fn parse_list2_line(line: &str) -> Option<LdInstanceInfo> {
    let parts: Vec<&str> = line.split(',').collect();
    if parts.len() < 7 {
        return None;
    }

    let index = parts[0].trim().parse::<u32>().ok()?;
    let n = parts.len();

    // Attempt 10-column parse from right end: ..., top_hwnd, bind_hwnd, started, pid, vbox_pid, width, height, dpi
    if n >= 10 {
        if let (Ok(width), Ok(height), Ok(dpi)) = (
            parts[n - 3].trim().parse::<u32>(),
            parts[n - 2].trim().parse::<u32>(),
            parts[n - 1].trim().parse::<u32>(),
        ) {
            if width >= 200 && height >= 200 && (72..=1000).contains(&dpi) {
                if let (Ok(top_hwnd), Ok(bind_hwnd), Ok(started), Ok(pid), Ok(vbox_pid)) = (
                    parts[n - 8].trim().parse::<i64>(),
                    parts[n - 7].trim().parse::<i64>(),
                    parts[n - 6].trim().parse::<u8>(),
                    parts[n - 5].trim().parse::<i32>(),
                    parts[n - 4].trim().parse::<i32>(),
                ) {
                    if started <= 2 {
                        let name = parts[1..n - 8].join(",").trim().to_string();
                        return Some(LdInstanceInfo {
                            index,
                            name,
                            top_hwnd,
                            bind_hwnd,
                            is_running: started != 0 && pid > 0,
                            pid,
                            vbox_pid,
                            width,
                            height,
                            dpi,
                        });
                    }
                }
            }
        }
    }

    // Standard 7-column parse from right end: index, title..., top_hwnd, bind_hwnd, started, pid, vbox_pid
    let top_hwnd = parts[n - 5].trim().parse::<i64>().ok()?;
    let bind_hwnd = parts[n - 4].trim().parse::<i64>().ok()?;
    let started = parts[n - 3].trim().parse::<u8>().ok()?;
    if started > 2 {
        return None;
    }
    let pid = parts[n - 2].trim().parse::<i32>().ok()?;
    let vbox_pid = parts[n - 1].trim().parse::<i32>().ok()?;
    let name = parts[1..n - 5].join(",").trim().to_string();

    Some(LdInstanceInfo {
        index,
        name,
        top_hwnd,
        bind_hwnd,
        is_running: started != 0 && pid > 0,
        pid,
        vbox_pid,
        width: 1280,
        height: 720,
        dpi: 240,
    })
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

    /// Tự động dò tìm đường dẫn ldconsole.exe theo thứ tự ưu tiên (Section 3.2):
    /// 1. Đường dẫn cấu hình tay
    /// 2. Registry Windows (`leidian` & `XuanZhi` HKCU/HKLM)
    /// 3. Danh sách đường dẫn mặc định phổ biến
    pub fn detect_ldconsole_path(custom_path: Option<&str>) -> Option<PathBuf> {
        // 1. Custom path
        if let Some(cp) = custom_path {
            let trimmed = cp.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.is_file() && p.file_name().and_then(|s| s.to_str()) == Some("ldconsole.exe") {
                    return Some(p);
                }
                let candidate = p.join("ldconsole.exe");
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }

        // 2. Windows Registry (leidian & XuanZhi)
        #[cfg(target_os = "windows")]
        {
            let reg_keys = [
                r"HKCU\Software\leidian\LDPlayer9",
                r"HKLM\SOFTWARE\WOW6432Node\leidian\LDPlayer9",
                r"HKCU\Software\leidian\LDPlayer",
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

        // 3. Default installation directories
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

    /// Lấy danh sách đầy đủ tất cả giả lập qua `ldconsole.exe list2` (hard timeout 5s, CREATE_NO_WINDOW)
    pub async fn list2(&self) -> Result<Vec<LdInstanceInfo>, String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe của LDPlayer trên hệ thống.".to_string())?;

        let args = vec!["list2".to_string()];
        let out = run_silent_command(exe, &args, exe.parent(), Duration::from_secs(5)).await?;

        if !out.success() {
            return Err(format!("ldconsole list2 lỗi: {}", out.stderr_lossy()));
        }

        Ok(parse_list2_bytes(&out.stdout))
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

        let args = vec![
            "modify".to_string(),
            "--index".to_string(),
            index.to_string(),
            "--resolution".to_string(),
            format!("{width},{height},{dpi}"),
            "--root".to_string(),
            if root { "1" } else { "0" }.to_string(),
        ];

        let out = run_silent_command(exe, &args, exe.parent(), Duration::from_secs(10)).await?;
        if !out.success() {
            return Err(format!(
                "Lỗi modify LDPlayer #{index}: {}",
                out.stderr_lossy()
            ));
        }
        Ok(())
    }

    /// Khởi chạy giả lập theo index (hard timeout 10s, ẩn CMD tuyệt đối, có fallback dnplayer.exe)
    pub async fn launch(&self, index: u32) -> Result<String, String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let ld_dir = exe.parent();
        let args = vec![
            "launch".to_string(),
            "--index".to_string(),
            index.to_string(),
        ];
        let out = run_silent_command(exe, &args, ld_dir, Duration::from_secs(10)).await?;

        let stdout = out.stdout_lossy().trim().to_string();
        let stderr = out.stderr_lossy().trim().to_string();

        if !out.success() {
            // Try direct dnplayer.exe fallback before returning error
            if let Some(parent) = ld_dir {
                let dnplayer = parent.join("dnplayer.exe");
                if dnplayer.exists() {
                    let mut fallback = Self::new_cmd(&dnplayer);
                    fallback.arg(format!("index={index}"));
                    if fallback.spawn().is_ok() {
                        return Ok(format!(
                            "Fallback dnplayer.exe index={index} đã khởi chạy."
                        ));
                    }
                }
            }
            return Err(format!(
                "ldconsole launch #{index} thất bại (code={}): {stderr}",
                out.exit_code
            ));
        }

        Ok(format!(
            "ldconsole launch #{index} OK (stdout='{stdout}')"
        ))
    }

    /// Dừng / Đóng giả lập (hard timeout 10s)
    pub async fn quit(&self, index: u32) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let args = vec![
            "quit".to_string(),
            "--index".to_string(),
            index.to_string(),
        ];
        let out = run_silent_command(exe, &args, exe.parent(), Duration::from_secs(10)).await?;
        if !out.success() {
            return Err(format!(
                "Lỗi quit LDPlayer #{index}: {}",
                out.stderr_lossy()
            ));
        }
        Ok(())
    }

    /// Tắt toàn bộ giả lập đang chạy (hard timeout 10s)
    pub async fn quit_all(&self) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let args = vec!["quitall".to_string()];
        let out = run_silent_command(exe, &args, exe.parent(), Duration::from_secs(10)).await?;
        if !out.success() {
            return Err(format!("Lỗi quitall LDPlayer: {}", out.stderr_lossy()));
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
            let args = vec![
                "installapp".to_string(),
                "--index".to_string(),
                idx.to_string(),
                "--filename".to_string(),
                apk_path.to_string(),
            ];
            if let Ok(out) =
                run_silent_command(exe, &args, exe.parent(), Duration::from_secs(60)).await
            {
                let stdout = out.stdout_lossy().trim().to_string();
                let stderr = out.stderr_lossy().trim().to_string();
                if out.success() && !stderr.to_lowercase().contains("error") {
                    return Ok(format!(
                        "Đã cài APK qua ldconsole installapp #{idx}: {stdout}"
                    ));
                }
            }
        }

        let adb_args = vec![
            "-s".to_string(),
            serial.to_string(),
            "install".to_string(),
            "-r".to_string(),
            apk_path.to_string(),
        ];
        let out = run_silent_command(
            Path::new(adb_path),
            &adb_args,
            None,
            Duration::from_secs(60),
        )
        .await?;
        let stdout = out.stdout_lossy().trim().to_string();
        let stderr = out.stderr_lossy().trim().to_string();
        if out.success() {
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

    /// Sắp xếp cửa sổ giả lập theo Win32 `SPI_GETWORKAREA` (không phóng to vượt kích thước gốc,
    /// giữ đúng tỷ lệ khung hình, không chồng đè Taskbar), fallback `sortWnd` khi số lượng giả lập lớn.
    pub async fn arrange_windows(&self) -> Result<String, String> {
        let mut running: Vec<LdInstanceInfo> = self
            .list2()
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|i| i.is_running && i.top_hwnd > 0)
            .collect();
        running.sort_by_key(|i| i.index);

        #[cfg(target_os = "windows")]
        if !running.is_empty() {
            match arrange_hwnds_win32(&running) {
                Ok(Win32ArrangeOutcome::Arranged { count, downscaled }) => {
                    if count > 0 {
                        let mode = if downscaled {
                            "thu gọn giữ tỷ lệ gốc"
                        } else {
                            "giữ nguyên kích thước gốc"
                        };
                        return Ok(format!(
                            "[LDPlayer] Đã sắp xếp {count} cửa sổ theo lưới màn hình ({mode})."
                        ));
                    }
                }
                Ok(Win32ArrangeOutcome::FallbackSortWnd) | Err(_) => {}
            }
        }

        // Fallback to `ldconsole.exe sortWnd` (silent, timeout 10s)
        self.sort_windows().await?;
        Ok("[LDPlayer] Đã sắp xếp cửa sổ bằng ldconsole sortWnd".to_string())
    }

    /// Tự động sắp xếp lại các cửa sổ giả lập trên màn hình bằng `ldconsole sortWnd`
    pub async fn sort_windows(&self) -> Result<(), String> {
        let exe = self
            .ldconsole_path
            .as_ref()
            .ok_or_else(|| "Không tìm thấy ldconsole.exe".to_string())?;

        let args = vec!["sortWnd".to_string()];
        let out = run_silent_command(exe, &args, exe.parent(), Duration::from_secs(10)).await?;
        if !out.success() {
            return Err(format!("Lỗi sortWnd: {}", out.stderr_lossy()));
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
            if serial.contains(':') {
                let args = vec!["connect".to_string(), serial.to_string()];
                let _ = run_silent_command(Path::new(adb_path), &args, None, Duration::from_secs(8))
                    .await;
            }

            let args = vec![
                "-s".to_string(),
                serial.to_string(),
                "shell".to_string(),
                "getprop".to_string(),
                "sys.boot_completed".to_string(),
            ];
            if let Ok(out) =
                run_silent_command(Path::new(adb_path), &args, None, Duration::from_secs(5)).await
            {
                if out.stdout_lossy().trim() == "1" {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WorkRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WindowPlacement {
    hwnd: isize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    keep_original_size: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ArrangePlan {
    Place {
        placements: Vec<WindowPlacement>,
        downscaled: bool,
    },
    FallbackSortWnd,
}

/// Pure, testable layout planner for Fix 1 (SPEC_01.1):
/// 1. NEVER upscales any LDPlayer window beyond its native `(orig_w, orig_h)` from `GetWindowRect`.
/// 2. Leaves `8px` outer margin/gap inside `SPI_GETWORKAREA`, and reserves right-hand space for ATFarm
///    when the remaining width still fits the native grid cleanly.
/// 3. Default (preferred): keeps exact original `(orig_w, orig_h)` (`keep_original_size = true`,
///    applied via `SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`) flowing left-to-right, top-to-bottom.
/// 4. Only downscales when total native sizes exceed `WorkArea` (or delegates to `ldconsole sortWnd`
///    when > 6 instances overflow), strictly preserving `orig_w / orig_h` aspect ratio and keeping
///    every window inside `SPI_GETWORKAREA` without overlapping the Taskbar.
fn compute_window_arrange_plan(work: WorkRect, windows: &[(isize, i32, i32)]) -> ArrangePlan {
    const MARGIN: i32 = 8;
    const GAP: i32 = 8;
    const ATFARM_RESERVE_W: i32 = 504; // 496px ATFarm panel + 8px gap
    const MAX_CUSTOM_DOWNSCALE_COUNT: usize = 6;

    if windows.is_empty() {
        return ArrangePlan::Place {
            placements: Vec::new(),
            downscaled: false,
        };
    }

    let try_native_flow = |area_right: i32| -> Option<Vec<WindowPlacement>> {
        let area_left = work.left + MARGIN;
        let area_top = work.top + MARGIN;
        let area_bottom = work.bottom - MARGIN;
        if area_right <= area_left || area_bottom <= area_top {
            return None;
        }

        let mut placements = Vec::with_capacity(windows.len());
        let mut cur_x = area_left;
        let mut cur_y = area_top;
        let mut row_h = 0;

        for &(hwnd, orig_w, orig_h) in windows {
            let w = orig_w.max(1);
            let h = orig_h.max(1);

            if cur_x > area_left && cur_x + w > area_right {
                cur_x = area_left;
                cur_y += row_h + GAP;
                row_h = 0;
            }

            if cur_x + w > area_right || cur_y + h > area_bottom {
                return None;
            }

            placements.push(WindowPlacement {
                hwnd,
                x: cur_x,
                y: cur_y,
                w,
                h,
                keep_original_size: true,
            });
            cur_x += w + GAP;
            row_h = row_h.max(h);
        }

        Some(placements)
    };

    // Priority 1: Native size (SWP_NOSIZE) leaving right space for ATFarm window if wide enough
    let reserved_right = work.right - MARGIN - ATFARM_RESERVE_W;
    if let Some(placements) = try_native_flow(reserved_right) {
        return ArrangePlan::Place {
            placements,
            downscaled: false,
        };
    }

    // Priority 2: Native size (SWP_NOSIZE) using full WorkArea (margin 8px)
    let full_right = work.right - MARGIN;
    if let Some(placements) = try_native_flow(full_right) {
        return ArrangePlan::Place {
            placements,
            downscaled: false,
        };
    }

    // Priority 3: Large fleet overflow -> let `ldconsole.exe sortWnd` arrange natively
    if windows.len() > MAX_CUSTOM_DOWNSCALE_COUNT {
        return ArrangePlan::FallbackSortWnd;
    }

    // Priority 4: Aspect-ratio-preserving uniform downscale strictly inside WorkArea (never upscale!)
    let count = windows.len();
    let cols = match count {
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 2,
        _ => 3,
    };
    let rows = count.div_ceil(cols);

    let area_left = work.left + MARGIN;
    let area_top = work.top + MARGIN;
    let max_area_w = (work.right - work.left - MARGIN * 2).max(320);
    let max_area_h = (work.bottom - work.top - MARGIN * 2).max(240);

    // Reserve right space for ATFarm only if still wide enough for clean columns (>= 640px per col)
    let usable_w = if max_area_w - ATFARM_RESERVE_W >= cols as i32 * 640 + GAP * (cols as i32 - 1) {
        max_area_w - ATFARM_RESERVE_W
    } else {
        max_area_w
    };

    let cell_w = ((usable_w - GAP * (cols as i32 - 1)) / cols as i32).max(320);
    let cell_h = ((max_area_h - GAP * (rows as i32 - 1)) / rows as i32).max(200);

    let mut placements = Vec::with_capacity(count);
    for (idx, &(hwnd, orig_w, orig_h)) in windows.iter().enumerate() {
        let ow = orig_w.max(1);
        let oh = orig_h.max(1);
        // Clamp scale <= 1.0 so we NEVER upscale beyond original dimensions
        let scale_w = (cell_w as f64) / (ow as f64);
        let scale_h = (cell_h as f64) / (oh as f64);
        let scale = scale_w.min(scale_h).min(1.0);

        let new_w = ((ow as f64 * scale).floor() as i32).min(ow).max(1);
        let new_h = ((oh as f64 * scale).floor() as i32).min(oh).max(1);

        let col = (idx % cols) as i32;
        let row = (idx / cols) as i32;
        let x = area_left + col * (cell_w + GAP);
        let y = area_top + row * (cell_h + GAP);

        placements.push(WindowPlacement {
            hwnd,
            x: x.min((work.right - MARGIN - new_w).max(area_left)),
            y: y.min((work.bottom - MARGIN - new_h).max(area_top)),
            w: new_w,
            h: new_h,
            keep_original_size: new_w == ow && new_h == oh,
        });
    }

    ArrangePlan::Place {
        placements,
        downscaled: true,
    }
}

#[cfg(target_os = "windows")]
enum Win32ArrangeOutcome {
    Arranged { count: usize, downscaled: bool },
    FallbackSortWnd,
}

#[cfg(target_os = "windows")]
fn arrange_hwnds_win32(instances: &[LdInstanceInfo]) -> Result<Win32ArrangeOutcome, String> {
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            ui_action: u32,
            ui_param: u32,
            pv_param: *mut Rect,
            f_win_ini: u32,
        ) -> i32;
        fn IsWindow(hwnd: isize) -> i32;
        fn IsIconic(hwnd: isize) -> i32;
        fn ShowWindow(hwnd: isize, n_cmd_show: i32) -> i32;
        fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    const SPI_GETWORKAREA: u32 = 0x0030;
    const SW_RESTORE: i32 = 9;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_SHOWWINDOW: u32 = 0x0040;

    let mut work = Rect::default();
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work, 0) };
    if ok == 0 {
        return Err("SystemParametersInfoW(SPI_GETWORKAREA) failed".to_string());
    }

    // Restore iconic windows first so GetWindowRect measures their real native (orig_w, orig_h)
    let mut measured: Vec<(isize, i32, i32)> = Vec::new();
    for inst in instances {
        let h = inst.top_hwnd as isize;
        if h == 0 || unsafe { IsWindow(h) == 0 } {
            continue;
        }
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            let mut rect = Rect::default();
            if GetWindowRect(h, &mut rect) != 0 {
                let ow = (rect.right - rect.left).max(1);
                let oh = (rect.bottom - rect.top).max(1);
                measured.push((h, ow, oh));
            }
        }
    }

    if measured.is_empty() {
        return Ok(Win32ArrangeOutcome::Arranged {
            count: 0,
            downscaled: false,
        });
    }

    let work_rect = WorkRect {
        left: work.left,
        top: work.top,
        right: work.right,
        bottom: work.bottom,
    };

    match compute_window_arrange_plan(work_rect, &measured) {
        ArrangePlan::FallbackSortWnd => Ok(Win32ArrangeOutcome::FallbackSortWnd),
        ArrangePlan::Place {
            placements,
            downscaled,
        } => {
            let mut placed = 0usize;
            for p in placements {
                let flags = if p.keep_original_size {
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW
                } else {
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW
                };
                let (cx, cy) = if p.keep_original_size {
                    (0, 0)
                } else {
                    (p.w, p.h)
                };
                if unsafe { SetWindowPos(p.hwnd, 0, p.x, p.y, cx, cy, flags) != 0 } {
                    placed += 1;
                }
            }
            Ok(Win32ArrangeOutcome::Arranged {
                count: placed,
                downscaled,
            })
        }
    }
}

/// Adapter exposing `LdPlayerController` through the `SPEC_01` `EmulatorController` trait.
#[derive(Clone)]
pub struct LdPlayerEmulatorController {
    inner: Arc<RwLock<LdPlayerController>>,
}

impl LdPlayerEmulatorController {
    pub fn new(inner: Arc<RwLock<LdPlayerController>>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl EmulatorController for LdPlayerEmulatorController {
    async fn list_emulators(&self) -> Result<Vec<EmulatorRecord>, String> {
        let ctrl = self.inner.read().await.clone();
        let list = ctrl.list2().await?;
        Ok(list.iter().map(LdInstanceInfo::to_emulator_record).collect())
    }

    async fn launch_emulator(&self, ld_index: u32) -> Result<String, String> {
        let ctrl = self.inner.read().await.clone();
        ctrl.launch(ld_index).await
    }

    async fn arrange_windows(&self) -> Result<String, String> {
        let ctrl = self.inner.read().await.clone();
        ctrl.arrange_windows().await
    }

    async fn get_vbox_pid(&self, ld_index: u32) -> Option<i32> {
        let ctrl = self.inner.read().await.clone();
        let list = ctrl.list2().await.ok()?;
        list.into_iter()
            .find(|i| i.index == ld_index)
            .map(|i| i.vbox_pid)
    }

    fn controller_path(&self) -> Option<String> {
        self.inner
            .try_read()
            .ok()
            .and_then(|c| c.ldconsole_path.as_ref().map(|p| p.to_string_lossy().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// U01: Parse `ldconsole list2` standard + comma inside title + empty lines + UTF-8 Vietnamese
    #[test]
    fn u01_parse_list2_handles_commas_empty_lines_and_utf8() {
        let sample = "\n\
            0,LDPlayer,0,0,0,-1,-1,1280,720,240\n\
            1,Acc, Võ Đang, 01,123456,654321,1,9876,5432,1280,720,240\n\
            2,Tài khoản Sư Môn, 02,777,888,1,4321,1111\n\
            malformed,line,only\n\
            \n\
            3,LDPlayer-3,0,0,0,-1,-1\n";

        let parsed = parse_list2_bytes(sample.as_bytes());
        assert_eq!(parsed.len(), 4, "Should parse all 4 valid rows without panic");

        // Row 0: standard 10-col offline
        assert_eq!(parsed[0].index, 0);
        assert_eq!(parsed[0].name, "LDPlayer");
        assert!(!parsed[0].is_running);
        assert_eq!(parsed[0].width, 1280);
        assert_eq!(parsed[0].height, 720);
        assert_eq!(parsed[0].dpi, 240);

        // Row 1: 10-col with commas & Vietnamese UTF-8 in title
        assert_eq!(parsed[1].index, 1);
        assert_eq!(parsed[1].name, "Acc, Võ Đang, 01");
        assert_eq!(parsed[1].top_hwnd, 123456);
        assert_eq!(parsed[1].bind_hwnd, 654321);
        assert!(parsed[1].is_running);
        assert_eq!(parsed[1].pid, 9876);
        assert_eq!(parsed[1].vbox_pid, 5432);

        // Row 2: 7-col with comma & Vietnamese UTF-8 in title
        assert_eq!(parsed[2].index, 2);
        assert_eq!(parsed[2].name, "Tài khoản Sư Môn, 02");
        assert_eq!(parsed[2].top_hwnd, 777);
        assert_eq!(parsed[2].bind_hwnd, 888);
        assert!(parsed[2].is_running);
        assert_eq!(parsed[2].pid, 4321);
        assert_eq!(parsed[2].vbox_pid, 1111);

        // Row 3: 7-col offline
        assert_eq!(parsed[3].index, 3);
        assert_eq!(parsed[3].name, "LDPlayer-3");
        assert!(!parsed[3].is_running);
    }

    #[test]
    fn fix1_window_arrange_never_upscales_and_preserves_aspect_ratio() {
        // Ultrawide 3440x1392 with 2 native 1282x755 LDPlayer windows -> MUST keep original size (SWP_NOSIZE)
        let ultrawide = WorkRect {
            left: 0,
            top: 0,
            right: 3440,
            bottom: 1392,
        };
        let wins2 = vec![(101, 1282, 755), (102, 1282, 755)];
        match compute_window_arrange_plan(ultrawide, &wins2) {
            ArrangePlan::Place {
                placements,
                downscaled,
            } => {
                assert!(!downscaled);
                assert_eq!(placements.len(), 2);
                assert!(placements.iter().all(|p| p.keep_original_size));
                assert_eq!((placements[0].w, placements[0].h), (1282, 755));
                assert_eq!((placements[1].w, placements[1].h), (1282, 755));
                // Non-overlapping & reserves right space for ATFarm
                assert!(placements[0].x + placements[0].w < placements[1].x);
                assert!(placements[1].x + placements[1].w <= ultrawide.right - 504);
                assert!(placements[1].y + placements[1].h <= ultrawide.bottom - 8);
            }
            ArrangePlan::FallbackSortWnd => panic!("Expected native placement on ultrawide"),
        }

        // Smaller 1920x1040 monitor with 4 windows of 1282x755 -> downscales uniformly preserving aspect ratio
        let fhd = WorkRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let wins4 = vec![
            (201, 1282, 755),
            (202, 1282, 755),
            (203, 1282, 755),
            (204, 1282, 755),
        ];
        let orig_ratio = 1282.0_f64 / 755.0_f64;
        match compute_window_arrange_plan(fhd, &wins4) {
            ArrangePlan::Place {
                placements,
                downscaled,
            } => {
                assert!(downscaled);
                assert_eq!(placements.len(), 4);
                for p in &placements {
                    assert!(p.w <= 1282 && p.h <= 755, "Must never upscale");
                    assert!(p.x >= fhd.left && p.y >= fhd.top);
                    assert!(p.x + p.w <= fhd.right && p.y + p.h <= fhd.bottom);
                    let ratio = (p.w as f64) / (p.h as f64);
                    let drift = ((ratio - orig_ratio) / orig_ratio).abs();
                    assert!(drift < 0.01, "Aspect ratio drift too large: {drift}");
                }
            }
            ArrangePlan::FallbackSortWnd => panic!("Expected downscaled placement for 4 windows"),
        }
    }
}
