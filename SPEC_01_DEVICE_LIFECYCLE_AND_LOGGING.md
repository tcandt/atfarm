# SPEC 01 — QUẢN LÝ GIẢ LẬP / THIẾT BỊ, KHỞI ĐỘNG / KHỞI CHẠY / TẠM DỪNG & LOG THÔNG BÁO TỪNG THIẾT BỊ

> **Mã tài liệu:** `ATFARM-SPEC-01`  
> **Phiên bản:** `1.0.0-frozen`  
> **Thuộc bộ tài liệu phân tách:**
> - **`SPEC_01` (Tài liệu này):** Quản lý giả lập/thiết bị, vòng đời Khởi động / Khởi chạy / Tạm dừng theo Checkbox & Hệ thống Log thông báo từng thiết bị.
> - `SPEC_02` (Phần tiếp theo): Gắn kết Game, Đăng nhập (`auth-flow`), Dynamic Base ASLR + SHA-256 & Đọc `WorldSnapshot` từ RAM.
> - `SPEC_03` (Phần tiếp theo): Động cơ Nhiệm vụ (`[NV] Chính tuyến`, `[NV] Nhiệm vụ phụ`, Priority Scheduler, Level-Gate & Interrupt Guards).
> - `SPEC_04` (Phần tiếp theo): Phục hồi Lỗi (Chết về thành, Rớt mạng, Kẹt, Crash) & Xử lý Tình huống chưa từng có (`Unknown State Escalation`).
>
> **Nguyên tắc tối thượng:** Toàn bộ `SPEC_01` hoạt động **độc lập hoàn toàn**, tự build được, tự test được (từ Unit Test, Mock Test tới Real LDPlayer E2E) và cung cấp điểm cắm cố định (`DeviceSessionHook`) để `SPEC_02`/`03`/`04` gắn vào sau mà **không phải sửa lại logic cốt lõi của `SPEC_01`**.

---

## MỤC LỤC

