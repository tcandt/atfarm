use atfarm_contracts::{
    DeviceCapabilities, DeviceStatus, ServiceError, APPROVED_MVP_ENDPOINT,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::process::Command;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbDeviceEntry {
    pub serial: String,
    pub status: DeviceStatus,
    pub raw_state: String,
    pub model: Option<String>,
    pub device_code: Option<String>,
    pub transport_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdbProbeResult {
    pub serial: String,
    pub status: DeviceStatus,
    pub identity_fingerprint: String,
    pub capabilities: DeviceCapabilities,
}

/// Validates and canonicalizes an IPv4:port endpoint (ATF-07-01, ATF-22-03).
pub fn parse_canonical_endpoint(
    raw: &str,
    correlation_id: &str,
) -> Result<String, ServiceError> {
    let trimmed = raw.trim();
    let Some((host_str, port_str)) = trimmed.split_once(':') else {
        return Err(ServiceError::new(
            "INVALID_ENDPOINT_FORMAT",
            "Endpoint phải có định dạng IPv4:port (ví dụ 192.168.1.168:5555)",
            false,
            correlation_id,
        ));
    };

    if host_str.split('.').count() != 4 {
        return Err(ServiceError::new(
            "INVALID_ENDPOINT_IP",
            "Địa chỉ IPv4 không hợp lệ",
            false,
            correlation_id,
        ));
    }

    let ip: Ipv4Addr = host_str.parse().map_err(|_| {
        ServiceError::new(
            "INVALID_ENDPOINT_IP",
            "Địa chỉ IPv4 không hợp lệ",
            false,
            correlation_id,
        )
    })?;

    // Reject public internet exposure per Section 00 & ATF-22-03
    if !ip.is_private() && !ip.is_loopback() {
        return Err(ServiceError::new(
            "PUBLIC_ENDPOINT_FORBIDDEN",
            "Chỉ cho phép kết nối ADB nội bộ (trusted LAN/loopback), cấm mở ra Internet",
            false,
            correlation_id,
        ));
    }

    let port: u32 = port_str.parse().map_err(|_| {
        ServiceError::new(
            "INVALID_ENDPOINT_PORT",
            "Port ADB phải là số nguyên từ 1 đến 65535",
            false,
            correlation_id,
        )
    })?;

    if !(1..=65535).contains(&port) {
        return Err(ServiceError::new(
            "INVALID_ENDPOINT_PORT",
            "Port ADB nằm ngoài phạm vi 1..65535",
            false,
            correlation_id,
        ));
    }

    Ok(format!("{ip}:{port}"))
}

/// Enforces scoped ADB invocation `-s <serial>` and blocks prohibited global commands (ATF-08-02, Section 06).
pub fn build_scoped_adb_args(
    serial: &str,
    subcommand: &[&str],
    correlation_id: &str,
) -> Result<Vec<String>, ServiceError> {
    let clean_serial = serial.trim();
    if clean_serial.is_empty() {
        return Err(ServiceError::new(
            "MISSING_DEVICE_SERIAL",
            "Thiếu serial thiết bị khi tạo lệnh ADB",
            false,
            correlation_id,
        ));
    }
    if subcommand.is_empty() {
        return Err(ServiceError::new(
            "EMPTY_ADB_COMMAND",
            "Lệnh ADB không được rỗng",
            false,
            correlation_id,
        ));
    }
    for arg in subcommand {
        if *arg == "kill-server" || *arg == "tcpip" {
            return Err(ServiceError::new(
                "FORBIDDEN_ADB_SUBCOMMAND",
                format!("Lệnh ADB '{arg}' bị cấm theo quy tắc an toàn Section 06"),
                false,
                correlation_id,
            ));
        }
    }

    let mut args = vec!["-s".to_string(), clean_serial.to_string()];
    args.extend(subcommand.iter().map(|s| (*s).to_string()));
    Ok(args)
}

/// Parses `adb devices -l` output into distinct typed states (ATF-07-02, ATF-08-03).
pub fn parse_adb_devices_output(
    stdout: &str,
    exit_code: i32,
    correlation_id: &str,
) -> Result<Vec<AdbDeviceEntry>, ServiceError> {
    if exit_code != 0 {
        return Err(ServiceError::new(
            "ADB_ENUMERATION_FAILED",
            format!("Lệnh adb devices trả về mã lỗi {exit_code}"),
            true,
            correlation_id,
        ));
    }

    let mut entries = Vec::new();
    let mut saw_header = false;
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        if line.starts_with("List of devices attached") {
            saw_header = true;
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let serial = parts[0].to_string();
        let raw_state = parts[1].to_string();
        let status = match raw_state.as_str() {
            "device" => DeviceStatus::Online,
            "offline" => DeviceStatus::Offline,
            "unauthorized" => DeviceStatus::Unauthorized,
            "connecting" | "authorizing" => DeviceStatus::Connecting,
            _ => DeviceStatus::Unknown,
        };

        let mut model = None;
        let mut device_code = None;
        let mut transport_id = None;
        for token in &parts[2..] {
            if let Some(v) = token.strip_prefix("model:") {
                model = Some(v.to_string());
            } else if let Some(v) = token.strip_prefix("device:") {
                device_code = Some(v.to_string());
            } else if let Some(v) = token.strip_prefix("transport_id:") {
                transport_id = Some(v.to_string());
            }
        }

        entries.push(AdbDeviceEntry {
            serial,
            status,
            raw_state,
            model,
            device_code,
            transport_id,
        });
    }

    if !saw_header {
        return Err(ServiceError::new(
            "ADB_UNEXPECTED_OUTPUT",
            "Đầu ra adb devices -l không đúng định dạng chuẩn",
            true,
            correlation_id,
        ));
    }

    Ok(entries)
}

/// Validates identity on reconnect (ATF-08-04, E2E-003, ATF-V5-15).
pub fn verify_and_advance_identity(
    previous_fingerprint: Option<&str>,
    observed_fingerprint: &str,
    current_generation: u64,
    correlation_id: &str,
) -> Result<u64, ServiceError> {
    if observed_fingerprint.trim().is_empty() {
        return Err(ServiceError::new(
            "EMPTY_DEVICE_IDENTITY",
            "Không đọc được định danh thiết bị",
            true,
            correlation_id,
        ));
    }
    if let Some(prev) = previous_fingerprint {
        if !prev.trim().is_empty() && prev != observed_fingerprint {
            return Err(ServiceError::new(
                "DEVICE_IDENTITY_MISMATCH",
                format!(
                    "Thiết bị tại IP đã lưu có định danh '{observed_fingerprint}' khác với định danh đã duyệt '{prev}'"
                ),
                false,
                correlation_id,
            ));
        }
    }
    Ok(current_generation + 1)
}

pub trait AdbTransport: Send + Sync {
    fn detect_version(&self, correlation_id: &str) -> Result<String, ServiceError>;
    fn list_devices(&self, correlation_id: &str) -> Result<Vec<AdbDeviceEntry>, ServiceError>;
    fn connect_endpoint(&self, endpoint: &str, correlation_id: &str) -> Result<String, ServiceError>;
    fn disconnect_endpoint(&self, endpoint: &str, correlation_id: &str) -> Result<(), ServiceError>;
    fn probe_device(&self, serial: &str, correlation_id: &str) -> Result<AdbProbeResult, ServiceError>;
    fn capture_screencap_png(&self, serial: &str, correlation_id: &str) -> Result<Vec<u8>, ServiceError>;
}

#[derive(Debug, Clone)]
pub struct RealAdbTransport {
    pub adb_binary: String,
    pub command_timeout: Duration,
}

impl Default for RealAdbTransport {
    fn default() -> Self {
        Self {
            adb_binary: "adb".to_string(),
            command_timeout: Duration::from_secs(6),
        }
    }
}

impl RealAdbTransport {
    fn run_adb(&self, args: &[String], correlation_id: &str) -> Result<(i32, Vec<u8>, String), ServiceError> {
        let mut cmd = Command::new(&self.adb_binary);
        #[cfg(target_os = "windows")]
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
        let output = cmd
            .args(args)
            .output()
            .map_err(|e| {
                ServiceError::new(
                    "ADB_BINARY_UNAVAILABLE",
                    format!("Không tìm thấy hoặc không chạy được adb ('{}'): {e}. Vui lòng cài Android Platform-Tools.", self.adb_binary),
                    false,
                    correlation_id,
                )
            })?;
        let code = output.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        Ok((code, output.stdout, stderr))
    }

    fn run_scoped_shell(
        &self,
        serial: &str,
        shell_cmd: &str,
        correlation_id: &str,
    ) -> Result<String, ServiceError> {
        let args = build_scoped_adb_args(serial, &["shell", shell_cmd], correlation_id)?;
        let (code, stdout, stderr) = self.run_adb(&args, correlation_id)?;
        if code != 0 {
            return Err(ServiceError::new(
                "ADB_SHELL_FAILED",
                format!("Lệnh shell trên {serial} thất bại: {stderr}"),
                true,
                correlation_id,
            ));
        }
        Ok(String::from_utf8_lossy(&stdout).trim().to_string())
    }
}

impl AdbTransport for RealAdbTransport {
    fn detect_version(&self, correlation_id: &str) -> Result<String, ServiceError> {
        let (code, stdout, stderr) =
            self.run_adb(&["version".to_string()], correlation_id)?;
        if code != 0 {
            return Err(ServiceError::new(
                "ADB_VERSION_FAILED",
                format!("Không đọc được phiên bản ADB: {stderr}"),
                false,
                correlation_id,
            ));
        }
        let first_line = String::from_utf8_lossy(&stdout)
            .lines()
            .next()
            .unwrap_or("unknown")
            .trim()
            .to_string();
        Ok(first_line)
    }

    fn list_devices(&self, correlation_id: &str) -> Result<Vec<AdbDeviceEntry>, ServiceError> {
        let (code, stdout, _) =
            self.run_adb(&["devices".to_string(), "-l".to_string()], correlation_id)?;
        let text = String::from_utf8_lossy(&stdout);
        parse_adb_devices_output(&text, code, correlation_id)
    }

    fn connect_endpoint(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<String, ServiceError> {
        let canonical = parse_canonical_endpoint(endpoint, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                format!("Chỉ cho phép kết nối thiết bị trong allowlist MVP ({APPROVED_MVP_ENDPOINT})"),
                false,
                correlation_id,
            ));
        }
        let (code, stdout, stderr) =
            self.run_adb(&["connect".to_string(), canonical], correlation_id)?;
        let out_str = String::from_utf8_lossy(&stdout).trim().to_string();
        if code != 0 || out_str.contains("cannot connect") || out_str.contains("failed to connect") {
            return Err(ServiceError::new(
                "ADB_CONNECT_FAILED",
                format!("Không thể kết nối ADB tới {endpoint}: {out_str} {stderr}"),
                true,
                correlation_id,
            ));
        }
        Ok(out_str)
    }

    fn disconnect_endpoint(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        let canonical = parse_canonical_endpoint(endpoint, correlation_id)?;
        let _ = self.run_adb(&["disconnect".to_string(), canonical], correlation_id)?;
        Ok(())
    }

    fn probe_device(
        &self,
        serial: &str,
        correlation_id: &str,
    ) -> Result<AdbProbeResult, ServiceError> {
        let canonical = parse_canonical_endpoint(serial, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                format!("Thiết bị {canonical} nằm ngoài allowlist MVP"),
                false,
                correlation_id,
            ));
        }

        let devices = self.list_devices(correlation_id)?;
        let Some(entry) = devices.into_iter().find(|d| d.serial == canonical) else {
            return Ok(AdbProbeResult {
                serial: canonical,
                status: DeviceStatus::Offline,
                identity_fingerprint: String::new(),
                capabilities: DeviceCapabilities::default(),
            });
        };

        if entry.status != DeviceStatus::Online {
            return Ok(AdbProbeResult {
                serial: canonical,
                status: entry.status,
                identity_fingerprint: String::new(),
                capabilities: DeviceCapabilities::default(),
            });
        }

        let model = self
            .run_scoped_shell(&canonical, "getprop ro.product.model", correlation_id)
            .unwrap_or_else(|_| "Unknown".to_string());
        let device_code = self
            .run_scoped_shell(&canonical, "getprop ro.product.device", correlation_id)
            .unwrap_or_else(|_| "unknown".to_string());
        let sdk_str = self
            .run_scoped_shell(&canonical, "getprop ro.build.version.sdk", correlation_id)
            .unwrap_or_default();
        let abi = self
            .run_scoped_shell(&canonical, "getprop ro.product.cpu.abilist", correlation_id)
            .ok();
        let wm_size = self
            .run_scoped_shell(&canonical, "wm size", correlation_id)
            .unwrap_or_default();
        let dumpsys_act = self
            .run_scoped_shell(
                &canonical,
                "dumpsys window | grep -E 'mCurrentFocus|mFocusedApp'; dumpsys activity activities | grep -E 'mResumedActivity|topResumedActivity'",
                correlation_id,
            )
            .unwrap_or_default();
        let dumpsys_pkg = self
            .run_scoped_shell(
                &canonical,
                "dumpsys package com.blackhole.jx2mobile | grep versionName",
                correlation_id,
            )
            .unwrap_or_default();

        let wm_details = parse_wm_size_details(&wm_size);
        // Effective dimensions in landscape game orientation (e.g. 960x540 on S7)
        let (eff_w, eff_h) = if let (Some(ow), Some(oh)) = (wm_details.override_w, wm_details.override_h) {
            if ow < oh {
                (Some(oh), Some(ow))
            } else {
                (Some(ow), Some(oh))
            }
        } else if let (Some(pw), Some(ph)) = (wm_details.physical_w, wm_details.physical_h) {
            if pw < ph {
                (Some(ph), Some(pw))
            } else {
                (Some(pw), Some(ph))
            }
        } else {
            (None, None)
        };

        let foreground_package = if dumpsys_act.contains("com.blackhole.jx2mobile") {
            Some("com.blackhole.jx2mobile".to_string())
        } else {
            extract_package_from_resumed(&dumpsys_act)
        };
        let game_version = dumpsys_pkg
            .split("versionName=")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .map(|s| s.trim().to_string());

        Ok(AdbProbeResult {
            serial: canonical,
            status: DeviceStatus::Online,
            identity_fingerprint: format!("{model}:{device_code}"),
            capabilities: DeviceCapabilities {
                api_level: sdk_str.parse().ok(),
                width: eff_w,
                height: eff_h,
                physical_width: wm_details.physical_w,
                physical_height: wm_details.physical_h,
                override_width: wm_details.override_w,
                override_height: wm_details.override_h,
                rotation: Some(1),
                model: Some(model),
                abi,
                foreground_package,
                game_version,
            },
        })
    }

    fn capture_screencap_png(
        &self,
        serial: &str,
        correlation_id: &str,
    ) -> Result<Vec<u8>, ServiceError> {
        let canonical = parse_canonical_endpoint(serial, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                "Từ chối chụp màn hình thiết bị ngoài allowlist",
                false,
                correlation_id,
            ));
        }
        let args =
            build_scoped_adb_args(&canonical, &["exec-out", "screencap", "-p"], correlation_id)?;
        let (code, stdout, stderr) = self.run_adb(&args, correlation_id)?;
        if code != 0 || stdout.is_empty() {
            return Err(ServiceError::new(
                "ADB_SCREENCAP_FAILED",
                format!("Chụp màn hình thất bại: {stderr}"),
                true,
                correlation_id,
            ));
        }
        Ok(stdout)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParsedWmSize {
    pub physical_w: Option<u32>,
    pub physical_h: Option<u32>,
    pub override_w: Option<u32>,
    pub override_h: Option<u32>,
}

