# 17 — ATFarm Integration Plan: Rust Crates & TypeScript Architecture

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Ánh xạ các kết quả nghiên cứu kỹ thuật vào mã nguồn hệ thống ATFarm (Rust Workspace crates và React/TypeScript frontend).  
> **Phân loại kết quả:** `[VERIFIED]` (Phù hợp 100% với cấu trúc Cargo workspace của ATFarm).

---

## 1. Ánh xạ Kết quả Nghiên cứu vào Cấu trúc Rust Crates

Cấu trúc Cargo Workspace của ATFarm được tổ chức thành 10 crates độc lập, mỗi crate đảm nhiệm một tầng chuyên biệt:

```
crates/
├── contracts/        <--- [Nạp Schema trạng thái, DeviceStatus, RunStatus, Gold Contract]
├── device-adb/       <--- [Thực thi kết nối ADB 192.168.1.168:5555, dumpsys, screencap, input tap]
├── capture/          <--- [Quản lý chụp frame PNG 960x540, tính hash, TTL 30s, Generation ID]
├── vision-client/    <--- [Gọi mô-đun RapidOCR & OpenCV template matching trên host]
├── observations/     <--- [Chuẩn hóa text OCR -> Level, Gold Decimal, HP/MP ratio, Map name]
├── task-registry/    <--- [Đăng ký nhiệm vụ tutorial, da_tau từ missions/vhtk2/registry.json]
├── task-engine/      <--- [Máy trạng thái Preflight -> Running -> Blocked, quản lý 5 nhánh]
├── store/            <--- [Lưu trữ cấu hình, lịch sử phiên chạy, tổng vàng Online Gold Aggregate]
├── diagnostics/      <--- [Ghi log kiểm toán, báo cáo lỗi, phát hiện CAPTCHA]
└── runtime/          <--- [Tích hợp dịch vụ chạy nền, quản lý vòng lặp IPC với Web UI]
```

### 1.1 Chi tiết thực thi trong từng Crate:

#### A. Crate `contracts`
- Định nghĩa kiểu dữ liệu `GoldValue` (Canonical decimal string, không dùng float).
- Định nghĩa enum `QualityBadge` (`Verified`, `Observed`, `Unknown`, `Blocked`).
- Định nghĩa struct `DeviceRecord`:
  ```rust
  pub struct DeviceRecord {
      pub serial: String,            // "192.168.1.168:5555"
      pub armed: bool,               // Khởi động luôn là false
      pub status: DeviceStatus,      // Online, Offline, Error
      pub run_status: RunStatus,     // Idle, Preflight, Running, Blocked, Completed
      pub level: Option<u32>,        // None -> hiển thị "—"
      pub gold: Option<String>,      // None -> hiển thị "—"
      pub hp: Option<HpStatus>,      // 100/100
      pub current_map: Option<String>,
      pub active_task: Option<String>,
      pub generation_id: u64,
      pub last_frame_timestamp: u64,
  }
  ```

#### B. Crate `device-adb`
- Giới hạn thiết bị: Chỉ cho phép tương tác với serial nằm trong allowlist (`192.168.1.168:5555`), bỏ qua `emulator-5556`.
- Đảm bảo tham số `-s 192.168.1.168:5555` trong mọi câu lệnh `adb`.

#### C. Crate `observations` & `vision-client`
- Tích hợp pipeline RapidOCR:
  1. Kiểm tra bounding box nhãn Level (cắt ảnh góc 40x40 Avatar).
  2. Kiểm tra chuỗi Vàng, lọc dấu chấm phân cách Việt Nam.
  3. Bóc tách tỷ lệ máu HP `curr/max`.
  4. Trích xuất mục tiêu nhiệm vụ bắt đầu bằng dấu `*`.

#### D. Crate `task-engine`
- Thực thi máy trạng thái 5 nhánh của `tutorial`:
  1. `tutorial.preflight`: Kiểm tra `device.armed == true && package == 'com.blackhole.jx2mobile'`.
  2. `tutorial.observe`: Trích xuất chỉ số từ frame mới.
  3. `tutorial.da_tau`: Nhánh thực thi nhiệm vụ Dã Tẩu.
  4. `tutorial.verify_level`: Thẩm định điều kiện kép `Level >= 10 && DaTau == true`.
  5. `tutorial.finish`: Kết thúc và hủy kích hoạt `armed = false`.

---

## 2. Tích hợp Giao diện React / TypeScript Web UI

UI chỉ phản ánh snapshot từ Rust Service, không tự tính toán logic:
- Khi `level == null` hoặc `gold == null`: Component React hiển thị ký tự gạch ngang dài `—` màu xám.
- Tuyệt đối không hiển thị `0` hoặc tự đánh dấu thẻ `PASS`.
- Khi máy chuyển sang `Blocked` (gặp CAPTCHA hoặc modal lạ):
  - Hiển thị viền cảnh báo màu đỏ.
  - Phát âm thanh thông báo để người vận hành kiểm tra trực tiếp trên thiết bị Galaxy S7.
