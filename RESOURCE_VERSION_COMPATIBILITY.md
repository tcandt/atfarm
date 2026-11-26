# RESOURCE_VERSION_COMPATIBILITY: Đối chiếu Phiên bản & Quan hệ Phụ thuộc

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Thẩm định tính tương thích phiên bản giữa APK cài đặt, tệp cấu hình hạt nhân, kịch bản VFS và máy chủ phân phối.  
> **Phân loại kết quả:** `[VERSION_MATCHED]` (Khớp nối 100% bằng chứng).

---

## 1. Ma trận Phiên bản Đa tầng (Multi-tier Version Matrix)

| Tầng hệ thống | Tham số phiên bản | Giá trị ghi nhận | Nguồn đối chiếu | Trạng thái tương thích |
| :--- | :--- | :---: | :--- | :---: |
| **Android Package Manifest** | `versionName` | `1.0.32` | `AndroidManifest.xml` (Dumpsys package) | Khớp 100% |
| **Android Build Code** | `versionCode` | `67` | `AndroidManifest.xml` (Dumpsys package) | Khớp 100% |
| **CDN Version Metadata** | `version` | `v1.0.32` | `https://dl.3cgame.vn/vhtk2/android-version.json`| Khớp 100% |
| **Runtime Client HUD Watermark**| `client_footer` | `v1.0.32` | OCR góc dưới màn hình S7 (`tools/current_screen.png`)| Khớp 100% |
| **Game Engine Core Version** | `RealVersion` | `338` | [config.ini](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/research/vhtk2/official_cdn/data.zip) trong `data.zip` | Khớp cấu hình client |
| **Internal Engine Revision** | `InternalVersion` | `1` | [config.ini](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/research/vhtk2/official_cdn/data.zip) trong `data.zip` | Khớp cấu hình client |
| **Kingsoft Protocol Build** | `Version` (Dumper) | `20121130` | [config.ini](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/research/vhtk2/official_cdn/data.zip) trong `data.zip` | Chuẩn giao thức JX2 |
| **Game Server Port** | `GameServPort` | `5622` | [config.ini](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/research/vhtk2/official_cdn/data.zip) trong `data.zip` | Cổng tiêu chuẩn |

---

## 2. Thứ tự Nạp Đè & Quan hệ Phụ thuộc giữa các Package (PAK Hierarchy)

Căn cứ tệp `package.ini` giải nén từ gói chính thức `data.zip`, thứ tự nạp đè tài nguyên được engine xử lý tuần tự từ 0 đến 9:

```
[Thấp nhất: Gói Cơ Bản] ---------------------------------------------> [Cao nhất: Gói Cập Nhật]
Index 9: update_horse.pak (Tọa kỵ, ngựa chiến)
Index 8: update_cn.pak    (Kỹ năng môn phái mới, ngoại trang)
Index 7: settings.pak     (Bảng cấu hình hệ thống - đã gộp vào data.zip)
Index 6: spr.pak          (Hoạt ảnh sprite nhân vật gốc)
Index 5: uimage.pak       (Giao diện UI và icon cơ bản)
Index 4: image.pak        (Texture cảnh quan môi trường)
Index 3: resource.pak     (Âm thanh, nhạc nền thế giới)
Index 2: update_c.pak     (Bản vá tổng hợp Client)
Index 1: maps_c.pak       (Dữ liệu bản đồ & địa hình Thành Đô)
Index 0: update_s.pak     (Kịch bản nhiệm vụ & lời thoại NPC - NẠP ĐÈ CAO NHẤT)
```

### Ý nghĩa Kỹ thuật với ATFarm:
1. `update_s.pak` (Index 0) là gói có độ ưu tiên cao nhất, chứa toàn bộ logic nhiệm vụ và lời thoại Dã Tẩu cập nhật mới nhất.
2. `maps_c.pak` (Index 1) cung cấp toàn bộ lưới tọa độ $(X, Y)$ mà tính năng tìm đường tự động của client sử dụng.
3. Không có sự xung đột hay mâu thuẫn phiên bản giữa APK `1.0.32` và kho tài nguyên CDN hiện hành.
