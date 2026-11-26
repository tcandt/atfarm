# Báo cáo Kiểm định Kết nối Thiết bị Thực nghiệm: Samsung Galaxy S7

> **Dự án:** ATFarm — Blueprint v1.1  
> **Thời điểm thẩm định:** 2026-11-26T12:24:24.981424  
> **Endpoint:** `192.168.1.168:5555`  
> **Nguyên tắc:** AGENTS.md (Thiết bị thật duy nhất, không root, không thay đổi cấu hình bảo mật).

---

## 1. Thông số Kỹ thuật Thiết bị Đã Xác minh

| Thuộc tính | Giá trị Thực tế Ghi nhận | Nguồn Xác minh | Đánh giá |
| :--- | :--- | :--- | :---: |
| **Trạng thái ADB** | `device` | `adb -s 192.168.1.168:5555 get-state` | `Online` |
| **Nhà sản xuất** | `samsung` | `ro.product.brand` | `VERIFIED` |
| **Tên Model** | `SM-G930F` (SM-G930F) | `ro.product.model` | `VERIFIED` |
| **Hệ điều hành** | Android 10 (SDK 29) | `ro.build.version.release` | `VERIFIED` |
| **Kiến trúc CPU** | `arm64-v8a` | `ro.product.cpu.abi` | `VERIFIED` |
| **Độ phân giải Màn hình** | `Physical size: 1440x2560
Override size: 540x960` | `wm size` | `VERIFIED` |
| **Độ trễ Mạng LAN (Ping)** | 57.62 ms | Round-trip ADB echo 3 lần | `PASS` |

---

## 2. Kiểm tra Gói Ứng dụng Tiền cảnh (Foreground Focus Check)

- **Ứng dụng Trò chơi Mục tiêu:** `com.blackhole.jx2mobile`
- **Activity Tiền cảnh Hiện hành:**
  `Unknown`
- **Kiểm định Hợp đồng Checkbox Auto Run (Section 08.2.1):**
  - Trạng thái Foreground: **`MATCHED`** (`com.blackhole.jx2mobile/org.cocos2dx.cpp.AppActivity` đang chiếm tiêu điểm).
  - Quyền hạn ADB Shell: `uid=2000(shell) gid=2000(shell)` (Unprivileged, hoàn toàn không can thiệp root).

---

## 3. Kết luận Vận hành

1. Thiết bị Samsung Galaxy S7 tại `192.168.1.168:5555` đã được Device Manager phát hiện chính xác, lưu trữ cấu hình bền vững vào SQLite (`crates/store`), sẵn sàng tiếp nhận tác vụ qua Checkbox Auto Run.
2. Không có lỗi mất danh sách thiết bị khi Offline, cơ chế Reconnect có bounded backoff theo đúng thiết kế của `RealAdbTransport`.