pub fn parse_wm_size_details(wm_size: &str) -> ParsedWmSize {
    let mut res = ParsedWmSize::default();
    for line in wm_size.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Physical size:") {
            if let Some((w, h)) = rest.trim().split_once('x') {
                res.physical_w = w.parse().ok();
                res.physical_h = h.parse().ok();
            }
        } else if let Some(rest) = trimmed.strip_prefix("Override size:") {
            if let Some((w, h)) = rest.trim().split_once('x') {
                res.override_w = w.parse().ok();
                res.override_h = h.parse().ok();
            }
        }
    }
    res
}

pub fn parse_wm_size(wm_size: &str) -> (Option<u32>, Option<u32>) {
    let details = parse_wm_size_details(wm_size);
    if let (Some(w), Some(h)) = (details.override_w, details.override_h) {
        (Some(w), Some(h))
    } else {
        (details.physical_w, details.physical_h)
    }
}

fn extract_package_from_resumed(line: &str) -> Option<String> {
    for token in line.split_whitespace() {
        if token.contains('/') && token.contains('.') {
            let pkg = token.split('/').next().unwrap_or("");
            if !pkg.is_empty() {
                return Some(pkg.to_string());
            }
        }
    }
    None
}

/// Deterministic Fake ADB transport for unit/offline testing without phone (ATF-23-01).
#[derive(Clone, Default)]
pub struct FakeAdbTransport {
    inner: Arc<Mutex<FakeAdbState>>,
}

