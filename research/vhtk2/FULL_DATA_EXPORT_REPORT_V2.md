# FULL_DATA_EXPORT_REPORT_V2: Võ Hiệp Truyền Kỳ II Mobile (ATFarm)

> **Dự án:** ATFarm — Blueprint v1.1  
> **Giai đoạn:** Full Resource Acquisition & Independent Verification V2  
> **Thiết bị khảo sát:** Samsung Galaxy S7 (`SM-G930F`, Android 10, SDK 29, CPU `arm64-v8a`)  
> **Kênh ADB:** `192.168.1.168:5555`  
> **Package mục tiêu:** `com.blackhole.jx2mobile` (Version `1.0.32`, Build Code `67`)  
> **Thời điểm nghiệm thu:** 2026-11-26  
> **Tiêu chuẩn nghiệm thu:**  
> - **Base APK từ thiết bị S7:** `APK_EXPORT_COMPLETE` (`[VERIFIED]`)  
> - **Bộ tài nguyên CDN nhà phát hành:** `CDN_RESOURCE_COMPLETE` (`[VERIFIED]`)  
> - **Dữ liệu cục bộ trong Sandbox S7:** `RESOURCE_ACCESS_BLOCKED` (`[BLOCKED]`)  
> - **Tổng trạng thái thiết bị:** **CHƯA ĐẠT `DEVICE_FULL_DATA_COMPLETE`** (Do rào cản Sandbox Android không root)

---

## 1. Sửa đổi Toàn diện Báo cáo Lưu trữ Galaxy S7 (Sửa lỗi V1)

Báo cáo V1 đã nhầm lẫn giữa I/O luồng dữ liệu và dung lượng lưu trữ tĩnh, cũng như suy đoán trạng thái cache từ RAM. Báo cáo V2 tách biệt hoàn toàn các số liệu dựa trên đúng bản chất kỹ thuật:

| Chỉ số kỹ thuật | Giá trị thực nghiệm | Đơn vị chuẩn | Nguồn dữ liệu xác thực | Bản chất kỹ thuật & Nhận định |
| :--- | :---: | :---: | :--- | :--- |
| **1. APK Size** | `209.220.485` | `199.53 MiB` (`209.22 MB`) | `/data/app/.../base.apk` (ADB `pm path`) | Dung lượng file cài đặt Base APK nguyên bản xuất từ S7. `[VERIFIED]` |
| **2. Split APKs Size** | `0` | `0 MB` | ADB `pm path` (chỉ có 1 file duy nhất) | Ứng dụng đóng gói dạng Monolithic Universal APK. `[VERIFIED]` |
| **3. Installed App Directory** | $\ge 230$ | $\ge 230\text{ MB}$ | `du -sh /data/app/com.blackhole.../` | Gồm Base APK (`209MB`) và thư viện native `lib/arm64` (~`30MB`). `[OBSERVED]` |
| **4. App Data Size** | **UNKNOWN** | — | `/data/user/0/com.blackhole.jx2mobile` | **Bị chặn bởi Android Sandbox (`uid=2000`).** Quyền `drwx------`. Không thể đo lường hợp lệ mà không root. `[BLOCKED]` |
| **5. App Cache Size** | **UNKNOWN** | — | `/data/user/0/com.blackhole.../cache` | Nằm trong sandbox ứng dụng, không có API đọc trực tiếp từ shell unprivileged. `[BLOCKED]` |
| **6. Total Storage Usage** | **UNKNOWN** | — | Phân vùng `/data` | Không thể cộng các giá trị suy đoán. Chỉ xác định được cận dưới $\ge 230\text{ MB}$. `[UNKNOWN]` |
| **7. Cumulative I/O Write**| `1.165.680.640` | `1.09 GiB` (`1.17 GB`) | `dumpsys storaged` (chỉ số bg_write) | **Lưu lượng ghi I/O tích lũy** của tiến trình, **KHÔNG PHẢI** kích thước chiếm dụng đĩa. `[VERIFIED]` |
| **8. Runtime RAM Usage** | `397.554` | `388.24 MiB` (`397.55 MB`) | `dumpsys meminfo` (Total PSS) | **Bộ nhớ RAM biến động khi đang chạy**, tuyệt đối **KHÔNG PHẢI** cache lưu trữ. `[VERIFIED]` |

---

## 2. Kết quả Thu thập Tài nguyên Kênh Chính thức (Publisher CDN)

Thực hiện tải thực tế 100% nội dung (Full Content Download) qua công cụ `Download Manager V2`, ghi file tạm `.part`, kiểm tra Content-Length, và tính mã băm SHA-256 trên tệp hoàn tất:

- **Tổng dung lượng đã tải và kiểm chứng thành công:** **`3.511.634.904` bytes** (`3.270 GiB` / `3.512 GB`).
- **Tốc độ tải trung bình:** `75 - 82 MB/s`.
- **Tổng số gói tài nguyên hoàn thành:** **12 gói** (gồm 10 gói PAK, 1 gói cấu hình `data.zip`, 1 manifest `filelist.ini`).
- **Gói không tìm thấy:** `settings.pak` trả về `HTTP 404 Not Found` tại URL `https://dl.3cgame.vn/vhtk2/settings.pak`.

### Bảng Kiểm toán Chi tiết Toàn bộ Gói Tài nguyên CDN:

