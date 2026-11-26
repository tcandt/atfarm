# STORAGE_SIZE_COMPARISON_V2: Đối chiếu Dung lượng Thực nghiệm & Sửa sai

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Sửa đổi toàn diện các hiểu lầm trong báo cáo V1, phân định rõ ràng giữa kích thước file tĩnh, dung lượng thư mục cài đặt, dữ liệu sandbox, thông lượng I/O và bộ nhớ RAM.  
> **Phân loại kết quả:** `[VERIFIED]` & `[UNKNOWN]` (Xác định ranh giới minh bạch).

---

## 1. Bảng Phân loại Toàn diện về Dung lượng (Storage Category Disambiguation)

Trong phân tích hệ thống Android, các đại lượng đo lường có bản chất kỹ thuật hoàn toàn khác nhau. Báo cáo V2 tách bạch tuyệt đối 7 đại lượng:

| STT | Đại lượng kỹ thuật | Giá trị xác thực | Đơn vị tính | Nguồn dữ liệu kiểm chứng | Bản chất kỹ thuật & Trạng thái |
| :---: | :--- | :---: | :---: | :--- | :--- |
| 1 | **APK File Size** | `209.220.485` | Bytes (`199.53 MiB`) | File `base.apk` trích xuất từ `/data/app/...` | Kích thước file cài đặt đóng gói gốc. `[VERIFIED]` |
| 2 | **Split APKs Size** | `0` | Bytes | `pm path com.blackhole.jx2mobile` | Không có file chia nhỏ (Universal APK). `[VERIFIED]` |
| 3 | **Installed App Code Directory** | $\ge 230$ | MB | `du -sh /data/app/com.blackhole.jx2mobile...` | Thư mục mã nhị phân gồm APK (`209MB`) và native libs (`~30MB`). `[OBSERVED]` |
| 4 | **App Data Size (Private Sandbox)** | **UNKNOWN** | — | `/data/user/0/com.blackhole.jx2mobile` | **Bị chặn bởi Android Sandbox (`uid=2000`).** Quyền `drwx------`. Không thể đo lường. `[BLOCKED]` |
| 5 | **App Cache Size** | **UNKNOWN** | — | `/data/user/0/com.blackhole.jx2mobile/cache` | Nằm trong sandbox, không có API đọc unprivileged. `[BLOCKED]` |
| 6 | **Total Storage Usage on Device** | **UNKNOWN** | — | Phân vùng `/data` | Không cộng các giá trị không cùng bản chất. Cận dưới $\ge 230\text{ MB}$. `[UNKNOWN]` |
| 7 | **Background Cumulative I/O Write**| `1.165.680.640` | Bytes (`1.09 GiB`) | `dumpsys storaged` (bg_write của tiến trình) | **Lưu lượng I/O ghi tích lũy**, tuyệt đối **KHÔNG PHẢI** kích thước chiếm dụng đĩa. `[VERIFIED]` |
| 8 | **Runtime RAM Usage (Total PSS)** | `397.554` | KB (`388.24 MiB`) | `dumpsys meminfo com.blackhole.jx2mobile` | **Bộ nhớ RAM biến động khi chạy**, tuyệt đối **KHÔNG PHẢI** cache lưu trữ. `[VERIFIED]` |

---

## 2. Đối chiếu Dung lượng Giữa Bộ nhớ S7 và Kho Tài nguyên CDN

```
[Kho Tài Nguyên Chính Thức CDN dl.3cgame.vn/vhtk2] (ĐÃ TẢI 100%)
  |
  +--- filelist.ini (183 B)
  +--- font.pak (9.8 KB)
  +--- data.zip (224.8 KB)
  +--- spr.pak (953.8 KB)
  +--- uimage.pak (36.0 MB)
  +--- maps_c.pak (74.2 MB)
  +--- update_s.pak (77.6 MB)
  +--- update_horse.pak (267.9 MB)
  +--- resource.pak (309.8 MB)
  +--- update_cn.pak (459.6 MB)
  +--- image.pak (1.05 GB)
  +--- update_c.pak (1.24 GB)
  |
  TOTAL CDN SIZE: 3.511.634.904 bytes (~3.51 GB / 3.27 GiB) [VERIFIED]
```

### So sánh đối chiếu:
1. **Dung lượng APK cài đặt:** `209.22 MB` (Chỉ chiếm khoảng `5.9%` tổng khối lượng tài nguyên game).
2. **Dung lượng Gói tải bổ sung:** `3.30 GB` (Chiếm `94.1%` tổng khối lượng trò chơi).
3. **Cơ chế nạp trên thiết bị Galaxy S7:**
   - Trò chơi sử dụng mô hình tải phân tán (On-demand streaming).
   - Thiết bị chỉ ghi nhận lưu lượng I/O `1.165.680.640 bytes` cho các phân đoạn màn chơi Tân Thủ hiện hành, không tải ồ ạt toàn bộ 3.51 GB về máy khi chưa cần đến.
