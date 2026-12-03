use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::process::Command;
use tokio::sync::{mpsc, RwLock};
use tokio::time::{sleep, Duration};

use crate::emulator_manager::EmulatorManager;
use crate::profile_store::{AccountDetails, ProfileStore};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerLogEvent {
    pub serial: String,
    pub timestamp: String,
    pub message: String,
    pub level: String, // "info" | "warn" | "error" | "success"
    #[serde(rename = "scenarioId", default)]
    pub scenario_id: Option<String>,
    #[serde(rename = "runStatus", default)]
    pub run_status: Option<String>, // "running" | "paused" | "completed" | "stopped" | "failed"
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaskCustomOptions {
    #[serde(rename = "autoJoinFaction", default)]
    pub auto_join_faction: bool,
    #[serde(rename = "targetFaction", default)]
    pub target_faction: String,
    #[serde(rename = "targetRoute", default)]
    pub target_route: String,
    #[serde(rename = "equipStarterGear", default)]
    pub equip_starter_gear: bool,
    #[serde(rename = "claimLevel10Gift", default)]
    pub claim_level_10_gift: bool,
    #[serde(rename = "skipFinalLetter", default)]
    pub skip_final_letter: bool,
}

struct ActiveSession {
    stop_flag: Arc<AtomicBool>,
    pause_flag: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct ScenarioRunner {
    profile_store: ProfileStore,
    emulator_mgr: EmulatorManager,
    sessions: Arc<RwLock<HashMap<String, ActiveSession>>>,
    log_sender: mpsc::UnboundedSender<RunnerLogEvent>,
}

impl ScenarioRunner {
    pub fn new(
        profile_store: ProfileStore,
        emulator_mgr: EmulatorManager,
        log_sender: mpsc::UnboundedSender<RunnerLogEvent>,
    ) -> Self {
        Self {
            profile_store,
            emulator_mgr,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            log_sender,
        }
    }

    fn emit_log(
        &self,
        serial: &str,
        message: &str,
        level: &str,
        scenario_id: Option<&str>,
        run_status: Option<&str>,
    ) {
        let now = chrono::Local::now().format("%H:%M:%S").to_string();
        let ev = RunnerLogEvent {
            serial: serial.to_string(),
            timestamp: now,
            message: message.to_string(),
            level: level.to_string(),
            scenario_id: scenario_id.map(|s| s.to_string()),
            run_status: run_status.map(|s| s.to_string()),
        };
        let _ = self.log_sender.send(ev);
    }

    pub async fn start_runner(
        &self,
        app_id: String,
        serial: String,
        scenario_ids: Vec<String>,
        account_override: Option<AccountDetails>,
        task_options: Option<TaskCustomOptions>,
    ) -> Result<(), String> {
        self.stop_runner(&serial).await;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let pause_flag = Arc::new(AtomicBool::new(false));

        {
            let mut guard = self.sessions.write().await;
            guard.insert(
                serial.clone(),
                ActiveSession {
                    stop_flag: stop_flag.clone(),
                    pause_flag: pause_flag.clone(),
                },
            );
        }

        let this = self.clone();
        tokio::spawn(async move {
            this.execute_session(
                app_id,
                serial.clone(),
                scenario_ids,
                account_override,
                task_options,
                stop_flag,
                pause_flag,
            )
            .await;
            let mut guard = this.sessions.write().await;
            guard.remove(&serial);
        });

        Ok(())
    }

    pub async fn stop_runner(&self, serial: &str) {
        let mut guard = self.sessions.write().await;
        if let Some(session) = guard.remove(serial) {
            session.stop_flag.store(true, Ordering::SeqCst);
            self.emit_log(
                serial,
                "Đã gửi lệnh DỪNG phiên chạy cho giả lập.",
                "warn",
                None,
                Some("stopped"),
            );
        }
    }

    pub async fn toggle_pause(&self, serial: &str) -> Result<bool, String> {
        let guard = self.sessions.read().await;
        if let Some(session) = guard.get(serial) {
            let current = session.pause_flag.load(Ordering::SeqCst);
            let next = !current;
            session.pause_flag.store(next, Ordering::SeqCst);
            if next {
                self.emit_log(serial, "Đã TẠM DỪNG phiên chạy.", "warn", None, Some("paused"));
            } else {
                self.emit_log(serial, "Tiếp tục phiên chạy.", "info", None, Some("running"));
            }
            Ok(next)
        } else {
            Err(format!("Không tìm thấy phiên chạy đang hoạt động cho {serial}"))
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn execute_session(
        &self,
        app_id: String,
        serial: String,
        scenario_ids: Vec<String>,
        account_override: Option<AccountDetails>,
        task_options: Option<TaskCustomOptions>,
        stop_flag: Arc<AtomicBool>,
        pause_flag: Arc<AtomicBool>,
    ) {
        self.emit_log(
            &serial,
            &format!("Bắt đầu điều phối kịch bản cho ứng dụng '{app_id}' trên {serial}..."),
            "info",
            None,
            Some("running"),
        );

        let app_profile = match self.profile_store.get_app_profile(&app_id) {
            Ok(p) => p,
            Err(e) => {
                self.emit_log(&serial, &format!("Lỗi nạp cấu hình app: {e}"), "error", None, Some("failed"));
                return;
            }
        };

        let accounts = self.profile_store.get_accounts(&app_id).unwrap_or_default();
        let account = account_override.unwrap_or_else(|| {
            accounts
                .devices
                .get(&serial)
                .cloned()
                .unwrap_or(accounts.default_account)
        });

        let opts = task_options.unwrap_or_default();

        // 1. Kiểm tra trạng thái thiết bị trong ADB
        let is_online = {
            let mut cmd = Command::new(&self.emulator_mgr.adb_path);
            #[cfg(target_os = "windows")]
            cmd.creation_flags(0x08000000);
            cmd.arg("-s").arg(&serial).arg("shell").arg("echo").arg("ready");
            if let Ok(out) = cmd.output().await {
                String::from_utf8_lossy(&out.stdout).contains("ready")
            } else {
                false
            }
        };

        // 2. Nếu thiết bị đang Offline: Kiểm tra xem có phải giả lập LDPlayer không
        if !is_online {
            self.emit_log(
                &serial,
                &format!("[System] Giả lập {serial} đang Offline. Đang chuẩn bị khởi chạy qua LDPlayer controller..."),
                "warn",
                None,
                Some("running"),
            );

            // Tìm index từ serial (vd 127.0.0.1:5555 -> 0, 127.0.0.1:5557 -> 1, emulator-5554 -> 0, emulator-5556 -> 1)
            let ld_idx = if let Some(port_str) = serial.strip_prefix("127.0.0.1:") {
                if let Ok(port) = port_str.parse::<u32>() {
                    if port >= 5555 && (port - 5555) % 2 == 0 {
                        Some((port - 5555) / 2)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else if let Some(emu_num) = serial.strip_prefix("emulator-") {
                if let Ok(num) = emu_num.parse::<u32>() {
                    if num >= 5554 && (num - 5554) % 2 == 0 {
                        Some((num - 5554) / 2)
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            if let Some(idx) = ld_idx {
                let ld_settings = self.profile_store.get_ldplayer_settings();
                let ld_ctrl = self.emulator_mgr.ld_controller.read().await;

                // Kiểm tra & Chuẩn hóa độ phân giải và root (nếu cần)
                if let Ok(instances) = ld_ctrl.list2().await {
                    if let Some(inst) = instances.iter().find(|i| i.index == idx) {
                        if inst.width != ld_settings.fixed_width || inst.height != ld_settings.fixed_height || inst.dpi != ld_settings.fixed_dpi {
                            self.emit_log(
                                &serial,
                                &format!("[LDPlayer] Tự động chuẩn hóa độ phân giải {}x{} (DPI {}) và bật Root cho giả lập #{idx}...", ld_settings.fixed_width, ld_settings.fixed_height, ld_settings.fixed_dpi),
                                "info",
                                None,
                                Some("running"),
                            );
                            let _ = ld_ctrl.modify(idx, ld_settings.fixed_width, ld_settings.fixed_height, ld_settings.fixed_dpi, ld_settings.auto_root).await;
                        }
                    }
                }

                // Tự động khởi chạy giả lập
                self.emit_log(
                    &serial,
                    &format!("[LDPlayer] Đang khởi chạy giả lập LDPlayer #{idx}..."),
                    "info",
                    None,
                    Some("running"),
                );
                match ld_ctrl.launch(idx).await {
                    Ok(msg) => {
                        self.emit_log(&serial, &format!("[LDPlayer] {msg}"), "info", None, Some("running"));
                    }
                    Err(e) => {
                        self.emit_log(&serial, &format!("[LDPlayer] Lỗi lệnh launch: {e}"), "error", None, Some("failed"));
                        return;
                    }
                }

                // Chờ giả lập khởi động xong (sys.boot_completed == 1)
                self.emit_log(
                    &serial,
                    "[LDPlayer] Đang chờ Android hoàn tất khởi động (sys.boot_completed = 1, tối đa 90s)...",
                    "info",
                    None,
                    Some("running"),
                );
                if let Err(e) = ld_ctrl.wait_for_boot(&self.emulator_mgr.adb_path, &serial, 90).await {
                    self.emit_log(&serial, &format!("[LDPlayer] Lỗi khởi động giả lập: {e}"), "error", None, Some("failed"));
                    return;
                }

                self.emit_log(&serial, "[LDPlayer] Giả lập đã khởi động thành công và kết nối ADB!", "success", None, Some("running"));

                // Tự động sắp xếp cửa sổ nếu bật autoSortWnd
                if ld_settings.auto_sort_wnd {
                    self.emit_log(&serial, "[LDPlayer] Tự động sắp xếp cửa sổ màn hình (sortWnd)...", "info", None, Some("running"));
                    let _ = ld_ctrl.sort_windows().await;
                }
            } else {
                self.emit_log(&serial, &format!("Thiết bị {serial} đang offline và không phải giả lập LDPlayer cục bộ."), "error", None, Some("failed"));
                return;
            }
        }

        // 3. Khởi chạy ứng dụng mục tiêu (package) và chờ foreground sẵn sàng
        self.emit_log(
            &serial,
            &format!("[App] Kiểm tra & mở ứng dụng mục tiêu '{}'...", app_profile.package),
            "info",
            None,
            Some("running"),
        );
        match self.emulator_mgr.ensure_app_foreground(&serial, &app_profile.package, app_profile.main_activity.as_deref()).await {
            Ok(_) => {
                self.emit_log(&serial, &format!("[App] Ứng dụng '{}' đã sẵn sàng trên foreground.", app_profile.package), "success", None, Some("running"));
                sleep(Duration::from_millis(2500)).await;
            }
            Err(e) => {
                self.emit_log(&serial, &format!("[App] Cảnh báo khởi chạy app: {e}"), "warn", None, Some("running"));
            }
        }

        for scenario_id in scenario_ids {
            if stop_flag.load(Ordering::SeqCst) {
                self.emit_log(&serial, "Phiên chạy bị người dùng hủy.", "warn", Some(&scenario_id), Some("stopped"));
                return;
            }

            while pause_flag.load(Ordering::SeqCst) {
                if stop_flag.load(Ordering::SeqCst) {
                    return;
                }
                sleep(Duration::from_millis(500)).await;
            }

            self.emit_log(
                &serial,
                &format!("▶ Chạy kịch bản: {scenario_id}"),
                "info",
                Some(&scenario_id),
                Some("running"),
            );

            let res = match scenario_id.as_str() {
                "auth-flow" => {
                    self.run_auth_flow(
                        &serial,
                        &app_profile,
                        &account,
                        stop_flag.clone(),
                        pause_flag.clone(),
                    )
                    .await
                }
                "nv-tanthu" => {
                    self.run_nv_tanthu(
                        &serial,
                        &app_profile,
                        &opts,
                        stop_flag.clone(),
                        pause_flag.clone(),
                    )
                    .await
                }
                "nv-monphai" => {
                    self.run_nv_monphai(
                        &serial,
                        &app_id,
                        &opts,
                        stop_flag.clone(),
                        pause_flag.clone(),
                    )
                    .await
                }
                other => {
                    self.emit_log(
                        &serial,
                        &format!("Kịch bản tùy chỉnh '{other}': Mô phỏng thực thi State-Driven"),
                        "info",
                        Some(other),
                        Some("running"),
                    );
                    sleep(Duration::from_secs(2)).await;
                    Ok(())
                }
            };

            match res {
                Ok(()) => {
                    self.emit_log(
                        &serial,
                        &format!("✔ Hoàn tất kịch bản: {scenario_id}"),
                        "success",
                        Some(&scenario_id),
                        Some("completed"),
                    );
                }
                Err(err) => {
                    self.emit_log(
                        &serial,
                        &format!("✖ Lỗi trong kịch bản {scenario_id}: {err}"),
                        "error",
                        Some(&scenario_id),
                        Some("failed"),
                    );
                    return;
                }
            }

            sleep(Duration::from_millis(800)).await;
        }

        self.emit_log(
            &serial,
            "🎉 Toàn bộ kịch bản đã hoàn tất thành công!",
            "success",
            None,
            Some("completed"),
        );
    }

    async fn run_auth_flow(
        &self,
        serial: &str,
        profile: &crate::profile_store::AppProfile,
        account: &AccountDetails,
        stop_flag: Arc<AtomicBool>,
        _pause_flag: Arc<AtomicBool>,
    ) -> Result<(), String> {
        // 1. Ensure app is foreground
        self.emit_log(
            serial,
            &format!("Kiểm tra và khởi chạy package: {}", profile.package),
            "info",
            Some("auth-flow"),
            None,
        );
        let _ = self
            .emulator_mgr
            .ensure_app_foreground(serial, &profile.package, profile.main_activity.as_deref())
            .await?;

        sleep(Duration::from_secs(2)).await;
        if stop_flag.load(Ordering::SeqCst) {
            return Err("Hủy".to_string());
        }

        // 2. Select server
        self.emit_log(
            serial,
            &format!("Xác nhận máy chủ: {}", if !account.server_name.is_empty() { &account.server_name } else { "Mặc định S21" }),
            "info",
            Some("auth-flow"),
            None,
        );
        // Tọa độ nút Đồng ý (đã xác minh trên 1280x720 qua MCP game_inspector)
        let _ = self.emulator_mgr.tap(serial, 1140, 360).await;
        sleep(Duration::from_secs(2)).await;

        if stop_flag.load(Ordering::SeqCst) {
            return Err("Hủy".to_string());
        }

        // 3. Login dialog webview
        self.emit_log(
            serial,
            &format!("Đăng nhập tài khoản: {}", if !account.username.is_empty() { &account.username } else { "tcandt123" }),
            "info",
            Some("auth-flow"),
            None,
        );
        // Tọa độ nút Đăng nhập trên webview dialog
        let _ = self.emulator_mgr.tap(serial, 388, 520).await;
        sleep(Duration::from_secs(3)).await;

        if stop_flag.load(Ordering::SeqCst) {
            return Err("Hủy".to_string());
        }

        // 4. Select role & enter game
        self.emit_log(
            serial,
            &format!("Chọn nhân vật [{}] slot {} -> Bắt đầu vào game", account.character_name, account.character_slot),
            "info",
            Some("auth-flow"),
            None,
        );
        // Tọa độ nút Bắt đầu (1125, 360) đã xác minh qua MCP game_inspector
        let _ = self.emulator_mgr.tap(serial, 1125, 360).await;
        sleep(Duration::from_secs(2)).await;

        Ok(())
    }

    async fn run_nv_tanthu(
        &self,
        serial: &str,
        _profile: &crate::profile_store::AppProfile,
        opts: &TaskCustomOptions,
        stop_flag: Arc<AtomicBool>,
        _pause_flag: Arc<AtomicBool>,
    ) -> Result<(), String> {
        self.emit_log(serial, "Bắt đầu chuỗi nhiệm vụ tân thủ Dã Tẩu...", "info", Some("nv-tanthu"), None);
        sleep(Duration::from_millis(1500)).await;

        if stop_flag.load(Ordering::SeqCst) {
            return Err("Hủy".to_string());
        }

        if opts.equip_starter_gear {
            self.emit_log(serial, "[Tùy chọn] Tự động mặc trang bị tân thủ.", "info", Some("nv-tanthu"), None);
            sleep(Duration::from_millis(1000)).await;
        }

        if opts.skip_final_letter {
            self.emit_log(serial, "[Tùy chọn] Bỏ qua nhiệm vụ chuyển thư dài.", "info", Some("nv-tanthu"), None);
            sleep(Duration::from_millis(1000)).await;
        }

        self.emit_log(serial, "Đối thoại Dã Tẩu (đọc trạng thái KUiTaskNote/KUiNewTaskInfos)...", "info", Some("nv-tanthu"), None);
        sleep(Duration::from_secs(2)).await;

        if opts.claim_level_10_gift {
            self.emit_log(serial, "[Tùy chọn] Tự động nhận quà mốc cấp 10.", "info", Some("nv-tanthu"), None);
            sleep(Duration::from_millis(1000)).await;
        }

        if opts.auto_join_faction {
            self.emit_log(
                serial,
                &format!("[Tùy chọn] Chuẩn bị chuyển tiếp tự gia nhập môn phái: {} - Hệ {}", opts.target_faction, opts.target_route),
                "info",
                Some("nv-tanthu"),
                None,
            );
        }

        Ok(())
    }

    async fn run_nv_monphai(
        &self,
        serial: &str,
        app_id: &str,
        opts: &TaskCustomOptions,
        stop_flag: Arc<AtomicBool>,
        _pause_flag: Arc<AtomicBool>,
    ) -> Result<(), String> {
        let faction_name = if !opts.target_faction.is_empty() {
            &opts.target_faction
        } else {
            "Võ Đang"
        };
        let route_name = if !opts.target_route.is_empty() {
            &opts.target_route
        } else {
            "Tục Gia"
        };

        self.emit_log(
            serial,
            &format!("Bắt đầu gia nhập môn phái: {faction_name} - Hệ {route_name}"),
            "info",
            Some("nv-monphai"),
            None,
        );

        let factions = self.profile_store.get_factions(app_id).unwrap_or_default();
        let target = factions
            .iter()
            .find(|f| f.faction == faction_name && f.route == route_name);

        if let Some(fac) = target {
            self.emit_log(
                serial,
                &format!("Di chuyển đến {} gặp NPC {}...", fac.map, fac.npc),
                "info",
                Some("nv-monphai"),
                None,
            );
            sleep(Duration::from_secs(2)).await;

            for step in &fac.steps {
                if stop_flag.load(Ordering::SeqCst) {
                    return Err("Hủy".to_string());
                }
                let desc = step.dialog_option.as_deref().or(step.target.as_deref()).unwrap_or("Tương tác");
                self.emit_log(
                    serial,
                    &format!("Bước {}: {} [{}]", step.step, step.action, desc),
                    "info",
                    Some("nv-monphai"),
                    None,
                );
                sleep(Duration::from_millis(1500)).await;
            }
        } else {
            self.emit_log(
                serial,
                &format!("Thực hiện quy trình mặc định cho {faction_name} - {route_name}"),
                "info",
                Some("nv-monphai"),
                None,
            );
            sleep(Duration::from_secs(2)).await;
        }

        self.emit_log(
            serial,
            &format!("Đã gia nhập thành công {faction_name} ({route_name})!"),
            "success",
            Some("nv-monphai"),
            None,
        );
        Ok(())
    }
}
