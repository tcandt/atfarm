# EXPORT_LIMITATIONS: Ranh giới Phân quyền & Giới hạn Export Dữ liệu

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Báo cáo chi tiết các giới hạn kỹ thuật, phân quyền hệ điều hành Android và cơ sở pháp lý khiến dữ liệu App Data cục bộ không thể export trực tiếp qua ADB.  
> **Phân loại kết quả:** `[BLOCKED]` (Rào cản bảo mật tiêu chuẩn Android OS).

---

## 1. Rào cản Bảo mật Android Sandbox (Linux UID Isolation)

### 1.1 Hiện tượng Kỹ thuật Thực tế
1. **Lệnh truy cập thư mục riêng:**
   ```bash
   adb -s 192.168.1.168:5555 shell "ls -la /data/user/0/com.blackhole.jx2mobile/"
   ```
   **Kết quả:** `ls: /data/user/0/com.blackhole.jx2mobile/: Permission denied`
2. **Lệnh kiểm tra công cụ gỡ lỗi (run-as):**
   ```bash
   adb -s 192.168.1.168:5555 shell "run-as com.blackhole.jx2mobile"
   ```
   **Kết quả:** `run-as: package not debuggable: com.blackhole.jx2mobile`

### 1.2 Nguyên nhân Cốt lõi:
- Hệ điều hành Android hoạt động dựa trên cơ chế Multi-user Sandbox của nhân Linux. Mỗi ứng dụng được cấp một User ID riêng biệt (`u0_a...`).
- Phiên làm việc của Android Debug Bridge (ADB) chạy dưới tài khoản `uid=2000(shell)`.
- Theo quyền hạn tập tin Linux, thư mục `/data/user/0/com.blackhole.jx2mobile/` có quyền `drwx------` (chỉ duy nhất UID sở hữu ứng dụng mới có quyền đọc/ghi).
- Do game là bản chính thức (Release Build, `android:debuggable="false"`), công cụ `run-as` bị hệ thống từ chối thực thi.

---

## 2. Thử nghiệm Cơ chế `adb backup` & Rào cản Xác nhận Người dùng

### 2.1 Hiện tượng Kỹ thuật Thực tế
Khi kích hoạt lệnh sao lưu hệ thống:
```bash
adb shell "bu backup -f /sdcard/backup.ab com.blackhole.jx2mobile"
```
Hệ thống Android hiển thị màn hình toàn cảnh:
- `mCurrentFocus = Window{... com.android.backupconfirm/.BackupRestoreConfirmation}`

### 2.2 Rào cản An toàn:
- Màn hình `BackupRestoreConfirmation` được Android OS thiết kế để ngăn chặn các phần mềm độc hại tự động trích xuất dữ liệu người dùng.
- Màn hình này yêu cầu **sự can thiệp thể chất trực tiếp từ ngón tay người dùng** trên màn hình cảm ứng để bấm nút "Sao lưu dữ liệu của tôi" (Back up my data).
- Tuân thủ quy tắc ứng xử của dự án ATFarm:
  - **Không tự ý giả lập thao tác chạm để bypass hộp thoại xác nhận bảo mật của hệ điều hành.**
  - **Không can thiệp vào tiến trình bảo mật.**
- Do đó, lệnh sao lưu tự động qua ADB không thể hoàn tất độc lập mà không có người vận hành phê duyệt.

---

## 3. Ranh giới Nghiêm cấm Tuyệt đối theo `AGENTS.md`

| Hành vi kỹ thuật tiềm năng | Trạng thái chính sách ATFarm | Lý do nghiêm cấm |
| :--- | :---: | :--- |
| **Root thiết bị Galaxy S7** (`su`, Magisk) | **NGHIÊM CẤM** | Thay đổi tính toàn vẹn của thiết bị, gây mất an toàn hệ thống và rủi ro bị game chặn do phát hiện môi trường root. |
| **Hook hoặc Patch APK** (Frida, Xposed) | **NGHIÊM CẤM** | Vi phạm trực tiếp điều khoản dịch vụ của game; vi phạm nguyên tắc "Fail-Closed & Không can thiệp kết quả trò chơi". |
| **Can thiệp RAM runtime** (`/proc/[pid]/mem`) | **NGHIÊM CẤM** | Tiềm ẩn nguy cơ crash game và vi phạm quy định chống can thiệp nhị phân. |
| **Thu thập Token / Thông tin đăng nhập** | **NGHIÊM CẤM** | Vi phạm quyền riêng tư và an toàn tài khoản người dùng. |

---

## 4. Chiến lược Thích ứng Hợp lý (Compliant Adaptive Strategy)

1. **Ghi nhận trạng thái chính xác:**
   - Đánh dấu trạng thái tài nguyên cục bộ trên S7 là **`RESOURCE_ACCESS_BLOCKED`**.
   - Tuyệt đối không gian lận hoặc báo cáo `FULL DATA COMPLETE`.
2. **Khai thác Kênh Phân phối Hợp pháp (Official CDN):**
   - Thay vì cố gắng vượt rào sandbox để lấy file PAK từ điện thoại, ATFarm sử dụng danh mục và dữ liệu tải về từ **chính máy chủ CDN công khai của nhà phát hành** (`https://dl.3cgame.vn/vhtk2/`), đảm bảo 100% tệp tin thu được là nguyên bản và hợp pháp.
3. **Vận hành Tự động qua Kênh Quang học (Optical Vision):**
   - Task Engine vận hành dựa trên việc quan sát trực tiếp màn hình (`screencap` + `RapidOCR`), hoàn toàn không phụ thuộc vào việc phải giải mã hay đọc trực tiếp các tệp `.pak` bên trong điện thoại.