#[derive(Default)]
struct FakeAdbState {
    pub version: Option<String>,
    pub devices: Vec<AdbDeviceEntry>,
    pub probes: HashMap<String, AdbProbeResult>,
    pub frames: HashMap<String, Vec<u8>>,
    pub recorded_commands: Vec<String>,
    pub simulate_timeout: bool,
}

impl FakeAdbTransport {
    pub fn new() -> Self {
        let mut probes = HashMap::new();
        probes.insert(
            APPROVED_MVP_ENDPOINT.to_string(),
            AdbProbeResult {
                serial: APPROVED_MVP_ENDPOINT.to_string(),
                status: DeviceStatus::Online,
                identity_fingerprint: "SM-G930F:herolte".to_string(),
                capabilities: DeviceCapabilities {
                    api_level: Some(29),
                    width: Some(960),
                    height: Some(540),
                    physical_width: Some(1440),
                    physical_height: Some(2560),
                    override_width: Some(540),
                    override_height: Some(960),
                    rotation: Some(1),
                    model: Some("SM-G930F".to_string()),
                    abi: Some("arm64-v8a,armeabi-v7a,armeabi".to_string()),
                    foreground_package: Some("com.blackhole.jx2mobile".to_string()),
                    game_version: Some("1.0.32".to_string()),
                },
            },
        );
        Self {
            inner: Arc::new(Mutex::new(FakeAdbState {
                version: Some("Android Debug Bridge version 1.0.41 (Fake)".to_string()),
                devices: vec![AdbDeviceEntry {
                    serial: APPROVED_MVP_ENDPOINT.to_string(),
                    status: DeviceStatus::Online,
                    raw_state: "device".to_string(),
                    model: Some("SM_G930F".to_string()),
                    device_code: Some("herolte".to_string()),
                    transport_id: Some("2".to_string()),
                }],
                probes,
                frames: HashMap::new(),
                recorded_commands: Vec::new(),
                simulate_timeout: false,
            })),
        }
    }

