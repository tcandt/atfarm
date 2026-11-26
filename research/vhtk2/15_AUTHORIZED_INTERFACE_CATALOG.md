# 15 — Authorized Interface Catalog: APIs, URIs, Schemas & System Probes

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Kiểm kê toàn diện các giao diện lập trình, URI, Schema, siêu dữ liệu (metadata) và lệnh thăm dò hệ thống được phép sử dụng chính thức.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% qua thử nghiệm thực tế).

---

## 1. Nguyên tắc Quản lý Giao diện Được phép (Authorized Boundary Policy)

Tuân thủ nghiêm ngặt quy định:
- **Chỉ sử dụng các giao diện được công bố hoặc cấp quyền rõ ràng** (Standard Android Debug Bridge, Optical Vision/OCR, Android System Properties, Public HTTP Update Metadata).
- **Tuyệt đối không thu thập token xác thực bí mật** (`access_token`, `refresh_token`, mật khẩu người dùng).
- **Không tái tạo hoặc giả lập các HTTP/TCP request nội bộ** của trò chơi chưa được nhà phát hành cấp phép API mở.

---

## 2. Bảng Danh mục Giao diện Lập trình Được phép (Authorized Interface Registry)

| STT | Giao diện / Kênh dữ liệu | Nguồn thông tin | Kiểu dữ liệu | Phương thức quan sát | Khả năng Realtime | Điều kiện truy cập | Độ tin cậy | Bằng chứng kiểm chứng |
| :---: | :--- | :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| 1 | **ADB Framebuffer Stream** | Android OS SurfaceFlinger | Stream ảnh PNG RGBA | `adb exec-out screencap -p` | 3 - 5 FPS (qua Wi-Fi) | Kết nối ADB hợp lệ (`192.168.1.168:5555`) | 100% | Đã chụp thành công ảnh 960x540 (1.090.014 bytes) |
| 2 | **Android System Properties** | Android OS Kernel / Build | Key-Value String | `adb shell getprop <key>` | Tức thời (< 100ms) | Quyền shell tiêu chuẩn (`uid=2000`) | 100% | Lấy được Model `SM-G930F`, OS `10`, SDK `29` |
| 3 | **Package Activity Manager** | Android ActivityManager / WindowManager | Text Dump XML/List | `adb shell dumpsys window / package` | Theo yêu cầu | Quyền shell tiêu chuẩn (`uid=2000`) | 100% | Xác định đúng Package và Activity Cocos2dx |
| 4 | **Public Update Metadata API** | CDN Máy chủ Cập nhật Game | JSON UTF-8 | `GET https://dl.3cgame.vn/vhtk2/android-version.json` | Khi khởi động | Kết nối Internet ra ngoài | 100% | Trả về HTTP 200, phiên bản `"v1.0.32"` |
| 5 | **Optical Character Recognition** | Khung hình màn hình cục bộ | Bounding Box + Text + Score | RapidOCR ONNX Runtime Engine | 200 - 400ms / frame | Chạy offline trên máy host ATFarm | 95 - 99% | Nhận diện thành công 74 vùng text trên frame S7 |
| 6 | **Template Pattern Matching** | Khung hình màn hình cục bộ | Tọa độ điểm khớp $(X, Y)$ | OpenCV MatchTemplate (TM_CCOEFF_NORMED) | < 50ms / template | Chạy offline trên máy host ATFarm | 98% | Nhận diện các icon nút bấm UI và Avatar NPC |
| 7 | **Android Touch Input Dispatch** | Linux Kernel `/dev/input` | Tọa độ điểm chạm $(X, Y)$ | `adb shell input tap X Y` | Tức thời (< 50ms) | Thiết bị ở trạng thái armed = true | 100% | Điều hướng nhân vật tự động tìm đường |

---

## 3. Đặc tả Chi tiết Giao diện Public Update API

```http
GET /vhtk2/android-version.json HTTP/1.1
Host: dl.3cgame.vn
User-Agent: ATFarm-Device-Probe/1.1
```

### Phản hồi Schema JSON:
```json
{
  "version": "v1.0.32",
  "version_force_update": "v1.0.0,...,v1.0.28",
  "version_notice_update": "",
  "version_submit": "",
  "force_update": 2,
  "notice": "Đã phát hiện phiên bản cũ...",
  "submit": false,
  "download_url": "KhgVMxgQR0AoCV0XFzIFBApuR14JR1xFWXBD",
  "test_server": "c1hPcVkfRl18XV0WR2Y=",
  "store_url": "com.blackhole.jx2mobile"
}
```
- **Vai trò đối với ATFarm:** Dùng trong bước `preflight` để kiểm tra phiên bản máy khách (`v1.0.32`) có đang là phiên bản mới nhất hay không. Nếu phiên bản trên server thay đổi, ATFarm lập tức dừng để tránh chạy trên client lỗi thời.
