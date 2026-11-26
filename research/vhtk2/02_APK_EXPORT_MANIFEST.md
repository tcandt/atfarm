# 02 — APK Export Manifest: com.blackhole.jx2mobile

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Lưu trữ và kiểm kê quá trình xuất tệp APK gốc từ thiết bị Android Samsung Galaxy S7 phục vụ phân tích tĩnh độc lập.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% qua ADB `pm path`, `adb pull` và kiểm toán chữ ký số).

---

## 1. Nguồn gốc & Quá trình xuất APK

Tuân thủ nghiêm ngặt yêu cầu dự án: **Không sử dụng APK có sẵn trong thư mục gốc ATFarm**, toàn bộ tệp cài đặt được truy xuất trực tiếp từ bộ nhớ hệ điều hành thiết bị Galaxy S7 (`192.168.1.168:5555`).

### 1.1 Lệnh truy vấn đường dẫn cài đặt
```bash
adb -s 192.168.1.168:5555 shell "pm path com.blackhole.jx2mobile"
```
**Kết quả trả về:**
```
package:/data/app/com.blackhole.jx2mobile-k7BWijxAbp4qM4qbJv-52Q==/base.apk
```

### 1.2 Kiểm tra Split APKs
Lệnh `pm path` chỉ trả về duy nhất **1 tệp** `base.apk`. Không có các tệp phân tách (Split APKs như `split_config.arm64_v8a.apk`, `split_config.xxhdpi.apk`). Ứng dụng được đóng gói dạng **Monolithic Universal APK**.

### 1.3 Quá trình xuất tệp qua ADB
- **Lệnh thực thi:**
  ```bash
  adb -s 192.168.1.168:5555 pull /data/app/com.blackhole.jx2mobile-k7BWijxAbp4qM4qbJv-52Q==/base.apk research/vhtk2/pulled_apk/base.apk
  ```
- **Tốc độ truyền:** `7.7 MB/s` (Qua Wi-Fi ADB, thời gian hoàn tất: `26.029s`).
- **Kích thước tệp:** `209.220.485` bytes (~`199.53 MB`).

---

## 2. Bảng kiểm tra toàn vẹn mã băm (Cryptographic Hash Manifest)

| Tệp tin | Kích thước (Bytes) | Thuật toán băm | Giá trị băm (Hash Digest) |
| :--- | :---: | :---: | :--- |
| `base.apk` | `209.220.485` | **SHA-256** | `056C3B4BFE37B475FD28F5D2CA3D0D95BC0FD68261FB3AAAA52E3366182D6D02` |
| `base.apk` | `209.220.485` | **SHA-1** | `51D7C2FE0EF5DECD62D1EB8C726588EE59424DC6` |
| `base.apk` | `209.220.485` | **MD5** | `132616D19BCEB3A0E927A0B3D5D72B88` |

---

## 3. Thông số kỹ thuật đóng gói (Package Metadata)

Lệnh truy vấn: `adb shell "dumpsys package com.blackhole.jx2mobile"`

```yaml
PackageName: com.blackhole.jx2mobile
VersionCode: 67
VersionName: 1.0.32
MinSdkVersion: 21 (Android 5.0 Lollipop)
TargetSdkVersion: 35 (Android 15 Vanilla Ice Cream)
DataDirectory: /data/user/0/com.blackhole.jx2mobile
NativeLibraryDirectory: /data/app/com.blackhole.jx2mobile-k7BWijxAbp4qM4qbJv-52Q==/lib/arm64
PrimaryCpuAbi: arm64-v8a
InstalledBy: Google Play Store (com.android.vending)
FirstInstallTime: 2026-11-25 09:35:28
LastUpdateTime: 2026-11-25 09:35:28
```

---

## 4. Kiểm định chữ ký số & Tính toàn vẹn (Signature Audit)

Kiểm tra bằng công cụ chuyên dụng `inspect_apk_signature`:
- **Chữ ký APK Scheme v1 (JAR signing):** `Có` (Valid).
- **Chữ ký APK Scheme v2 (Full APK Signature):** `Có` (Valid).
- **Chữ ký APK Scheme v3 / v4:** `Không`.
- **Tính nhất quán nội tại (`self_consistent`):** `True`.
- **Certificate SHA-256 Digest:**
  `339258df0e9aa706ecf1fcf42eaba184c298259a04f3c43f8d0d4dad1881b3ac`
- **Nhận định pháp lý & kỹ thuật:** APK có chữ ký số hợp lệ của nhà phát hành, không có dấu hiệu bị can thiệp (tampering) hay tái đóng gói (re-packaging).

---

## 5. Chính sách bảo quản tài nguyên (Asset Isolation Policy)

Tuân thủ quy định `AGENTS.md` (Section 11 / `ATF-14-05`):
- Toàn bộ thư mục `research/vhtk2/pulled_apk/` và `research/vhtk2/extracted/` đã được bổ sung vào `.gitignore`.
- Tuyệt đối không commit tệp `base.apk` hoặc các tệp nhị phân giải nén vào kho mã nguồn Git của dự án.
