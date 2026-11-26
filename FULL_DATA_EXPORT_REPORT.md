# FULL_DATA_EXPORT_REPORT: Võ Hiệp Truyền Kỳ II Mobile (ATFarm)

> **Dự án:** ATFarm — Blueprint v1.1  
> **Giai đoạn:** Full Game Resource Export & Verification  
> **Thiết bị:** Samsung Galaxy S7 (`SM-G930F`, Android 10, SDK 29, CPU `arm64-v8a`)  
> **Cổng ADB:** `192.168.1.168:5555`  
> **Package mục tiêu:** `com.blackhole.jx2mobile` (Version `1.0.32`, Build `67`)  
> **Thời điểm kiểm tra:** 2026-11-26  
> **Trạng thái xuất dữ liệu tổng thể:**  
> - **APK:** `APK_EXPORT_COMPLETE`  
> - **Tài nguyên cục bộ trên S7:** `RESOURCE_ACCESS_BLOCKED`  
> - **Tài nguyên kênh chính thức (Publisher CDN):** `RESOURCE_EXPORT_PARTIAL`  

---

## 1. Kết quả Kiểm tra Dung lượng (Phase 1)

Qua truy vấn hệ thống Android OS thông qua các dịch vụ `dumpsys package`, `dumpsys storaged`, `dumpsys meminfo` và lệnh tệp hệ thống `ls`:

| Thành phần lưu trữ | Dung lượng (Bytes) | Dung lượng hiển thị | Nguồn xác thực | Trạng thái |
| :--- | :---: | :---: | :--- | :---: |
| **Base APK** | `209.220.485` | `199.53 MiB` (`209.22 MB`) | `/data/app/.../base.apk` (ADB `pm path`) | `[VERIFIED]` |
| **Split APKs** | `0` | `0 MB` | Không tồn tại Split APK | `[VERIFIED]` |
| **App Data (Ghi nhận I/O)** | `1.165.680.640` | `1.09 GiB` (`1.17 GB`) | `dumpsys storaged` (bg_write UID) | `[VERIFIED]` |
| **App Cache (Ước tính)** | `~25.165.824` | `~24.00 MiB` | `dumpsys meminfo` & shader/dex cache | `[OBSERVED]` |
| **Tổng dung lượng Game trên S7**| **`~1.400.066.949`**| **`~1.30 GiB` (`~1.40 GB`)** | Tổng hợp Base APK + App Data + Cache | `[OBSERVED]` |
| **Tổng dung lượng trọn bộ trên CDN**| **`3.511.634.721`**| **`~3.27 GiB` (`~3.51 GB`)** | Publisher CDN (`https://dl.3cgame.vn/vhtk2/`)| `[VERIFIED]` |

### Metadata Phiên bản:
- `Package Name`: `com.blackhole.jx2mobile`
- `Version Name`: `1.0.32` (`versionCode`: `67`)
- `Target SDK`: `35`, `Min SDK`: `21`
- `RealVersion` (Engine Core): `338` (Trích xuất từ `config.ini` của Kingsoft)
- `InternalVersion`: `1`, `Engine GameName`: `Jx2Vn` (Võ Lâm Truyền Kỳ 2 VN)
- `Realtime Port GameServer`: `5622`

---

## 2. Kiểm kê Chi tiết 10 Gói Tài nguyên PAK (Phase 2)

Đối chiếu giữa tệp mẫu trong APK (`assets/ui/filelist (1).ini`) và cấu hình trực tuyến thực tế (`https://dl.3cgame.vn/vhtk2/filelist.ini`):