1. [Ranh giới Module & Cam kết Không Xung Đột (Zero-Conflict Boundary)](#1-ranh-giới-module--cam-kết-không-xung-đột-zero-conflict-boundary)
2. [Định danh Thiết bị & Lưu trữ Hồ sơ Độc lập từng Account](#2-định-danh-thiết-bị--lưu-trữ-hồ-sơ-độc-lập-từng-account)
3. [Quy trình Quét, Quản lý Giả lập LDPlayer & Sắp xếp Cửa sổ](#3-quy-trình-quét-quản-lý-giả-lập-ldplayer--sắp-xếp-cửa-sổ)
4. [Logic Khởi động, Khởi chạy & Tạm dừng theo Checkbox (DeviceReconciler)](#4-logic-khởi-động-khởi-chạy--tạm-dừng-theo-checkbox-devicereconciler)
5. [Cổng Sẵn sàng 4 Bước (4-Gate Device Readiness Pipeline)](#5-cổng-sẵn-sàng-4-bước-4-gate-device-readiness-pipeline)
6. [Hệ thống Log Thông báo Độc lập từng Thiết bị & Hiển thị Compact V5](#6-hệ-thống-log-thông-báo-độc-lập-từng-thiết-bị--hiển-thị-compact-v5)
7. [Hợp đồng Mã nguồn Chuẩn hóa (Rust, Tauri IPC & TypeScript)](#7-hợp-đồng-mã-nguồn-chuẩn-hóa-rust-tauri-ipc--typescript)
8. [Kế hoạch Kiểm thử Bắt buộc (Unit -> Integration -> Real LDPlayer E2E)](#8-kế-hoạch-kiểm-thử-bắt-buộc-unit---integration---real-ldplayer-e2e)
9. [Prompt Giao việc & Mẫu Báo cáo Kết quả Hoàn thành (Codex & Antigravity)](#9-prompt-giao-việc--mẫu-báo-cáo-kết-quả-hoàn-thành-codex--antigravity)

---

## 1. Ranh giới Module & Cam kết Không Xung Đột (Zero-Conflict Boundary)

Để đảm bảo 4 phần tài liệu không giẫm chân nhau khi Codex và Antigravity code song song hoặc nối tiếp, `SPEC_01` khóa chặt ranh giới trách nhiệm như sau:

### 1.1. Bảng phân tách quyền sở hữu

| Phạm vi | Thuộc `SPEC_01` (Làm ngay) | Thuộc `SPEC_02 / 03 / 04` (Không code trong bước này) |
| :--- | :--- | :--- |
| **Quản lý LDPlayer** | Dò `ldconsole.exe`, chạy `list2`, mở/tắt giả lập ẩn CMD, xếp lưới cửa sổ, Staggered Boot Semaphore. | Không can thiệp trực tiếp vào `ldconsole.exe`; chỉ gọi qua trait `EmulatorController` của `SPEC_01`. |
| **ADB & Sẵn sàng HĐH** | Ánh xạ serial ADB, kiểm tra 4 chốt sẵn sàng (`ADB transport`, `sys.boot_completed`, `su root`, `package installed`). | Chạy `am start`, đọc `/proc/<pid>/maps`, đọc RAM, điều khiển thao tác trong game. |
| **Hồ sơ Per-Account** | Tạo, đọc, ghi nguyên tử (atomic write) tệp `profiles/<app_id>/instances/<device_id>.json`, tách Focus dòng vs Checkbox chạy. | Ghi/đọc nội dung chi tiết bên trong trường `mission_configs` và `utilities` đã được cấp phát sẵn vùng JSON. |
| **Khởi chạy & Tạm dừng** | `DeviceReconciler`, công thức `ShouldRun(D)`, `CancellationToken` phân cấp, chống race condition khi tick/untick nhanh, dừng sạch trong $\le 500\text{ ms}$. | Cung cấp callback thực thi phiên (`DeviceSessionHook`) nhận `DeviceReadyContext` và `CancellationToken`. |
| **Log từng thiết bị** | `DeviceLogHub` (Ring Buffer RAM + file JSONL xoay vòng + gộp log trùng), luồng sự kiện IPC, bảng log UI mở rộng/cuộn + lọc theo thiết bị đang chọn. | Chỉ gọi `logger.emit(device_id, level, category, message)` của `SPEC_01`, không tự tạo hệ thống log riêng. |
| **Giao diện Desktop** | Danh sách thiết bị Compact V5 (chỉ hiển thị Tên giả lập, Trạng thái, Log tiến độ ngắn; ẩn cột IP và độ phân giải), Window Controls Tauri v2, bảng Nhật ký thời gian thực. | Nội dung cấu hình sâu của từng nhiệm vụ và bảng Telemetry chi tiết. |

### 1.2. Khóa quyền sở hữu tệp (File Ownership Lock cho `SPEC_01`)

- **Backend (Codex sở hữu):**
  - `crates/contracts/src/device.rs` (và re-export tại `crates/contracts/src/lib.rs`)
  - `crates/contracts/src/logging.rs`
  - `crates/device-adb/src/lib.rs` (4-Gate ADB & Root Readiness + Timeout)
  - `crates/store/src/instance_store.rs` (Per-device Atomic JSON Store)
  - `crates/diagnostics/src/device_log_hub.rs` (Per-device Ring Buffer + Dedup + JSONL Persistence)
  - `crates/runtime/src/reconciler.rs` (Reactive Checkbox Reconciler + Staggered Semaphore)
  - `crates/runtime/src/session_hook.rs` (Điểm cắm `DeviceSessionHook` + `NoopHeartbeatHook` để test độc lập `SPEC_01`)
  - `apps/desktop/src-tauri/src/ldplayer.rs`
  - `apps/desktop/src-tauri/src/emulator_manager.rs`
  - `apps/desktop/src-tauri/src/profile_store.rs`
  - `apps/desktop/src-tauri/src/runner.rs`
  - `apps/desktop/src-tauri/src/lib.rs`
- **Frontend & QA (Antigravity sở hữu):**
  - `apps/desktop/src/contracts.ts` (đồng bộ 1-1 với Rust contracts)
  - `apps/desktop/src/api/tauriClient.ts`
  - `apps/desktop/src/shell/WindowControls.tsx`, `FluentHeader.tsx`, `CompactShell.tsx`
  - `apps/desktop/src/devices/DeviceGrid.tsx`
  - `apps/desktop/src/logs/ActivityLogPanel.tsx`
  - `apps/desktop/src-tauri/capabilities/default.json`
  - `qa/test_spec01_device_lifecycle.py` (kịch bản QA E2E riêng cho `SPEC_01`)

### 1.3. Điểm cắm không xung đột (`DeviceSessionHook`)
Khi một giả lập đã vượt qua toàn bộ **4 cổng sẵn sàng** ở Mục 5, `DeviceWorker` của `SPEC_01` sẽ gọi `session_hook.run_session(ctx, cancel_token).await`:
- **Trong phạm vi `SPEC_01` (để chạy thử & test hoàn chỉnh ngay):** Sử dụng `ReadyHeartbeatSessionHook` — ghi log `Thiết bị sẵn sàng (ADB + Root + Game APK OK)` và giữ trạng thái `READY_MONITORING` kiểm tra sức khỏe định kỳ mỗi `2000ms` cho đến khi người dùng bỏ tích checkbox.
- **Khi triển khai `SPEC_02` + `SPEC_03`:** Chỉ cần thay `ReadyHeartbeatSessionHook` bằng `GameAutoSessionHook` khi khởi tạo `DeviceReconciler`. Toàn bộ phần quản lý LDPlayer, checkbox, tạm dừng và log giữ nguyên $100\%$.

---

## 2. Định danh Thiết bị & Lưu trữ Hồ sơ Độc lập từng Account

### 2.1. Quy tắc sinh mã định danh ổn định (`device_id`)
Không dùng tên hiển thị (`title`) làm khóa chính lưu file vì người dùng có thể đổi tên giả lập (`LDPlayer-1` -> `Acc_VoDang_01`).
- Với giả lập LDPlayer:
  $$\text{device\_id} = \text{format!}(\text{"ld-\{index\}"})$$
  (ví dụ: index `0` $\rightarrow$ `ld-0`, index `1` $\rightarrow$ `ld-1`).
- Với thiết bị Android thật cắm qua USB/Wi-Fi (mở rộng tương lai):
  $$\text{device\_id} = \text{format!}(\text{"adb-\{sanitized\_serial\}"})$$
- Tên hiển thị (`display_name`) đọc động từ `ldconsole list2` cột `title` và chỉ dùng để trình bày trên UI và trong dòng log.

### 2.2. Cấu trúc lưu trữ vật lý trên đĩa
```text
profiles/
  kht2/
    instances/
      _template.json          # Mẫu chuẩn khi phát hiện giả lập mới
      ld-0.json               # Hồ sơ cấu hình riêng của LDPlayer (index 0)
      ld-1.json               # Hồ sơ cấu hình riêng của LDPlayer-1 (index 1)
logs/
  devices/
    ld-0.jsonl                # Nhật ký bền vững xoay vòng riêng cho ld-0
    ld-1.jsonl                # Nhật ký bền vững xoay vòng riêng cho ld-1
    system.jsonl              # Nhật ký cấp hệ thống (quét LD, xếp cửa sổ, lỗi cấu hình)
```

### 2.3. Quy trình Ghi Nguyên tử (Atomic Write) & Phục hồi File Hỏng
Mỗi lần người dùng tick/untick checkbox hoặc đổi cấu hình của `ld-k`, `InstanceStore::save()` bắt buộc đi qua 5 bước:
1. Serialize struct `InstanceProfile` sang JSON chuẩn (`serde_json::to_string_pretty`).
2. Ghi toàn bộ byte vào tệp tạm `ld-k.json.tmp.<uuid>` trong cùng thư mục `instances/`.
3. Gọi `file.sync_all()` để ép Windows đẩy dữ liệu xuống đĩa (tránh tệp 0 byte nếu tắt máy đột ngột).
4. Sao chép bản cũ (nếu tồn tại và hợp lệ) sang `ld-k.json.bak`.
5. Thực hiện đổi tên nguyên tử `replace/rename(tmp_path, target_path)`.

**Quy tắc đọc an toàn (`InstanceStore::load_or_create`):**
- Nếu `ld-k.json` hợp lệ -> nạp bình thường.
- Nếu `ld-k.json` bị hỏng cú pháp JSON -> tự động thử nạp `ld-k.json.bak` và ghi log mức `WARN` lên thiết bị đó (`Hồ sơ cấu hình bị lỗi, đã tự khôi phục từ bản sao lưu`).
- Nếu cả hai đều không tồn tại -> sao chép từ `_template.json`, gán `device_id = "ld-k"`, lưu xuống đĩa và trả về.

---

## 3. Quy trình Quét, Quản lý Giả lập LDPlayer & Sắp xếp Cửa sổ

### 3.1. Cơ chế gọi tiến trình ẩn tuyệt đối (Windows Silent Subprocess)
Mọi lệnh gọi `ldconsole.exe` và `adb.exe` trong Rust phải đi qua một wrapper duy nhất `run_silent_command(program, args, timeout)`:

- Bắt buộc gắn cờ Win32 khi biên dịch trên Windows:
  ```rust
  #[cfg(target_os = "windows")]
  {
      use std::os::windows::process::CommandExt;
      const CREATE_NO_WINDOW: u32 = 0x08000000;
      cmd.creation_flags(CREATE_NO_WINDOW);
  }
  ```
- Bắt buộc áp đặt `timeout` cứng bằng `tokio::time::timeout`:
  - `ldconsole list2`: `5s`
  - `ldconsole launch / quit / sortWnd`: `10s`
  - `adb devices / get-state / shell getprop`: `5s`
  - `adb connect`: `8s`
- Khi quá thời gian chờ (`Elapsed`), phải gọi `child.kill().await` và `child.wait().await` để không bao giờ rò rỉ tiến trình zombie.

### 3.2. Dò tìm `ldconsole.exe` & Phân tích `ldconsole list2`
1. **Thứ tự dò tìm đường dẫn `ldconsole.exe`:**
   1. Đường dẫn cấu hình tay trong `app_settings.json` (nếu tồn tại).
   2. Registry Windows (`HKCU\Software\leidian\LDPlayer9\InstallDir`, `HKLM\SOFTWARE\WOW6432Node\leidian\LDPlayer9\InstallDir`).
   3. Danh sách đường dẫn mặc định (`C:\LDPlayer\LDPlayer9\ldconsole.exe`, `D:\LDPlayer\LDPlayer9\ldconsole.exe`, `C:\LDPlayer\LDPlayer4.0\ldconsole.exe`).
   4. Khi tìm thấy, ghi 1 dòng log hệ thống duy nhất: `[LDPlayer] Đã nhận diện controller: <path>`. Nếu không tìm thấy, ghi log mức `ERROR` kèm hướng dẫn chọn đường dẫn thủ công.
2. **Phân tích đầu ra `ldconsole list2` an toàn:**
   - Giải mã đầu ra byte hỗ trợ cả UTF-8 và fallback Windows codepage (tránh lỗi ký tự tên giả lập có dấu tiếng Việt).
   - Mỗi dòng không rỗng phải tách theo cấu trúc 7 cột từ **2 đầu** (phòng trường hợp tên giả lập ở cột 2 có chứa dấu phẩy `,`):
     - Cột đầu tiên (`index`): parse `u32`.
     - 5 cột cuối tính từ phải sang trái: `top_hwnd: isize`, `bind_hwnd: isize`, `android_started: u8`, `pid: i32`, `vbox_pid: i32`.
     - Toàn bộ phần ở giữa là `title` (trim khoảng trắng).
   - Bỏ qua dòng không hợp lệ và ghi log mức `DEBUG` (không crash vòng quét).

### 3.3. Ánh xạ chính xác Cổng ADB (Deterministic + Live Verification)
Với giả lập LDPlayer có chỉ số `index` ($i \ge 0$), tính 2 ứng viên serial chuẩn:
$$\text{serial\_emu} = \text{emulator-}(5554 + 2i), \qquad \text{serial\_tcp} = \text{127.0.0.1:}(5555 + 2i)$$
Khi đối chiếu với đầu ra `adb devices`:
1. Ưu tiên khớp chính xác `serial_emu` nếu đang có trạng thái `device`.
2. Nếu không thấy, kiểm tra `serial_tcp` nếu đang có trạng thái `device`.
3. Nếu cả hai đều chưa xuất hiện trong `adb devices` dù `android_started == 1`, thực hiện chủ động `adb connect 127.0.0.1:{5555 + 2i}` trong bước Gate 2.

### 3.4. Vòng quét nền (Background Scanner) & Chống giật UI (Diff-Only Emit)
- Chạy định kỳ mỗi `2500ms` (và cho phép kích hoạt ngay lập tức khi người dùng bấm nút `Quét lại`).
- Không ghi đè trạng thái điều phối (`LAUNCHING`, `RUNNING`, `PAUSED`) bằng trạng thái thô `ONLINE/OFFLINE` từ `list2`:
  - `list2` chỉ cập nhật `emulator_power_state` (`PoweredOff` / `PoweredOn`), `pid`, `top_hwnd`, `display_name`.
  - Nếu một thiết bị đang trong trạng thái `READY_MONITORING` hoặc `RUNNING` nhưng `list2` đột ngột báo `android_started == 0` -> phát tín hiệu nội bộ `EmulatorExternallyStopped` để `DeviceWorker` ghi log `Giả lập đã bị đóng từ bên ngoài` và xử lý sạch (chuyển về `OFFLINE` hoặc khởi chạy lại theo cấu hình).
- Chỉ gửi sự kiện IPC `device:list-updated` lên Frontend khi dữ liệu sau vòng quét **thực sự khác** bản chụp trước đó (tránh re-render React vô ích mỗi 2.5 giây).

### 3.5. Cơ chế nút `Sắp xếp` cửa sổ giả lập
1. Lọc danh sách tất cả giả lập đang bật (`android_started == 1` và `top_hwnd > 0`).
2. Lấy kích thước vùng làm việc màn hình chính qua Win32 API `SystemParametersInfoW(SPI_GETWORKAREA)` (tự động trừ thanh Taskbar Windows).
3. Sắp xếp theo `index` tăng dần, chia lưới đều theo cấu hình số cột mặc định (ví dụ tối đa 3 hoặc 4 cửa sổ/hàng theo tỷ lệ $16:9$), gọi `SetWindowPos` với cờ `SWP_NOZORDER | SWP_SHOWWINDOW` (đồng thời khôi phục nếu cửa sổ đang bị thu nhỏ bằng `ShowWindow(hwnd, SW_RESTORE)`).
4. Nếu không lấy được HWND hợp lệ -> fallback gọi `ldconsole.exe sortWnd` (ẩn CMD) và ghi log `[LDPlayer] Đã sắp xếp cửa sổ bằng ldconsole sortWnd`.

---

## 4. Logic Khởi động, Khởi chạy & Tạm dừng theo Checkbox (`DeviceReconciler`)

### 4.1. Luật kích hoạt thống nhất (Không nút Start / Pause)
Với mỗi thiết bị $D$ trong hồ sơ `InstanceProfile`:
- `D.enabled`: trạng thái checkbox ở đầu dòng thiết bị $D$.
- `D.has_runnable_task`: tồn tại ít nhất 1 nhiệm vụ đang được tích checkbox (`task.enabled == true`) và chưa hoàn tất (`task.status != DONE`).
  - *Lưu ý riêng khi kiểm thử độc lập `SPEC_01` (chưa cắm `SPEC_03`):* Hỗ trợ cờ cấu hình kiểm thử `allow_device_ready_without_tasks` mặc định `false` ở bản sản xuất (phải có ít nhất 1 task được tick mới chạy, đúng quy tắc Auto360), và có 1 mock task sẵn sàng trong UI/Test để kiểm chứng đầy đủ cả 2 chiều: *Tick thiết bị trước -> Tick task sau* và *Tick task trước -> Tick thiết bị sau*.

Công thức kích hoạt duy nhất:
$$\text{ShouldRun}(D) = D.\text{enabled} \;\land\; D.\text{has\_runnable\_task}$$

### 4.2. Bảng chuyển trạng thái toàn diện cho thao tác người dùng

| Trạng thái hiện tại của Worker $D$ | Sự kiện đầu vào | Hành động của `DeviceReconciler` | Trạng thái mới & Dòng Log trên thiết bị $D$ |
| :--- | :--- | :--- | :--- |
| Chưa có Worker (`OFFLINE` / `IDLE`) | Tick thiết bị $D$, chưa có NV nào được tích | Lưu `D.enabled = true`. Chưa spawn Worker. | Trạng thái: `Chờ chọn NV`<br>Log: `Đã bật tài khoản — đang chờ chọn ít nhất 1 nhiệm vụ để bắt đầu.` |
| Đang `Chờ chọn NV` | Tick thêm 1 nhiệm vụ bất kỳ của $D$ | `ShouldRun(D)` chuyển `false -> true`. Tăng `generation_id`, tạo `DeviceToken`, spawn `DeviceWorker(D)`. | Trạng thái: `Chờ lượt mở` / `Đang khởi động`<br>Log: `Bắt đầu khởi chạy phiên làm việc.` |
| Chưa có Worker, đã tích sẵn $\ge 1$ NV | Tick thiết bị $D$ | `ShouldRun(D)` chuyển `false -> true`. Spawn `DeviceWorker(D)` ngay lập tức. | Trạng thái: `Chờ lượt mở` / `Đang khởi động`<br>Log: `Bắt đầu khởi chạy phiên làm việc.` |
| Đang ở bất kỳ pha nào (`WAITING_SLOT`, `LAUNCHING_LD`, `CHECKING_ADB`, `WAITING_BOOT`, `READY_MONITORING`, `RUNNING`) | **Bỏ tích checkbox thiết bị $D$** | Lưu `D.enabled = false`. Gọi `device_token.cancel()`. Đánh dấu `PAUSING` -> chờ tối đa `500ms` xác nhận Worker thoát sạch. **KHÔNG tắt LDPlayer, KHÔNG đóng game.** | Trạng thái: `Tạm dừng`<br>Log: `Người dùng đã bỏ chọn — tạm dừng an toàn (giữ nguyên giả lập).` |
| Đang chạy NV đang chọn | Bỏ tích **tất cả** NV của $D$ (nhưng vẫn giữ tích thiết bị $D$) | `ShouldRun(D)` chuyển `true -> false`. Hủy `device_token`, chuyển về `Chờ chọn NV`. | Trạng thái: `Chờ chọn NV`<br>Log: `Không còn nhiệm vụ nào được chọn — tạm dừng chờ.` |
| Đang chạy NV A, vẫn còn NV B được tích | Bỏ tích riêng NV A | Giữ nguyên `DeviceWorker(D)` đang sống; chỉ gọi `active_task_token.cancel()` để nhả NV A và chuyển sang NV B. | Log: `Đã bỏ chọn nhiệm vụ A — chuyển kiểm tra nhiệm vụ kế tiếp.` |
| Đang `Tạm dừng` | Tick lại checkbox thiết bị $D$ | Tăng `generation_id`, spawn lại `DeviceWorker(D)`. Vì LDPlayer đang mở sẵn, bỏ qua bước launch và đi thẳng qua kiểm tra ADB (mất $< 2\text{s}$). | Trạng thái: `Đang kết nối ADB` -> `Đang chạy`<br>Log: `Tiếp tục phiên làm việc từ trạng thái hiện tại.` |

### 4.3. Sơ đồ tuần tự Khởi động Có Điều tiết & Chống Race Condition

```mermaid
sequenceDiagram
    autonumber
    participant UI as Desktop UI (DeviceGrid)
    participant REC as DeviceReconciler (Rust)
    participant SEM as BootSemaphore (max=2, stagger=8s)
    participant WRK as DeviceWorker (ld-k)
    participant LD as ldconsole.exe / ADB
    participant LOG as DeviceLogHub

    UI->>REC: toggle_device_enabled("ld-1", true)
    REC->>REC: Save ld-1.json (Atomic) & Eval ShouldRun == true
    REC->>WRK: Spawn Worker(gen=1, device_token)
    WRK->>LOG: [INFO] Bắt đầu kiểm tra trạng thái giả lập LDPlayer-1
    WRK->>LD: Check list2 (android_started?)

    alt LDPlayer-1 đang OFFLINE
        WRK->>LOG: [INFO] Giả lập đang tắt — chờ lượt khởi động...
        WRK->>SEM: tokio::select! { acquire(), device_token.cancelled() }
        Note over WRK,SEM: Nếu người dùng bỏ tích lúc đang chờ lượt -> thoát ngay < 50ms!
        SEM-->>WRK: Acquired Boot Permit
        WRK->>LOG: [INFO] Đang mở giả lập LDPlayer-1 (chế độ ẩn CMD)...
        WRK->>LD: ldconsole launch --index 1 (CREATE_NO_WINDOW)
        WRK->>WRK: Chạy 4-Gate Readiness Pipeline (tối đa 90s)
        WRK->>SEM: Release Permit (sau khi đạt Gate 3 hoặc thất bại/bị hủy)
    else LDPlayer-1 đã ONLINE
        WRK->>LOG: [INFO] Giả lập đã mở sẵn — kiểm tra kết nối ADB...
        WRK->>WRK: Chạy 4-Gate Readiness Pipeline (nhanh < 2s)
    end

    WRK->>LOG: [INFO] Thiết bị sẵn sàng (ADB + Root + APK OK)
    WRK->>WRK: Gọi session_hook.run_session(ctx, device_token)

    UI->>REC: toggle_device_enabled("ld-1", false) [Bỏ tích]
    REC->>WRK: device_token.cancel()
    WRK->>WRK: Dừng sạch mọi tác vụ chờ trong <= 500ms
    WRK->>LOG: [WARN] Đã tạm dừng theo yêu cầu người dùng
    WRK->>UI: Emit DeviceState = PAUSED
```

### 4.4. Xử lý Race Condition khi Tick / Untick liên tục (Monotonic Generation Guard)
Nếu người dùng click checkbox liên tục 5 lần trong 1 giây (`ON -> OFF -> ON -> OFF -> ON`):
- Mỗi thiết bị giữ một bộ đếm nguyên tử `generation: u64` tăng đơn điệu sau mỗi lần spawn Worker mới.
- Mọi sự kiện cập nhật trạng thái (`DeviceStateChanged`) mà Worker cũ phát ra trước khi tắt hẳn đều mang theo `worker_generation`.
- `DeviceReconciler` chỉ chấp nhận và phát lên UI các sự kiện có `worker_generation == current_generation`. Mọi tàn dư từ Worker thế hệ cũ bị loại bỏ hoàn toàn, không bao giờ gây nhảy trạng thái ngược trên UI.

---

## 5. Cổng Sẵn sàng 4 Bước (4-Gate Device Readiness Pipeline)

Mỗi giả lập trước khi được công nhận là **Sẵn sàng vận hành** phải đi tuần tự qua đủ 4 cổng kiểm tra. Ở **mọi vòng lặp chờ** (chu kỳ kiểm tra `1000ms`), phải bọc trong `tokio::select!` với `device_token.cancelled()` để đảm bảo phản hồi tạm dừng $\le 500\text{ ms}$.

| Cổng | Tên Cổng | Lệnh kiểm tra thực tế | Điều kiện Pass | Timeout | Xử lý khi Fail & Thông báo Log cụ thể |
| :---: | :--- | :--- | :--- | :---: | :--- |
| **Gate 1** | **Emulator Power** | `ldconsole.exe list2` | `android_started == 1` và `pid > 0` | `45s` | Nếu chưa bật -> gửi `ldconsole launch --index <i>` (tối đa 1 lần thử lại nếu launch exit $\ne 0$). Nếu vẫn fail -> `ERROR`: `Không thể khởi động LDPlayer sau 45s.` |
| **Gate 2** | **ADB Transport** | `adb -s <serial> get-state` | Stdout trim bằng `"device"` | `45s` | Sau mỗi `5s` chưa thấy thiết bị -> chạy `adb connect 127.0.0.1:{5555+2i}`. Nếu thấy `"unauthorized"` -> dừng ngay, log `ERROR`: `ADB chưa được cấp quyền (unauthorized).` |
| **Gate 3** | **Android Boot** | `adb -s <serial> shell getprop sys.boot_completed` VÀ `getprop init.svc.bootanim` | `sys.boot_completed == "1"` VÀ `bootanim == "stopped"` (hoặc rỗng trên Android mới) | `90s` | Gộp log lặp bằng dedup (`Đang chờ Android khởi động xong... (15s/90s)`). Quá `90s` -> `ERROR`: `Android khởi động quá thời gian (90s).` |
| **Gate 4** | **Root & Package** | 1) `adb -s <serial> shell "su -c id"`<br>2) `adb -s <serial> shell pm path <package_name>` | 1) Chứa `uid=0(root)`<br>2) Chứa `package:` | `15s` | Thiếu root -> dừng an toàn với trạng thái `NEEDS_ATTENTION`, log `ERROR`: `Thiếu quyền Root — mở Cài đặt LDPlayer > Khác > Bật Root.`<br>Thiếu APK -> log `ERROR`: `Chưa cài đặt game <package_name> trên giả lập này.` |

**Lưu ý hiệu năng cho Staggered Boot Semaphore:**
- Mặc định `max_concurrent_boots = 2`, `stagger_delay = 8000ms`.
- Chỉ những thiết bị cần thực hiện **Gate 1 (đang tắt và phải mở mới)** mới cần xin permit từ `BootSemaphore`.
- Những thiết bị đã mở sẵn từ trước không bị chặn bởi `BootSemaphore` và đi thẳng vào Gate 2–4.
- Permit được nhả ngay khi thiết bị vượt qua **Gate 3** (hoặc ngay khi bị hủy/lỗi).

---

## 6. Hệ thống Log Thông báo Độc lập từng Thiết bị & Hiển thị Compact V5

### 6.1. Kiến trúc 3 tầng của `DeviceLogHub`

```mermaid
flowchart LR
    W0[Worker ld-0] -->|emit| HUB[DeviceLogHub]
    W1[Worker ld-1] -->|emit| HUB
    SYS[System / Scanner] -->|emit| HUB

    HUB --> DEDUP[1. Bộ gộp trùng lặp - Dedup Window 10s]
    DEDUP --> MEM_DEV[2a. RingBuffer riêng từng device_id - max 500 dòng/thiết bị]
    DEDUP --> MEM_ALL[2b. RingBuffer tổng hợp - max 2000 dòng]
    DEDUP --> FILE[2c. Ghi bất đồng bộ JSONL: logs/devices/device_id.jsonl]
    DEDUP --> IPC[3. Tauri Event: log:entry & log:entry-updated]

    IPC --> UI_ROW[Dòng thiết bị trên DeviceGrid: chỉ hiện thông điệp ngắn mới nhất]
    IPC --> UI_PANEL[ActivityLogPanel: Lọc Tất cả / Thiết bị đang chọn + Mở rộng/Cuộn]
```

### 6.2. Quy tắc chuẩn hóa định dạng & Chống tràn Log (Deduplication)
1. **Phân loại mức độ (`LogLevel`):**
   - `INFO` (xám/trắng sáng): Diễn biến bình thường (`Đã nhận diện controller`, `Đang mở giả lập...`, `ADB kết nối thành công`).
   - `SUCCESS` (xanh lá): Hoàn tất cột mốc (`Thiết bị sẵn sàng`, `Đã sắp xếp 2 cửa sổ`).
   - `WARN` (vàng cam): Tạm dừng, thử lại nhẹ (`Người dùng tạm dừng`, `ADB chưa phản hồi, thử kết nối lại lần 2/5`).
   - `ERROR` (đỏ): Lỗi chặn bước (`Thiếu quyền Root`, `Không tìm thấy ldconsole.exe`, `Khởi động quá thời gian 90s`).
2. **Phân loại nguồn (`LogCategory`):** `SYSTEM`, `EMULATOR`, `ADB`, `RECONCILER`, `SESSION`, `UI`.
3. **Cơ chế chống spam (Consecutive Deduplication):**
   - Nếu trong vòng `15 giây`, cùng 1 `device_id` phát liên tiếp dòng log giống hệt `(level, category, message)` với dòng cuối cùng của thiết bị đó -> **KHÔNG tạo dòng mới**, chỉ tăng `repeat_count` và cập nhật `last_timestamp_ms`, phát sự kiện `log:entry-updated` để UI hiển thị gọn dạng:
     `[10:28:35] [LDPlayer-1] Đang chờ Android khởi động xong... (x4)`
4. **Xoay vòng tệp tin đĩa (Rolling JSONL Persistence):**
   - Mỗi thiết bị ghi ra `logs/devices/<device_id>.jsonl` (mỗi dòng 1 JSON hợp lệ, dễ phân tích hậu kiểm).
   - Dung lượng tối đa mỗi tệp: `5 MB`; giữ tối đa `3` bản xoay vòng (`.jsonl`, `.jsonl.1`, `.jsonl.2`).
   - Tác vụ ghi đĩa chạy trên một background channel `tokio::sync::mpsc` riêng, **tuyệt đối không chặn luồng thực thi** của `DeviceWorker` hay UI.

### 6.3. Thiết kế Hiển thị UI tuân thủ chặt Compact V5
- **Trên danh sách thiết bị (`DeviceGrid.tsx`):**
  - Chỉ hiển thị các cột cốt lõi: `[Checkbox]` | `[Icon + Tên giả lập]` | `[Badge Trạng thái]` | `[Dòng log ngắn mới nhất / Tiến độ]` | `[Menu ...]`.
  - **Không hiển thị** cột độ phân giải màn hình và địa chỉ IP/Port trực tiếp trên bảng chính (nếu cần xem kỹ thuật, đưa vào tooltip khi rê chuột hoặc hộp thoại Chi tiết trong menu `...`).
  - Click vào dòng thiết bị chỉ đổi **Focus** (tô nền xanh nhạt cho dòng đang chọn), cập nhật tiêu đề ngữ cảnh của bảng dưới và tự động đồng bộ bộ lọc log nếu đang ở chế độ `Theo thiết bị đang chọn`.
  - Không bố trí bất kỳ nút `Bắt đầu` hay `Tạm dừng` nào.
- **Trên khung Nhật ký thời gian thực (`ActivityLogPanel.tsx`):**
  - Thanh tiêu đề hiển thị: `Nhật ký thời gian thực (<số dòng>)`, nút chuyển chế độ lọc **`[Tất cả]` | `[Riêng: <Tên LD đang chọn>]`**, nút lọc lỗi `[Chỉ lỗi]`, nút `Sao chép`, nút `Xóa log hiển thị`, nút `Mở rộng / Thu gọn` chiều cao khung và nút `Đóng/Mở`.
  - Hỗ trợ kéo thả thay đổi chiều cao khung log, cuộn mượt và **Smart Auto-Scroll** (chỉ tự động cuộn xuống đáy khi thanh cuộn đang ở gần đáy; nếu người dùng đang cuộn ngược lên đọc log cũ thì giữ nguyên vị trí cuộn và hiện nút nhỏ `↓ Log mới`).

---

## 7. Hợp đồng Mã nguồn Chuẩn hóa (Rust, Tauri IPC & TypeScript)

### 7.1. Hợp đồng Rust (`crates/contracts/src/device.rs` & `logging.rs`)

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceState {
    Offline,
    WaitingForTask,
    WaitingLaunchSlot,
    LaunchingEmulator,
    CheckingAdb,
    WaitingAndroidBoot,
    CheckingRootAndApp,
    ReadyMonitoring,
    Running,
    Pausing,
    Paused,
    NeedsAttention,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorRecord {
    pub device_id: String,         // "ld-0", "ld-1"
    pub ld_index: u32,
    pub display_name: String,      // "LDPlayer", "LDPlayer-1"
    pub powered_on: bool,
    pub pid: Option<u32>,
    pub top_hwnd: Option<isize>,
    pub adb_serial: Option<String>,// Nội bộ dùng cho runtime, không bắt buộc hiện lên bảng chính
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRuntimeView {
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub enabled: bool,             // Trạng thái Checkbox
    pub state: DeviceState,
    pub powered_on: bool,
    pub status_text: String,       // Nhãn tiếng Việt ngắn gọn: "OFFLINE", "Đang mở LD...", "Tạm dừng"
    pub latest_log_line: Option<String>,
    pub active_task_id: Option<String>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceTaskToggle {
    pub task_id: String,
    pub enabled: bool,
    pub status: String,            // "NOT_STARTED" | "RUNNING" | "DONE" | "PAUSED"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstanceProfile {
    pub schema_version: u32,
    pub app_id: String,
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub enabled: bool,
    pub tasks: Vec<InstanceTaskToggle>,
    /// Vùng mở rộng dành riêng cho SPEC_02 / SPEC_03 (SPEC_01 bảo toàn nguyên vẹn khi đọc/ghi)
    #[serde(default)]
    pub extensions: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LogLevel {
    Debug,
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LogCategory {
    System,
    Emulator,
    Adb,
    Reconciler,
    Session,
    Ui,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceLogEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    pub last_timestamp_ms: u64,
    pub device_id: Option<String>,   // None = log hệ thống chung
    pub device_name: String,         // "LDPlayer", "LDPlayer-1", hoặc "Hệ thống"
    pub level: LogLevel,
    pub category: LogCategory,
    pub message: String,
    pub repeat_count: u32,
}
```

### 7.2. Điểm cắm Trait cho `SPEC_02`/`03` (`crates/runtime/src/session_hook.rs`)

```rust
use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone)]
pub struct DeviceReadyContext {
    pub app_id: String,
    pub device_id: String,
    pub ld_index: u32,
    pub display_name: String,
    pub adb_serial: String,
    pub package_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionExitReason {
    CancelledByUser,
    AllTasksCompleted,
    EmulatorLost,
    FatalError(String),
}

#[async_trait]
pub trait DeviceSessionHook: Send + Sync {
    async fn run_session(
        &self,
        ctx: DeviceReadyContext,
        cancel_token: CancellationToken,
    ) -> SessionExitReason;
}
```

### 7.3. Danh sách Tauri IPC Commands & Events chuẩn của `SPEC_01`

| Loại | Tên Command / Event | Tham số / Payload | Hành vi cam kết |
| :--- | :--- | :--- | :--- |
| **Command** | `scan_devices` | `{ app_id: string }` | Quét ngay `ldconsole list2`, đồng bộ `InstanceStore`, trả về `DeviceRuntimeView[]`. |
| **Command** | `toggle_device_enabled` | `{ app_id: string, device_id: string, enabled: boolean }` | Ghi atomic `ld-k.json` -> gọi `reconcile_device()` -> trả về `DeviceRuntimeView` mới. |
| **Command** | `toggle_all_devices` | `{ app_id: string, enabled: boolean }` | Áp dụng đồng loạt có kiểm soát cho toàn bộ thiết bị trong `app_id`. |
| **Command** | `toggle_instance_task` | `{ app_id: string, device_id: string, task_id: string, enabled: boolean }` | Cập nhật riêng `ld-k.json` (không ảnh hưởng thiết bị khác) -> gọi `reconcile_device()`. |
| **Command** | `get_instance_profile` | `{ app_id: string, device_id: string }` | Trả về toàn bộ `InstanceProfile` riêng của thiết bị đang Focus. |
| **Command** | `arrange_emulator_windows` | `{}` | Xếp lưới cửa sổ LDPlayer đang mở theo `SPI_GETWORKAREA` (fallback `sortWnd`). |
| **Command** | `get_device_logs` | `{ device_id?: string, limit?: number }` | Lấy danh sách `DeviceLogEntry[]` gần nhất từ Ring Buffer (theo từng thiết bị hoặc toàn cục). |
| **Command** | `clear_device_logs` | `{ device_id?: string }` | Xóa vùng đệm hiển thị của 1 thiết bị hoặc toàn cục (không xóa file `.jsonl` trên đĩa). |
| **Event** | `device:state-changed` | `DeviceRuntimeView` | Phát ngay khi 1 thiết bị đổi trạng thái hoặc dòng tiến độ ngắn. |
| **Event** | `device:list-updated` | `DeviceRuntimeView[]` | Phát khi danh sách giả lập thêm/bớt/đổi tên. |
| **Event** | `log:entry` | `DeviceLogEntry` | Phát khi có dòng log mới. |
| **Event** | `log:entry-updated` | `DeviceLogEntry` | Phát khi dòng log cuối tăng `repeat_count` (dedup). |

---

## 8. Kế hoạch Kiểm thử Bắt buộc (Unit -> Integration -> Real LDPlayer E2E)

**Quy định nghiêm ngặt:** Không báo hoàn thành nếu chỉ chạy thử trên lý thuyết. Toàn bộ 3 tầng kiểm thử dưới đây phải chạy xanh $100\%$ và lưu đủ bằng chứng.

### 8.1. Tầng 1 — Unit Tests (Rust `cargo test`)

| Mã Test | Hạng mục kiểm chứng | Điều kiện Pass bắt buộc |
| :--- | :--- | :--- |
| `U01` | Parse `ldconsole list2` chuẩn + tên có dấu phẩy + dòng rỗng + UTF-8 tiếng Việt | Parse đúng đủ 7 trường, không panic, không rớt thiết bị. |
| `U02` | Atomic Store (`InstanceStore`) + Tự phục hồi `.bak` khi JSON hỏng | File đích không bao giờ 0 byte; file `.json` bị sửa hỏng vẫn khôi phục nguyên vẹn từ `.bak`. |
| `U03` | Per-Account Isolation | Đổi `enabled` hoặc `tasks` của `ld-0` tuyệt đối không làm thay đổi hash nội dung của `ld-1.json`. |
| `U04` | Công thức `ShouldRun(D)` cả 2 chiều | (a) Tick thiết bị trước -> `WaitingForTask` -> tick task -> spawn Worker.<br>(b) Tick task trước -> tick thiết bị -> spawn Worker ngay. |
| `U05` | Pause SLA & Cancellation | Bỏ tích checkbox khi Worker đang ngủ ở Gate 2/3 hoặc đang chạy `SessionHook` -> Worker thoát sạch trong $\le 500\text{ ms}$, trả về `Paused`. |
| `U06` | Rapid Toggle Race Condition | Bật/tắt 10 lần liên tục trong `100ms` -> `generation_id` chặn sạch sự kiện cũ, trạng thái cuối khớp tuyệt đối lệnh cuối cùng. |
| `U07` | Staggered Boot Semaphore | Khởi chạy đồng thời 5 Mock Emulators với `max_concurrent_boots = 2` -> tại mọi thời điểm số lệnh launch đồng thời $\le 2$. |
| `U08` | `DeviceLogHub` Isolation & Dedup & Rotation | Log của `ld-0` không lọt vào truy vấn `get_device_logs("ld-1")`; 5 dòng trùng nhau trong `10s` gộp thành 1 dòng `repeat_count = 5`; file `.jsonl` xoay vòng đúng ngưỡng. |

### 8.2. Tầng 2 — Frontend & Contract Tests (`pnpm --dir apps/desktop test`)

| Mã Test | Hạng mục kiểm chứng | Điều kiện Pass bắt buộc |
| :--- | :--- | :--- |
| `F01` | Tách biệt Row Focus vs Checkbox | Click vào tên `LDPlayer-1` chỉ đổi `selectedDeviceId` và nạp profile của `ld-1`, không gọi `toggle_device_enabled`. |
| `F02` | Không nút Start/Pause (ADR-0001) | Render `Dashboard` và `DeviceGrid` xác nhận không tồn tại button nào có nhãn Start / Bắt đầu / Tạm dừng. |
| `F03` | Compact Columns Policy | `DeviceGrid` không hiển thị chuỗi độ phân giải (`960x540`) hay IP (`127.0.0.1`) trong các cột chính. |
| `F04` | Log Panel Filtering & Dedup Render | Chuyển tab lọc `[Tất cả]` <-> `[Riêng: LDPlayer-1]` chỉ hiện đúng log của `ld-1`; hiển thị badge `(x5)` khi `repeat_count = 5`. |

### 8.3. Tầng 3 — Real LDPlayer E2E Verification (`qa/test_spec01_device_lifecycle.py`)

Chạy thật trên Windows với `LDPlayer` (`ld-0`) và `LDPlayer-1` (`ld-1`):
1. **E2E-01 (Window Controls):** Xác minh nút Minimize, Maximize/Restore, Close hoạt động thật trên Tauri v2, không bị drag region chặn.
2. **E2E-02 (Zero CMD Flash & Auto Launch):** Đảm bảo `LDPlayer` đang `OFFLINE`. Tick 1 task + tick checkbox `LDPlayer`. Xác nhận:
   - Không bật cửa sổ CMD đen.
   - `LDPlayer` tự khởi chạy và đi qua đủ Gate 1 -> Gate 2 -> Gate 3 -> Gate 4.
   - Log trên `LDPlayer` ghi rõ từng bước kèm timestamp; trạng thái đổi sang `Sẵn sàng / Đang chạy`.
3. **E2E-03 (Instant Pause Without Closing LD):** Bỏ tích checkbox `LDPlayer`. Xác nhận:
   - Trong $\le 500\text{ ms}$, trạng thái chuyển sang `Tạm dừng` và có dòng log tạm dừng.
   - Tiến trình `LDPlayer` vẫn mở nguyên (không bị tắt).
4. **E2E-04 (Fast Resume & Multi-Instance Isolation):** Tick lại `LDPlayer` (xác nhận nối lại nhanh $< 3\text{s}$), đồng thời bật `LDPlayer-1` với cấu hình khác. Kiểm tra bộ lọc log `[Riêng: LDPlayer]` vs `[Riêng: LDPlayer-1]` hoàn toàn tách biệt, và kiểm tra file `logs/devices/ld-0.jsonl`, `logs/devices/ld-1.jsonl` tồn tại có dữ liệu hợp lệ.
5. **E2E-05 (Window Arrange):** Bấm nút `Sắp xếp`, xác nhận 2 cửa sổ LDPlayer xếp gọn trên màn hình không chồng đè Taskbar và chụp ảnh bằng chứng lưu tại `qa/verify-spec01/`.

### 8.4. Bộ lệnh xác minh tự động (PowerShell)
```powershell
# 1. Static analysis & Rust Workspace Build
cargo clippy --workspace --all-targets -- -D warnings

# 2. Rust Unit & Integration Tests
cargo test --workspace -- --nocapture

# 3. Frontend Typecheck, Unit Tests & Production Build
pnpm --dir apps/desktop test
pnpm --dir apps/desktop build

# 4. Real LDPlayer E2E Suite (Antigravity)
python qa/test_spec01_device_lifecycle.py
```

---

## 9. Prompt Giao việc & Mẫu Báo cáo Kết quả Hoàn thành (Codex & Antigravity)

### 9.1. Prompt thực thi cho **Codex** (Code Logic Backend + Unit/Integration Tests)

```text
[ROLE] Bạn là Codex — Kỹ sư Core Rust & Systems cho dự án ATFarm.
[SPEC] Thực hiện trọn vẹn phần Backend của `docs/specs/SPEC_01_DEVICE_LIFECYCLE_AND_LOGGING.md`.

[PHẠM VI SỞ HỮU FILE — CHỈ ĐƯỢC GHI TRONG PHẠM VI NÀY]
- crates/contracts/src/{lib.rs, device.rs, logging.rs}
- crates/device-adb/src/lib.rs
- crates/store/src/{lib.rs, instance_store.rs}
- crates/diagnostics/src/{lib.rs, device_log_hub.rs}
- crates/runtime/src/{lib.rs, reconciler.rs, session_hook.rs}
- apps/desktop/src-tauri/src/{ldplayer.rs, emulator_manager.rs, profile_store.rs, runner.rs, lib.rs}

[YÊU CẦU KỸ THUẬT BẮT BUỘC]
1. Cài đặt đầy đủ `EmulatorController` (dò `ldconsole.exe`, parse `list2` chịu được dấu phẩy/UTF-8, `CREATE_NO_WINDOW = 0x08000000`, hard timeout + kill zombie, xếp cửa sổ Win32 `SPI_GETWORKAREA` + fallback `sortWnd`).
2. Cài đặt `InstanceStore` ghi nguyên tử (`.tmp -> sync_all -> .bak -> rename`) cho từng `profiles/<app_id>/instances/ld-<index>.json`, bảo toàn nguyên vẹn trường `extensions`.
3. Cài đặt 4-Gate Device Readiness Pipeline (Power -> ADB Transport + auto connect -> Android Boot -> Root `su` + Package check) với mọi nhịp chờ bọc trong `tokio::select!` theo `CancellationToken`.
4. Cài đặt `DeviceReconciler` với công thức `ShouldRun(D)`, `BootSemaphore` (`max_concurrent_boots = 2`, `stagger_delay = 8s`), `generation_id` chống race condition, cam kết dừng sạch <= 500ms khi untick mà không tắt LDPlayer.
5. Cài đặt điểm cắm `DeviceSessionHook` + `ReadyHeartbeatSessionHook` để SPEC_01 chạy và test độc lập không xung đột với SPEC_02/03.
6. Cài đặt `DeviceLogHub` (RingBuffer 500/device + 2000 global, gộp trùng lặp trong 15s, ghi bất đồng bộ JSONL xoay vòng 5MB x 3 file tại `logs/devices/`).
7. Expose đủ 8 Tauri Commands và 4 Tauri Events đúng như Mục 7.3 của SPEC_01.
8. Viết đủ toàn bộ 8 nhóm Unit/Integration Tests (U01..U08) theo Mục 8.1.

[RÀNG BUỘC CẤM]
- Không sửa bất kỳ file nào trong `apps/desktop/src/**` (thuộc Antigravity).
- Không viết logic đọc RAM game, không viết logic nhiệm vụ game (thuộc SPEC_02/03).

[BẮT BUỘC TRƯỚC KHI TRẢ KẾT QUẢ]
Chạy và đính kèm đầu ra thật (không rút gọn lỗi) của:
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
Trả kết quả đúng theo Mục 9.3 (Mẫu Báo cáo Hoàn thành SPEC_01).
```

### 9.2. Prompt thực thi cho **Antigravity** (Code UI + Nối IPC + Real LDPlayer E2E Test)

```text
[ROLE] Bạn là Antigravity — Kỹ sư Frontend (React/Tauri) & Real E2E QA của dự án ATFarm.
[SPEC] Thực hiện trọn vẹn phần Frontend, Tauri Capabilities và Real LDPlayer E2E của `docs/specs/SPEC_01_DEVICE_LIFECYCLE_AND_LOGGING.md` dựa trên Contract Diff do Codex bàn giao.

[PHẠM VI SỞ HỮU FILE]
- apps/desktop/src/contracts.ts
- apps/desktop/src/api/tauriClient.ts
- apps/desktop/src/shell/{WindowControls.tsx, FluentHeader.tsx, CompactShell.tsx}
- apps/desktop/src/devices/DeviceGrid.tsx
- apps/desktop/src/logs/ActivityLogPanel.tsx
- apps/desktop/src/__tests__/*
- apps/desktop/src-tauri/capabilities/default.json
- qa/test_spec01_device_lifecycle.py

[YÊU CẦU KỸ THUẬT BẮT BUỘC]
1. Đồng bộ 100% `contracts.ts` và `tauriClient.ts` với 8 Commands + 4 Events của SPEC_01.
2. Sửa dứt điểm nút cửa sổ Tauri v2 (`capabilities/default.json` + tách vùng `data-tauri-drag-region` khỏi nút bấm).
3. Hoàn thiện `DeviceGrid.tsx` theo Compact V5:
   - Tách tuyệt đối Click dòng (Focus xem/sửa profile riêng) vs Checkbox (bật/tắt chạy).
   - Không thêm nút Start/Pause.
   - Chỉ hiển thị: Checkbox, Tên giả lập, Badge trạng thái, dòng log/tiến độ ngắn; không hiện cột độ phân giải và IP.
4. Hoàn thiện `ActivityLogPanel.tsx`:
   - Chế độ lọc `[Tất cả]` | `[Riêng: <Tên LD đang chọn>]` | `[Chỉ lỗi]`.
   - Hiển thị dedup badge `(xN)`, kéo giãn chiều cao, cuộn mượt kèm Smart Auto-Scroll.
5. Viết đủ 4 nhóm Frontend Tests (F01..F04) và kịch bản QA thực địa `qa/test_spec01_device_lifecycle.py` phủ đủ E2E-01..E2E-05 trên LDPlayer thật.

[BẮT BUỘC TRƯỚC KHI TRẢ KẾT QUẢ]
Chạy và đính kèm đầu ra thật + ảnh chụp tại `qa/verify-spec01/` của:
- `pnpm --dir apps/desktop test`
- `pnpm --dir apps/desktop build`
- `python qa/test_spec01_device_lifecycle.py`
Trả kết quả đúng theo Mục 9.3 (Mẫu Báo cáo Hoàn thành SPEC_01).
```

### 9.3. Mẫu Báo cáo Kết quả Hoàn thành Bắt buộc (Completion Report Contract)

Mỗi AI Worker sau khi code và test xong **bắt buộc** trả kết quả theo đúng cấu trúc dưới đây để nghiệm thu trước khi chuyển sang `SPEC_02`:

```markdown
# BÁO CÁO HOÀN THÀNH — SPEC_01 (CODEX / ANTIGRAVITY)

## 1. Tóm tắt các tệp đã tạo / chỉnh sửa
| Tệp tin | Hành động (Created/Modified) | Tóm tắt thay đổi |
| :--- | :--- | :--- |
| ... | ... | ... |

## 2. Xác minh Contract Diff (Chống xung đột với SPEC_02/03)
- Trạng thái tương thích `crates/contracts` <-> `apps/desktop/src/contracts.ts`: `[KHỚP 100% / CÓ THAY ĐỔI]`
- Điểm cắm `DeviceSessionHook`: `[ĐÃ KHÓA, SẴN SÀNG CHO SPEC_02]`

## 3. Kết quả chạy Kiểm thử thực tế (Raw Verification Matrix)
| Mã Test | Mô tả | Kết quả (`PASS`/`FAIL`) | Thời gian / Ghi chú đo thực tế |
| :--- | :--- | :---: | :--- |
| U01..U08 / F01..F04 / E2E-01..05 | ... | `PASS` | VD: Pause latency đo được 42ms (<= 500ms) |

## 4. Đầu ra lệnh xác minh (Nguyên bản, không cắt sửa)
- `cargo clippy` / `cargo test` / `pnpm test` / `pnpm build` / `qa/test_spec01_device_lifecycle.py`: Exit code `0`.

## 5. Bằng chứng tệp tin & Ảnh chụp (nếu là Antigravity)
- Danh sách ảnh trong `qa/verify-spec01/*.png`
- Xác nhận tồn tại file `logs/devices/ld-0.jsonl` và `logs/devices/ld-1.jsonl`

## 6. Rủi ro còn tồn đọng / Kiến nghị cho SPEC_02
- (Ghi rõ `Không có` hoặc liệt kê chi tiết từng điểm)
```