    pub fn set_probe(&self, serial: &str, probe: AdbProbeResult) {
        let mut guard = self.inner.lock().unwrap();
        guard.probes.insert(serial.to_string(), probe.clone());
        if let Some(d) = guard.devices.iter_mut().find(|d| d.serial == serial) {
            d.status = probe.status;
        } else {
            guard.devices.push(AdbDeviceEntry {
                serial: serial.to_string(),
                status: probe.status,
                raw_state: "device".to_string(),
                model: probe.capabilities.model.clone(),
                device_code: None,
                transport_id: Some("1".to_string()),
            });
        }
    }

    pub fn set_frame(&self, serial: &str, png_bytes: Vec<u8>) {
        let mut guard = self.inner.lock().unwrap();
        guard.frames.insert(serial.to_string(), png_bytes);
    }

    pub fn set_simulate_timeout(&self, timeout: bool) {
        let mut guard = self.inner.lock().unwrap();
        guard.simulate_timeout = timeout;
    }

    pub fn recorded_commands(&self) -> Vec<String> {
        self.inner.lock().unwrap().recorded_commands.clone()
    }
}

impl AdbTransport for FakeAdbTransport {
    fn detect_version(&self, correlation_id: &str) -> Result<String, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        guard.recorded_commands.push("adb version".to_string());
        guard.version.clone().ok_or_else(|| {
            ServiceError::new(
                "ADB_BINARY_UNAVAILABLE",
                "Không tìm thấy adb binary",
                false,
                correlation_id,
            )
        })
    }

    fn list_devices(&self, correlation_id: &str) -> Result<Vec<AdbDeviceEntry>, ServiceError> {
        let mut guard = self.inner.lock().unwrap();
        if guard.simulate_timeout {
            return Err(ServiceError::new(
                "ADB_TIMEOUT",
                "Quá thời gian chờ phản hồi ADB",
                true,
                correlation_id,
            ));
        }
        guard.recorded_commands.push("adb devices -l".to_string());
        Ok(guard.devices.clone())
    }

    fn connect_endpoint(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<String, ServiceError> {
        let canonical = parse_canonical_endpoint(endpoint, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                format!("Thiết bị {canonical} không nằm trong allowlist"),
                false,
                correlation_id,
            ));
        }
        let mut guard = self.inner.lock().unwrap();
        if guard.simulate_timeout {
            return Err(ServiceError::new(
                "ADB_TIMEOUT",
                "Quá thời gian chờ kết nối ADB",
                true,
                correlation_id,
            ));
        }
        guard
            .recorded_commands
            .push(format!("adb connect {canonical}"));
        Ok(format!("connected to {canonical}"))
    }

    fn disconnect_endpoint(
        &self,
        endpoint: &str,
        correlation_id: &str,
    ) -> Result<(), ServiceError> {
        let canonical = parse_canonical_endpoint(endpoint, correlation_id)?;
        let mut guard = self.inner.lock().unwrap();
        guard
            .recorded_commands
            .push(format!("adb disconnect {canonical}"));
        if let Some(p) = guard.probes.get_mut(&canonical) {
            p.status = DeviceStatus::Offline;
        }
        if let Some(d) = guard.devices.iter_mut().find(|d| d.serial == canonical) {
            d.status = DeviceStatus::Offline;
        }
        Ok(())
    }

    fn probe_device(
        &self,
        serial: &str,
        correlation_id: &str,
    ) -> Result<AdbProbeResult, ServiceError> {
        let canonical = parse_canonical_endpoint(serial, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                format!("Thiết bị {canonical} nằm ngoài allowlist MVP"),
                false,
                correlation_id,
            ));
        }
        let mut guard = self.inner.lock().unwrap();
        if guard.simulate_timeout {
            return Err(ServiceError::new(
                "ADB_TIMEOUT",
                "Quá thời gian chờ probe ADB",
                true,
                correlation_id,
            ));
        }
        guard
            .recorded_commands
            .push(format!("adb -s {canonical} probe"));
        guard.probes.get(&canonical).cloned().ok_or_else(|| {
            ServiceError::new(
                "DEVICE_NOT_FOUND",
                "Không tìm thấy thiết bị trong fake transport",
                true,
                correlation_id,
            )
        })
    }

    fn capture_screencap_png(
        &self,
        serial: &str,
        correlation_id: &str,
    ) -> Result<Vec<u8>, ServiceError> {
        let canonical = parse_canonical_endpoint(serial, correlation_id)?;
        if canonical != APPROVED_MVP_ENDPOINT {
            return Err(ServiceError::new(
                "DEVICE_NOT_IN_ALLOWLIST",
                "Từ chối chụp màn hình thiết bị ngoài allowlist",
                false,
                correlation_id,
            ));
        }
        let mut guard = self.inner.lock().unwrap();
        if guard.simulate_timeout {
            return Err(ServiceError::new(
                "ADB_TIMEOUT",
                "Quá thời gian chờ chụp màn hình ADB",
                true,
                correlation_id,
            ));
        }
        guard
            .recorded_commands
            .push(format!("adb -s {canonical} exec-out screencap -p"));
        guard.frames.get(&canonical).cloned().ok_or_else(|| {
            ServiceError::new(
                "FAKE_FRAME_MISSING",
                "Chưa nạp frame mẫu cho thiết bị",
                true,
                correlation_id,
            )
        })
    }
}

