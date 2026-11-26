# EXPORT_LIMITATIONS_V2: Ranh giới Pháp lý, Quyền hạn & Giới hạn Sandbox V2

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Xác lập ranh giới kỹ thuật bất khả xâm phạm giữa tài nguyên CDN công khai và dữ liệu bảo mật trong Android Sandbox.  
> **Phân loại kết quả:** `[BLOCKED]` & `[VERIFIED]` (Tuân thủ nghiêm ngặt chuẩn mực bảo mật).

---

## 1. Ranh giới Phân định Giữa CDN Resource và Device Full Data

Cần phân biệt rõ ràng hai khái niệm thường bị nhầm lẫn:

1. **`CDN_RESOURCE_COMPLETE` (ĐÃ HOÀN TẤT 100%):**
   - Đã tải toàn bộ `3.511.634.904 bytes` các gói nhị phân `.pak`, `.zip`, `.ini` từ máy chủ phân phối chính thức của nhà phát hành (`https://dl.3cgame.vn/vhtk2/`).
   - Đã kiểm chứng tính toàn vẹn kích thước và tính mã băm SHA-256 cho từng tệp.
2. **`DEVICE_FULL_DATA_COMPLETE` (CHƯA THỂ ĐẠT ĐƯỢC - `BLOCKED`):**
   - Đòi hỏi phải trích xuất được toàn bộ thư mục `/data/user/0/com.blackhole.jx2mobile/` từ điện thoại Galaxy S7.
   - Thao tác này bị **chặn hoàn toàn bởi nhân Linux của Android OS (DAC - Discretionary Access Control)** vì ADB chỉ có quyền `uid=2000(shell)` trong khi thư mục game thuộc sở hữu độc quyền của UID ứng dụng.

---

## 2. Thẩm định Cơ chế Android Backup (`BackupRestoreConfirmation`)

1. **Khả năng khai báo:**  
   Manifest của game bật `ALLOW_BACKUP = true`, cho phép hệ điều hành tạo bản sao lưu.
2. **Rào cản bảo vệ thực tế:**  
   Khi gọi lệnh `bu backup` hoặc `adb backup`, Android OS chủ động chuyển focus sang ứng dụng hệ thống:
   `com.android.backupconfirm/.BackupRestoreConfirmation`
   - Màn hình này bắt buộc người dùng thực tế phải bấm nút "Sao lưu dữ liệu".
   - Mọi nỗ lực tự động hóa nhấn nút này bằng các lệnh chạm ADB không được phép (theo quy tắc Fail-Closed khi gặp hộp thoại bảo mật).
3. **Kết luận:** Dữ liệu nội bộ trên thiết bị không thể trích xuất tự động qua ADB mà không có sự đồng ý trực tiếp từ người vận hành trên máy vật lý.

---

## 3. Cam kết Tuân thủ Tuyệt đối (Strict Compliance Rules)

- **Không Root thiết bị Galaxy S7.**
- **Không Hook / Patch ứng dụng game.**
- **Không vượt cơ chế giải mã khối của Kingsoft PACK.**
- **Không suy đoán bừa bãi dữ liệu khi chưa đọc được.**
- **Không nâng cấp Blueprint lên v1.2 khi chưa hoàn tất kiểm chứng.**
