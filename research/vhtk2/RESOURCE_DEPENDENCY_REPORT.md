# ATFarm Resource Dependency & Settings.pak Audit Report (Reconciled V2)

> **Dự án:** ATFarm — Blueprint v1.1  
> **Tuân thủ quy chuẩn:** AGENTS.md (Fail-Closed, Nguồn chân lý duy nhất).  
> **Mục tiêu:** Kiểm tra trực tiếp từ `data.zip/package.ini`, đối chiếu mã CRC32 và kích thước byte, làm rõ trạng thái `settings.pak`.

---

## 1. Dữ liệu Gốc Trích xuất Trực tiếp từ `data.zip/package.ini`

Tệp cấu hình nạp gói tài nguyên được đọc trực tiếp từ `data.zip` (SHA-256: `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a`):
- **Đường dẫn trong ZIP:** `package.ini`
- **Kích thước gốc (Uncompressed Size):** 174 bytes
- **Kích thước nén (Compressed Size):** 111 bytes
- **Mã kiểm tra CRC32:** `0x28d32e8e`

### Nội dung Nguyên bản (Raw Text):
```ini
[Package]
Path=\data
0=update_s.pak
1=maps_c.pak
2=update_c.pak
3=resource.pak
4=image.pak
5=uimage.pak
6=spr.pak
7=settings.pak
8=update_cn.pak
9=update_horse.pak
```

### Đối chiếu với Khai báo trong Base APK (`assets/ui/filelist (1).ini`):
- Trong Base APK, tệp `assets/ui/filelist (1).ini` khai báo `PakCount=10`, từ `0=update_s.pak` đến `7=font.pak`, `8=settings.pak`, `9=data.zip`.
- Trong `data.zip/package.ini` tải về từ CDN:
  - `0=update_s.pak`
  - `1=maps_c.pak`
  - `2=update_c.pak`
  - `3=resource.pak`
  - `4=image.pak`
  - `5=uimage.pak`
  - `6=spr.pak`
  - `7=settings.pak`
  - `8=update_cn.pak`
  - `9=update_horse.pak`
- **Phát hiện đối chiếu quan trọng:**
  1. `font.pak` không nằm trong danh mục `package.ini` của `data.zip`, nhưng có mặt trên CDN và có trong `filelist.ini`.
  2. `update_cn.pak` và `update_horse.pak` được khai báo chính thức tại index `8` và `9`.
  3. `settings.pak` được khai báo chính thức tại index `7` (hoặc `8` trong APK).

---

## 2. Kiểm định Trạng thái `settings.pak`

> [!CAUTION]
> **Hiệu chuẩn Bắt buộc (CA-02):**
> Tuyệt đối không giả định `settings.pak` đã bị thay thế hoặc hợp nhất vào `data.zip`.

1. **Bằng chứng Cấu hình:** Cả `assets/ui/filelist (1).ini` (APK) và `data.zip/package.ini` (CDN) đều định danh tường minh `settings.pak`.
2. **Thực nghiệm Truy vấn HTTP:**
   - URL: `https://dl.3cgame.vn/vhtk2/settings.pak`
   - Phản hồi: **HTTP/1.1 404 Not Found**
   - SHA-256: `NONE`
3. **Phân loại Kỹ thuật Chuẩn mực:**
   - **Trạng thái URL:** `NOT_FOUND_AT_TESTED_URL`
   - **Trạng thái Thay thế:** `REPLACEMENT_STATUS_UNKNOWN`
   - **Mức độ Phụ thuộc:** `RESOURCE_DEPENDENCY_UNRESOLVED`

---

## 3. Ngữ nghĩa Thứ tự Nạp PAK (Package Override Semantics)

- Danh mục `package.ini` đánh số từ `0` đến `9`.
- Về mặt lý thuyết động cơ Kingsoft:
  - Có thể nạp tuần tự Top-Down (file đầu tiên giữ ưu tiên).
  - Hoặc nạp Bottom-Up (file sau ghi đè file trước, ví dụ `update_s.pak` hoặc `update_c.pak` đè lên `resource.pak`).
- **Phân loại Hiện trạng:** `OVERRIDE_ORDER_UNVERIFIED` / `SEMANTICS_UNKNOWN`.
- Không tự suy diễn số thứ tự là quyền ưu tiên tuyệt đối khi chưa có runtime trace của hàm `KPakFile::Open`.

---

## 4. Đánh giá Mức độ Tương thích Phiên bản

| Thành phần | Phiên bản | Nguồn Bằng chứng | Đánh giá |
| :--- | :---: | :--- | :---: |
| Base APK | v1.0.32 (67) | `AndroidManifest.xml` | `VERIFIED` |
| CDN Manifest | v1.0.32 | `filelist.ini` | `VERIFIED` |
| Engine RealVersion | 338 | `data.zip/config.ini` | `VERIFIED` |
| Engine InternalVersion | 1 | `data.zip/config.ini` | `VERIFIED` |
| settings.pak | Vắng mặt (404) | Thử nghiệm mạng CDN | `UNRESOLVED` |

**Kết luận:** Đạt mức `STATIC_COMPATIBILITY_PARTIAL_PROVEN`. Việc thiếu `settings.pak` trên CDN không ngăn cản khởi chạy nếu game engine có cơ chế fallback, nhưng không thể tuyên bố 100% MATCHED trước khi có phiên kết nối runtime thành công.
