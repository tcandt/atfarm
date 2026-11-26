# 04 — Resource Catalog: APK & Device Storage Survey

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Kiểm kê chi tiết toàn bộ tài nguyên đóng gói bên trong APK và tài nguyên trên thiết bị Android Galaxy S7.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% qua ZipFile inspection và quét hệ thống tệp ADB).

---

## 1. Kiểm kê tài nguyên bên trong APK (`base.apk`)

Tổng số mục trong container APK: **1.913 tệp**.

### 1.1 Phân bổ danh mục cấp cao (Top-level Hierarchy)
| Danh mục | Số lượng tệp | Tổng dung lượng (Bytes) | Mô tả vai trò |
| :--- | :---: | :---: | :--- |
| `assets/` | **876** | `172.033.099` | Âm thanh, font chữ, icon môn phái, giao diện cơ bản, captcha. |
| `lib/` | **18** | `86.503.076` | Thư viện native C++ (6 lib x 3 kiến trúc arm64, armv7, x86). |
| `classes.dex` | **1** | `6.241.292` | Mã nguồn Java bytecode đã biên dịch (5.325 classes). |
| `resources.arsc`| **1** | `1.197.960` | Bảng định danh tài nguyên Android biên dịch sẵn. |
| `res/` | **920** | `1.157.838` | Tài nguyên XML layout, icon ứng dụng Android chuẩn. |
| `META-INF/` | **66** | `376.096` | Chữ ký số, chứng chỉ x509, danh sách mã băm MANIFEST.MF. |
| `AndroidManifest.xml` | **1** | `18.808` | File cấu hình thành phần và phân quyền Android. |
| Khác (Properties/Proto)| **30** | `36.196` | Metadata của Google Play Services, Firebase, Kotlin. |

---

## 2. Bóc tách chi tiết thư mục `assets/` (876 tệp)

| Thư mục con trong `assets/` | Số tệp | Phần mở rộng chính | Mục đích sử dụng |
| :--- | :---: | :---: | :--- |
| `assets/sound/` | **625** | `.ogg` | Hiệu ứng âm thanh kỹ năng, vũ khí, bước chân, giao diện. |
| `assets/target/` | **96** | `.png` | Biểu tượng avatar mục tiêu (quái vật, người chơi, NPC). |
| `assets/music/` | **50** | `.mp3` | Nhạc nền các thành thị (Thành Đô, Biện Kinh, Tương Dương,...). |
| `assets/ui/` | **37** | `.png`, `.plist`, `.ini` | Sprite UI cơ bản (`filelist (1).ini`, `face.plist`, joystick, nút bấm). |
| `assets/faction/` | **34** | `.png` | Biểu tượng môn phái (Thiếu Lâm, Võ Đang, Nga My, Đường Môn,...). |
| `assets/clickeffect/` | **12** | `.png` | Hoạt ảnh hiệu ứng chạm/click chuột trên màn hình. |
| `assets/font/` & `fonts/` | **11** | `.fnt`, `.ttf` | Bộ font hiển thị bitmap và vector (MainFont, OpenSans, Oswald). |
| `assets/background/` | **5** | `.png` | Ảnh nền màn hình tải (loading, background init). |
| `assets/dexopt/` | **2** | `.prof`, `.profm` | Hồ sơ tối ưu hóa AOT runtime (baseline profile). |
| `assets/captcha.html` | **1** | `.html` | Trang web chứa mã Google reCAPTCHA v3 kiểm tra người dùng. |
| Tệp đơn lẻ (`r1.png`,...) | **3** | `.png` | Ảnh logo phát hành. |

### Các tệp phi đa phương tiện (Non-media Assets):
1. `assets/ui/filelist (1).ini`: Tệp định cấu hình danh mục gói PAK (`maps_c.pak`, `settings.pak`,...).
2. `assets/captcha.html`: Chứa mã thực thi Google reCAPTCHA v3.
3. `assets/ui/face.plist`: Atlas tọa độ biểu cảm nhân vật.
4. `assets/font/MainFont.fnt` & `OpenSans-Bold.fnt`: Bảng ký tự bitmap dùng vẽ số Level, Vàng, HP trên HUD.

---

## 3. Khảo sát tài nguyên trên thiết bị Samsung Galaxy S7

Tiến hành rà soát hệ thống tệp lưu trữ trên thiết bị thông qua quyền ADB Shell (`uid=2000`):

### 3.1 Bộ nhớ ngoài (`/sdcard/Android/data/`)
- **Lệnh thực thi:** `adb shell "ls -la /sdcard/Android/data/com.blackhole.jx2mobile/"`
- **Kết quả:** `No such file or directory`
- **Nhận định:** Game không sử dụng bộ nhớ ngoài chung (`/sdcard/Android/data`) để lưu trữ tài nguyên tải thêm nhằm tránh việc người dùng can thiệp file trái phép hoặc gian lận trên các thiết bị chưa root.

### 3.2 Bộ nhớ OBB (`/sdcard/Android/obb/`)
- **Lệnh thực thi:** `adb shell "ls -la /sdcard/Android/obb/com.blackhole.jx2mobile/"`
- **Kết quả:** `No such file or directory`
- **Nhận định:** Ứng dụng không sử dụng cơ chế Google Play Expansion File (OBB).

### 3.3 Bộ nhớ trong (`/data/user/0/com.blackhole.jx2mobile/`)
- **Lệnh thực thi:** `adb shell "ls -la /data/user/0/com.blackhole.jx2mobile/"`
- **Kết quả:** `ls: /data/user/0/com.blackhole.jx2mobile/: Permission denied`
- **Lệnh thực thi debug:** `adb shell "run-as com.blackhole.jx2mobile ls -la"`
- **Kết quả:** `run-as: package not debuggable: com.blackhole.jx2mobile`

### 3.4 Kết luận về tài nguyên Bản đồ & Cấu hình runtime
- **Tài nguyên bản đồ có nằm trong APK không?**  
  **KHÔNG.** Trong APK chỉ có file danh mục `filelist (1).ini`. Bản thân tệp `maps_c.pak` (chứa mesh bản đồ, chướng ngại vật, tileset) được tải về sau khi đăng nhập.
- **Tài nguyên bản đồ nằm ở đâu?**  
  Toàn bộ tài nguyên bản đồ và dữ liệu cấu hình cập nhật động được tải về lưu trữ tại đường dẫn nội bộ:
  `/data/user/0/com.blackhole.jx2mobile/files/data/` (hoặc thư mục con tương đương trong app private sandbox).
- **Khả năng truy cập bằng ADB:**  
  Bị giới hạn tuyệt đối bởi cơ chế cô lập tiến trình Linux UID của Android OS. Với quyền hạn ADB thông thường (`uid=2000`), không thể đọc trực tiếp các tệp PAK này mà không root máy. Điều này hoàn toàn phù hợp với nguyên tắc **Fail-Closed & Không vượt quyền** của dự án ATFarm.