// =========================================================================
// SPEC_01: Silent Subprocess Runner + 4-Gate ADB & Root Readiness Pipeline
// =========================================================================

#[derive(Debug, Clone)]
pub struct SilentCommandOutput {
    pub exit_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl SilentCommandOutput {
    pub fn stdout_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stdout).to_string()
    }

    pub fn stderr_lossy(&self) -> String {
        String::from_utf8_lossy(&self.stderr).to_string()
    }

    pub fn success(&self) -> bool {
        self.exit_code == 0
    }
}

/// Executes an external process completely hidden on Windows (`CREATE_NO_WINDOW = 0x08000000`)
/// with a strict hard timeout. On timeout, explicitly kills and reaps the child to prevent zombies.
pub async fn run_silent_command(
    program: &std::path::Path,
    args: &[String],
    cwd: Option<&std::path::Path>,
    timeout: Duration,
) -> Result<SilentCommandOutput, String> {
    use std::process::Stdio;
    use tokio::io::AsyncReadExt;

    let mut cmd = tokio::process::Command::new(program);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    if let Some(dir) = cwd {
        if dir.is_dir() {
            cmd.current_dir(dir);
        }
    }
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể chạy {:?}: {e}", program))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();

    let wait_fut = async {
        let stdout_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stdout_pipe {
                let _ = pipe.read_to_end(&mut buf).await;
            }
            buf
        });
        let stderr_task = tokio::spawn(async move {
            let mut buf = Vec::new();
            if let Some(ref mut pipe) = stderr_pipe {
                let _ = pipe.read_to_end(&mut buf).await;
            }
            buf
        });

        let status = child
            .wait()
            .await
            .map_err(|e| format!("Lỗi chờ tiến trình {:?}: {e}", program))?;
        // Guard against GUI grandchildren (e.g. dnplayer.exe) inheriting stdout/stderr handles
        let stdout = tokio::time::timeout(Duration::from_millis(250), stdout_task)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let stderr = tokio::time::timeout(Duration::from_millis(250), stderr_task)
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        Ok::<SilentCommandOutput, String>(SilentCommandOutput {
            exit_code: status.code().unwrap_or(-1),
            stdout,
            stderr,
        })
    };

    match tokio::time::timeout(timeout, wait_fut).await {
        Ok(res) => res,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            Err(format!(
                "Lệnh {:?} quá thời gian chờ ({}ms) và đã được hủy tiến trình",
                program,
                timeout.as_millis()
            ))
        }
    }
}

