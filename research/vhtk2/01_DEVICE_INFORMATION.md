# 01 — Device Information: Samsung Galaxy S7

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát toàn diện phần cứng, hệ điều hành, cấu hình hiển thị và môi trường thực thi trên thiết bị Samsung Galaxy S7.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% qua lệnh hệ thống ADB).

---

## 1. Thông số định danh thiết bị

| Thuộc tính | Giá trị quan sát | Lệnh truy vấn ADB | Trạng thái |
| :--- | :--- | :--- | :---: |
| **Nhà sản xuất (Brand)** | `samsung` | `getprop ro.product.manufacturer` | `[VERIFIED]` |
| **Dòng máy (Model)** | `SM-G930F` | `getprop ro.product.model` | `[VERIFIED]` |
| **Mã bo mạch (Device/Board)** | `herolte` | `getprop ro.product.device` | `[VERIFIED]` |
| **Phiên bản Android (OS)** | `10` | `getprop ro.build.version.release` | `[VERIFIED]` |
| **Mức API (SDK Level)** | `29` | `getprop ro.build.version.sdk` | `[VERIFIED]` |
| **Kiến trúc CPU chính** | `arm64-v8a` | `getprop ro.product.cpu.abi` | `[VERIFIED]` |
| **Danh sách ABI hỗ trợ** | `arm64-v8a`, `armeabi-v7a`, `armeabi` | `getprop ro.product.cpu.abilist` | `[VERIFIED]` |
| **Cổng kết nối ADB** | `192.168.1.168:5555` | `adb devices` | `[VERIFIED]` |
| **Trạng thái kết nối** | `device` (Transport ID: 2) | `adb devices -l` | `[VERIFIED]` |

---

## 2. Thông số màn hình & Không gian hiển thị (Display Subsystem)

Thiết bị Samsung Galaxy S7 nguyên bản có độ phân giải 2K (`1440x2560`), tuy nhiên để tối ưu hóa hiệu năng và tương thích với hệ thống bot/automation, thiết bị đã được cấu hình **Window Manager Override**:

```bash
Physical size: 1440x2560
Override size: 540x960
Physical density: 560
Override density: 240
```

### 2.1 Ma trận quy đổi tọa độ hiển thị
- **Độ phân giải hiển thị thực tế (Portrait):** 540 x 960 pixels.
- **Độ phân giải hiển thị trò chơi (Landscape):** 960 x 540 pixels.
  - Chiều rộng màn hình game ($W$): `960` pixels ($X \in [0, 959]$).
  - Chiều cao màn hình game ($H$): `540` pixels ($Y \in [0, 539]$).
- **Mật độ điểm ảnh (Density):** 240 dpi (Mức `hdpi`).
- **Đặc tính khung chụp màn hình (`screencap -p`):**
  - Kích thước ảnh: `960 x 540` (Landscape).
  - Định dạng: PNG RGBA, 8-bit per channel.
  - Dung lượng xấp xỉ: `1.050.000` đến `1.200.000` bytes tùy thuộc độ phức tạp của cảnh game.

---

## 3. Môi trường bảo mật & Phân quyền ADB Shell

Lệnh kiểm tra: `adb -s 192.168.1.168:5555 shell "id ; which su"`

```
uid=2000(shell) gid=2000(shell) groups=2000(shell),1004(input),1007(log),1011(adb),1015(sdcard_rw),1028(sdcard_r),3001(net_bt_admin),3002(net_bt),3003(inet),3006(net_bw_stats),3009(readproc),3011(uhid) context=u:r:shell:s0
```

### Phân tích quyền hạn:
1. **Không có quyền Root (`which su` -> Exit code 1):** Môi trường thực thi là Android User Shell tiêu chuẩn (`uid=2000`).
2. **Không có quyền `run-as` đối với game:**
   - Lệnh: `adb shell "run-as com.blackhole.jx2mobile"`
   - Kết quả: `run-as: package not debuggable: com.blackhole.jx2mobile`
   - Nhận định: Bản phát hành game là Release build (`android:debuggable="false"`), tuân thủ tuyệt đối sandbox bảo mật của Android OS.
3. **Phạm vi truy cập tệp:**
   - `/sdcard/` (`/storage/self/primary`): Quyền đọc/ghi bình thường (`sdcard_rw`).
   - `/data/app/com.blackhole.jx2mobile-.../`: Quyền đọc file APK (`base.apk`).
   - `/data/data/com.blackhole.jx2mobile/`: **Permission denied** (Bị chặn bởi Sandbox kernel).

---

## 4. Định danh ứng dụng Game Foreground

Tại thời điểm khảo sát, ứng dụng game đang chạy trên màn hình thiết bị:
- **Tập trung cửa sổ (`mCurrentFocus`):**
  `Window{c046002 u0 com.blackhole.jx2mobile/org.cocos2dx.cpp.AppActivity}`
- **Ứng dụng tập trung (`mFocusedApp`):**
  `AppWindowToken{423fb6 token=Token{59cdb51 ActivityRecord{c368878 u0 com.blackhole.jx2mobile/org.cocos2dx.cpp.AppActivity t162}}}`
- **Thời gian cài đặt đầu tiên:** `2026-11-25 09:35:28`
- **Thời gian cập nhật gần nhất:** `2026-11-25 09:35:28`
- **Kết luận:** Trò chơi đang chạy ở foreground trạng thái ổn định, sẵn sàng cho các kênh quan sát màn hình.