| STT | Tên gói | Kích thước (Bytes) | Kích thước (MB) | Mã băm SHA-256 | Định dạng Archive | Số lượng Entry | Trạng thái Nghiệm thu |
| :---: | :--- | :---: | :---: | :--- | :---: | :---: | :---: |
| 1 | `filelist.ini` | `183` | `0.00 MB` | `d84e20db350cfde77f4ca65dd9c73d7c1640631ebbba13f46c64f40fefd54fca` | Text / INI | N/A | `CONTENT_VERIFIED` |
| 2 | `data.zip` | `224.800` | `0.21 MB` | `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a` | Standard ZIP | 3 files | `CONTENT_VERIFIED` |
| 3 | `font.pak` | `9.835` | `0.01 MB` | `c88d9ba553dbf87dc079ac96f7b78b1b1b7066818173a6126bcb968d481d9f8d` | PACK v3 | 3 entries | `CONTENT_VERIFIED` |
| 4 | `spr.pak` | `953.763` | `0.91 MB` | `c661a2b9013d3d4deafcebec84e656137d90333df0e9b57819d9aead90e130da` | PACK v3 | 211 entries | `CONTENT_VERIFIED` |
| 5 | `uimage.pak` | `35.962.861` | `34.30 MB` | `6f5f8f41b04ee0e142c6079166f86fa6eeef55e3bf816f8f36f41a64f37af379` | PACK v3 | 3.257 entries | `CONTENT_VERIFIED` |
| 6 | `maps_c.pak` | `74.237.302` | `70.80 MB` | `dceabf2f1728cb59718284a8ea714f6b049e1dd84b2fe8d0b765ab9203f1635c` | PACK v3 | 60.518 entries | `CONTENT_VERIFIED` |
| 7 | `update_s.pak` | `77.624.034` | `74.03 MB` | `8c2862f933687d8e9869e90de333fb90c4f468f437082fb8e65ba53853c15cc2` | PACK v3 | 9.273 entries | `CONTENT_VERIFIED` |
| 8 | `update_horse.pak`| `267.888.260`| `255.48 MB` | `39bcd3180502bc02a923268e2f311b03d98aa8f67572d05a0ffa6c733e751433` | PACK v3 | 4.828 entries | `CONTENT_VERIFIED` |
| 9 | `resource.pak` | `309.810.037` | `295.46 MB` | `96b4fe695401786a5f0723ab2e2ef6dc7b92cd658056b3d73a558225ca30ef05` | PACK v3 | 2.686 entries | `CONTENT_VERIFIED` |
| 10 | `update_cn.pak`| `459.584.960` | `438.29 MB` | `b2445b64847b279276963aba8e35b62e8aef188a97f892d1117d1580e9fbb633` | PACK v3 | 10.736 entries| `CONTENT_VERIFIED` |
| 11 | `image.pak` | `1.048.615.358`| `1000.04 MB` | `0efe0f6c3d8bd265f16065a6de776667439af7229e92ca96be66d98728dc2fe5` | PACK v3 | 27.245 entries| `CONTENT_VERIFIED` |
| 12 | `update_c.pak` | `1.236.723.511`| `1179.43 MB` | `53e364235e3c6303be9b9715753a7e53540a3d7595067b28353e8a10cdc0bc8f` | PACK v3 | 14.072 entries| `CONTENT_VERIFIED` |
| 13 | `settings.pak` | `0` (404) | `0 MB` | Không có (HTTP 404) | Không xác định | 0 | `UNKNOWN` (HTTP 404)|

---

## 3. Khảo sát Cấu trúc Archive Định dạng PACK v3

Phân tích cấu trúc nhị phân của toàn bộ 10 tệp `.pak` đã tải:
1. **Magic Header:** 4 bytes ASCII `PACK` (`0x50 0x41 0x43 0x4B`).
2. **Item Count:** 4 bytes `uint32` (little-endian) nằm tại offset `0x04` biểu thị chính xác số lượng tệp con.
3. **Index Offset:** 4 bytes `uint32` nằm tại offset `0x08` trỏ tới bảng chỉ mục đặt tại cuối tệp.
4. **Header Size:** 4 bytes `uint32` (giá trị chuẩn: `32` bytes).
5. **Cấu trúc Bảng Chỉ mục (Index Table):**
   - Đặt tại `[Index Offset .. File Size]`.
   - Mỗi bản ghi chỉ mục gồm đúng `16 bytes`:
     - `uint32 id`: Mã băm tên tệp hoặc ID định danh.
     - `uint32 data_offset`: Tọa độ bắt đầu dữ liệu nén trong file.
     - `uint32 uncompressed_size`: Kích thước gốc sau giải nén.
     - `uint32 compressed_size_and_flags`: Kích thước nén và cờ nén (0x20).
6. **Tổng số Entry kiểm kê được:** **132.829 tệp con** phân bổ trên 10 gói PAK.

---

## 4. Kết luận Nghiệm thu Chính thức

1. **Hoàn tất Thu thập Kênh CDN (`CDN_RESOURCE_COMPLETE`):**
   - Đã tải thực tế, lưu trữ riêng biệt, kiểm tra kích thước và tính mã băm SHA-256 cho toàn bộ `3.511.634.904 bytes` tài nguyên nhà phát hành công bố.
   - Không còn tình trạng chỉ kiểm tra metadata qua HTTP HEAD.
2. **Minh bạch về Giới hạn Thiết bị (`RESOURCE_ACCESS_BLOCKED`):**
   - Báo cáo xác định rõ ranh giới: Dữ liệu bên trong thư mục `/data/user/0/...` trên điện thoại Samsung S7 vẫn bị cô lập bởi cơ chế bảo mật của Android OS.
   - Tuyệt đối **không báo cáo `DEVICE_FULL_DATA_COMPLETE`** khi chưa trích xuất được trực tiếp từ bộ nhớ máy.
3. **Kế hoạch Blueprint:** Giữ nguyên phiên bản Blueprint ATFarm v1.1, không nâng lên v1.2 cho đến khi toàn bộ kịch bản Task Engine kiểm chứng xong trên môi trường thực tế.