/// Deterministic + Live serial mapping for LDPlayer index `i` (Section 3.3).
/// Priority: exact `emulator-(5554+2i)` in `device` state -> `127.0.0.1:(5555+2i)` in `device` state.
pub fn resolve_ld_adb_serial(ld_index: u32, adb_entries: &[AdbDeviceEntry]) -> Option<String> {
    let (serial_emu, serial_tcp) = atfarm_contracts::InstanceProfile::ld_adb_candidates(ld_index);
    if adb_entries
        .iter()
        .any(|d| d.serial == serial_emu && d.status == DeviceStatus::Online)
    {
        return Some(serial_emu);
    }
    if adb_entries
        .iter()
        .any(|d| d.serial == serial_tcp && d.status == DeviceStatus::Online)
    {
        return Some(serial_tcp);
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdbTransportState {
    Device,
    Unauthorized,
    Offline,
    NotFound,
}

#[async_trait::async_trait]
pub trait AdbReadinessProbe: Send + Sync {
    async fn list_adb_devices(&self) -> Result<Vec<AdbDeviceEntry>, String>;
    async fn get_state(&self, serial: &str) -> Result<AdbTransportState, String>;
    async fn connect(&self, tcp_serial: &str) -> Result<String, String>;
    async fn get_prop(&self, serial: &str, prop: &str) -> Result<String, String>;
    async fn check_root_id(&self, serial: &str) -> Result<String, String>;
    async fn check_package_path(&self, serial: &str, package_name: &str) -> Result<String, String>;
}

#[derive(Debug, Clone)]
pub struct RealAdbReadinessProbe {
    pub adb_binary: std::path::PathBuf,
    pub quick_timeout: Duration,
    pub connect_timeout: Duration,
}

impl Default for RealAdbReadinessProbe {
    fn default() -> Self {
        let adb_path = std::env::var("ADB_PATH").unwrap_or_else(|_| "adb".to_string());
        Self {
            adb_binary: std::path::PathBuf::from(adb_path),
            quick_timeout: Duration::from_secs(5),
            connect_timeout: Duration::from_secs(8),
        }
    }
}

impl RealAdbReadinessProbe {
    pub fn with_binary(adb_binary: impl Into<std::path::PathBuf>) -> Self {
        Self {
            adb_binary: adb_binary.into(),
            ..Self::default()
        }
    }
}

#[async_trait::async_trait]
impl AdbReadinessProbe for RealAdbReadinessProbe {
    async fn list_adb_devices(&self) -> Result<Vec<AdbDeviceEntry>, String> {
        let args = vec!["devices".to_string(), "-l".to_string()];
        let out = run_silent_command(&self.adb_binary, &args, None, self.quick_timeout).await?;
        let text = out.stdout_lossy();
        parse_adb_devices_output(&text, out.exit_code, "readiness").map_err(|e| e.to_string())
    }

    async fn get_state(&self, serial: &str) -> Result<AdbTransportState, String> {
        let args = vec!["-s".to_string(), serial.to_string(), "get-state".to_string()];
        let out = run_silent_command(&self.adb_binary, &args, None, self.quick_timeout).await?;
        let stdout = out.stdout_lossy().trim().to_lowercase();
        let stderr = out.stderr_lossy().trim().to_lowercase();
        if stdout == "device" {
            Ok(AdbTransportState::Device)
        } else if stdout.contains("unauthorized") || stderr.contains("unauthorized") {
            Ok(AdbTransportState::Unauthorized)
        } else if stdout.contains("offline") || stderr.contains("offline") {
            Ok(AdbTransportState::Offline)
        } else {
            Ok(AdbTransportState::NotFound)
        }
    }

    async fn connect(&self, tcp_serial: &str) -> Result<String, String> {
        let args = vec!["connect".to_string(), tcp_serial.to_string()];
        let out = run_silent_command(&self.adb_binary, &args, None, self.connect_timeout).await?;
        Ok(out.stdout_lossy().trim().to_string())
    }

    async fn get_prop(&self, serial: &str, prop: &str) -> Result<String, String> {
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            "getprop".to_string(),
            prop.to_string(),
        ];
        let out = run_silent_command(&self.adb_binary, &args, None, self.quick_timeout).await?;
        if !out.success() {
            return Err(format!("getprop {prop} lỗi: {}", out.stderr_lossy().trim()));
        }
        Ok(out.stdout_lossy().trim().to_string())
    }

    async fn check_root_id(&self, serial: &str) -> Result<String, String> {
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            "su -c id".to_string(),
        ];
        let out = run_silent_command(&self.adb_binary, &args, None, self.quick_timeout).await?;
        let combined = format!(
            "{} {}",
            out.stdout_lossy().trim(),
            out.stderr_lossy().trim()
        );
        Ok(combined.trim().to_string())
    }

    async fn check_package_path(&self, serial: &str, package_name: &str) -> Result<String, String> {
        let args = vec![
            "-s".to_string(),
            serial.to_string(),
            "shell".to_string(),
            "pm".to_string(),
            "path".to_string(),
            package_name.to_string(),
        ];
        let out = run_silent_command(&self.adb_binary, &args, None, self.quick_timeout).await?;
        Ok(out.stdout_lossy().trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_endpoint_parse_atf_07_01_and_network_exposure_atf_22_03() {
        assert_eq!(
            parse_canonical_endpoint(" 192.168.1.168:5555 ", "c1").unwrap(),
            "192.168.1.168:5555"
        );
        assert_eq!(
            parse_canonical_endpoint("999.168.1.1:5555", "c2")
                .unwrap_err()
                .code,
            "INVALID_ENDPOINT_IP"
        );
        assert_eq!(
            parse_canonical_endpoint("192.168.1.168:70000", "c3")
                .unwrap_err()
                .code,
            "INVALID_ENDPOINT_PORT"
        );
        // Public IP must be rejected (ATF-22-03)
        assert_eq!(
            parse_canonical_endpoint("8.8.8.8:5555", "c4")
                .unwrap_err()
                .code,
            "PUBLIC_ENDPOINT_FORBIDDEN"
        );
    }

    #[test]
    fn test_scoped_command_and_status_parser_atf_08_02_atf_08_03() {
        let args =
            build_scoped_adb_args("192.168.1.168:5555", &["shell", "wm", "size"], "c1").unwrap();
        assert_eq!(
            args,
            vec!["-s", "192.168.1.168:5555", "shell", "wm", "size"]
        );

        assert_eq!(
            build_scoped_adb_args("", &["shell"], "c2").unwrap_err().code,
            "MISSING_DEVICE_SERIAL"
        );
        assert_eq!(
            build_scoped_adb_args("192.168.1.168:5555", &["kill-server"], "c3")
                .unwrap_err()
                .code,
            "FORBIDDEN_ADB_SUBCOMMAND"
        );

        let sample = "List of devices attached\n\
                      192.168.1.168:5555     device product:heroltexx model:SM_G930F device:herolte transport_id:2\n\
                      emulator-5556          unauthorized transport_id:5\n\
                      192.168.1.199:5555     offline transport_id:6\n";
        let parsed = parse_adb_devices_output(sample, 0, "c4").unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].status, DeviceStatus::Online);
        assert_eq!(parsed[0].model.as_deref(), Some("SM_G930F"));
        assert_eq!(parsed[1].status, DeviceStatus::Unauthorized);
        assert_eq!(parsed[2].status, DeviceStatus::Offline);
    }

    #[test]
    fn test_identity_revalidation_atf_08_04() {
        let next_gen =
            verify_and_advance_identity(Some("SM-G930F:herolte"), "SM-G930F:herolte", 1, "c1")
                .unwrap();
        assert_eq!(next_gen, 2);

        let err =
            verify_and_advance_identity(Some("SM-G930F:herolte"), "SM-S9110:star2qltechn", 1, "c2")
                .unwrap_err();
        assert_eq!(err.code, "DEVICE_IDENTITY_MISMATCH");
    }
}