| STT | Tên gói tài nguyên | Trạng thái tồn tại | Nguồn tài nguyên hợp lệ | Dung lượng (Bytes) | SHA-256 Digest | Phiên bản / ETag | Khả năng Export | Trạng thái quyền |
| :---: | :--- | :---: | :--- | :---: | :---: | :---: | :---: | :---: |
| 1 | `update_s.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/update_s.pak` | `77.624.034` | Đang lưu trên CDN | ETag `"84379e43685e137f8f9026bebc55b41d"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 2 | `maps_c.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/maps_c.pak` | `74.237.302` | Đang lưu trên CDN | ETag `"8c9c0b165b42d744ec4a8ec9ec5d36e2"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 3 | `update_c.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/update_c.pak` | `1.236.723.511` | Đang lưu trên CDN | ETag `"6a91d1e443ce10eb5355152fe1b8702c"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 4 | `resource.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/resource.pak` | `309.810.037` | Đang lưu trên CDN | ETag `"0e82c5950d8b746811d7318ecfe3b154"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 5 | `image.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/image.pak` | `1.048.615.358` | Đang lưu trên CDN | ETag `"f32997c4155b938f3810165b597b830e"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 6 | `uimage.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/uimage.pak` | `35.962.861` | Đang lưu trên CDN | ETag `"40212f46cf617651a2e7c10b503dcf39"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 7 | `spr.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/spr.pak` | `953.763` | Đang lưu trên CDN | ETag `"4d60237583ee3eb6c3aa309fa49aa5cf"` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 8 | `font.pak` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/font.pak` | `9.835` | `c88d9ba553dbf87dc079ac96f7b78b1b1b7066818173a6126bcb968d481d9f8d` | ETag `"38e78f9f7470fcf147a275f042e6f477"` | **ĐÃ XUẤT** | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 9 | `settings.pak` | **404** (Thay thế)| Gộp vào `data.zip` & `update_cn.pak` | `459.584.960` (cn) | Đang lưu trên CDN | `update_cn.pak` & `update_horse.pak` | Có thể tải từ CDN | `RESOURCE_ACCESS_BLOCKED` (S7) |
| 10 | `data.zip` | **TỒN TẠI** | `https://dl.3cgame.vn/vhtk2/data.zip` | `224.800` | `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a` | ETag `"e9eb0ebfc05494191d842fcb0253f938"` | **ĐÃ XUẤT** | `RESOURCE_ACCESS_BLOCKED` (S7) |

---

## 3. Hoạt động Export & Kiểm thử Cơ chế Backup (Phase 3)

### 3.1 Xuất Base APK chính ngạch
- Không sử dụng file APK có sẵn trong thư mục gốc.
- Đã kéo trực tiếp file `base.apk` từ thiết bị về `research/vhtk2/pulled_apk/base.apk`.
- Kích thước: `209.220.485` bytes.
- Mã băm SHA-256: `056C3B4BFE37B475FD28F5D2CA3D0D95BC0FD68261FB3AAAA52E3366182D6D02`.
- Kiểm tra tính toàn vẹn Zip CRC: **PASS (1.913 entries)**.

### 3.2 Kiểm thử Cơ chế `bu backup` (Android Backup)
- Manifest khai báo `ALLOW_BACKUP = true`.
- Khi kích hoạt lệnh `adb shell "bu backup -f ... com.blackhole.jx2mobile"`, hệ thống Android lập tức điều hướng màn hình tới Activity:
  `com.android.backupconfirm/.BackupRestoreConfirmation`
- Đây là màn hình bảo mật của Android OS yêu cầu người vận hành (con người) phải chạm trực tiếp nút "Sao lưu dữ liệu của tôi".
- Tuân thủ quy định: **Không vượt Android Sandbox, không bypass xác nhận người dùng**, lệnh backup đã được hủy an toàn (`KEYCODE_BACK`) để trả quyền điều khiển về cho trò chơi.
- Trạng thái truy cập dữ liệu cục bộ trên máy: **`RESOURCE_ACCESS_BLOCKED`**.

### 3.3 Xuất Tài nguyên Kênh Chính thức (Publisher CDN)
- Tận dụng kênh phân phối tài nguyên hợp lệ được nhà phát hành công bố tại `https://dl.3cgame.vn/vhtk2/`:
  - Đã xuất và lưu trữ thành công `filelist.ini` (`d84e20db...`).
  - Đã xuất và lưu trữ thành công `data.zip` (`683d571b...`), giải nén thu được `package.ini` và `config.ini`.
  - Đã xuất và lưu trữ thành công `font.pak` (`c88d9ba5...`).
  - Lập chỉ mục metadata và kích thước chính xác của các gói siêu lớn (`update_c.pak`: 1.24 GB, `image.pak`: 1.05 GB, `maps_c.pak`: 74.2 MB).
- Trạng thái: **`RESOURCE_EXPORT_PARTIAL`**.

---

## 4. Kết luận Nghiệm thu

1. **Tuyệt đối không báo `FULL DATA COMPLETE`**: Vì các gói tài nguyên lưu trong `/data/user/0/...` trên thiết bị S7 không thể xuất trực tiếp qua ADB do rào cản Android Sandbox không root.
2. **Tính xác thực 100%**: Mọi số liệu dung lượng, mã băm, URL máy chủ và tên tệp đều dựa trên bằng chứng kỹ thuật gốc đã kiểm chứng.
