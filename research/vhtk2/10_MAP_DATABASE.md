# 10 — Map Database: World Map, Local Scenes & Coordinate Systems

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát hệ thống bản đồ trò chơi, cơ chế tọa độ 2.5D, hệ thống bản đồ thu nhỏ (MiniMap) và lưu trữ tài nguyên cảnh quan.  
> **Phân loại kết quả:** `[OBSERVED]` & `[STATIC_ONLY]` (Quan sát tọa độ HUD thực tế và lớp C++ `KUiMiniMap`).

---

## 1. Hệ thống Phân cấp Bản đồ (Map Hierarchy)

Võ Hiệp Truyền Kỳ II Mobile kế thừa kiến trúc thế giới mở nhiều phân khu (Sub-worlds / Scenes):

```
                                [ THẾ GIỚI VÕ LÂM ]
                                         |
     +-------------------+---------------+-------------------+
     |                   |                                   |
[Đại Đô Thị]       [Thôn Làng Tân Thủ]                 [Bản Đồ Môn Phái]
- Thành Đô         - Giang Tân Thôn                    - Thiếu Lâm Tự
- Biện Kinh        - Ba Lăng Huyện                     - Võ Đang Phái
- Tương Dương      - Vĩnh Lạc Trấn                     - Nga My Phái
- Phượng Tường     - Chu Tiên Trấn                     - Đường Môn
- Đại Lý           - Thạch Cổ Trấn                     - Cái Bang, Dương Môn...
     |
     +---> [Vùng Ngoại Ô / Cổng Thành] ---> [Bãi Quái Luyện Công (Cấp 1 - 90)]
```

---

## 2. Bản đồ Trọng tâm Tân thủ: Thành Đô (Chengdu City)

Thành Đô là trung tâm khởi đầu quan trọng bậc nhất cho tân thủ và chuỗi nhiệm vụ Dã Tẩu:
- **Tên hiển thị trên HUD:** `Thành Đô`
- **Tọa độ quan sát trên frame thiết bị S7:** `(204/221)`
- **Hệ tọa độ:**
  - Hệ trục 2.5D Isometric: Tọa độ $X$ và $Y$ biểu thị vị trí ô gạch (tile coordinates) trong thế giới game.
  - Vị trí trung tâm sầm uất: Khu vực `(200..220 / 210..230)`. Nơi tập trung Dã Tẩu, Xa phu, Hoàng Đại Thần, Tiền trang.
- **Cơ chế dịch chuyển Xa phu:**
  - Kết nối trực tiếp đến các thành thị khác: Biện Kinh, Tương Dương, Phượng Tường, Đại Lý.
  - Kết nối đến cổng các môn phái.

---

## 3. Kiến trúc C++ Quản lý Bản đồ (`KUiMiniMap` & `KSubWorldSet`)

Phân tích nhị phân thư viện `libMyGame.so` chỉ rõ:
- `KSubWorldSet`: Lớp quản lý nạp và giải phóng các phân vùng cảnh quan thế giới (Sub-world scenes).
- `KUiMiniMap`: Thành phần điều khiển bản đồ thu nhỏ ở góc trên bên phải màn hình:
  - `KUiMiniMap::UpdateSceneTimeInfo`: Cập nhật thời gian thực và thời tiết trong cảnh.
  - `KUiMiniMap::m_InputPos`: Quản lý tọa độ mục tiêu mà người chơi nhập thủ công để tự động tìm đường (Auto-pathfinding).
- **Tính năng trên giao diện MiniMap:**
  - `Tìm NPC`: Liệt kê toàn bộ NPC trong thành và tự động di chuyển khi click.
  - `Tìm map`: Danh mục các cổng chuyển tiếp sang map liền kề.
  - `Nhập tọa độ`: Cửa sổ cho phép nhập trực tiếp $(X, Y)$ để nhân vật tự động chạy tới.
  - `Bản đồ thế giới`: Mở toàn cảnh bản đồ đại lục Trung Nguyên.

---

## 4. Cơ chế Lưu trữ Tài nguyên Bản đồ (`maps_c.pak`)

1. **Vị trí lưu trữ:**  
   Bản đồ trò chơi **không được nén trong APK**. Toàn bộ địa hình, chướng ngại vật (obstacle grid), texture mặt đất và mô hình 3D/2.5D của các thành thị được đóng gói trong tệp:
   `\data\maps_c.pak`
2. **Cơ chế cập nhật:**  
   Tệp này được tải từ CDN cập nhật (`https://dl.3cgame.vn/vhtk2/`) trong lần đầu khởi động game và lưu trữ trong bộ nhớ nội bộ `/data/user/0/com.blackhole.jx2mobile/files/data/`.
3. **Ý nghĩa vận hành với ATFarm:**  
   ATFarm không cần trích xuất tệp nhị phân `maps_c.pak` để dựng mô hình 3D phức tạp; thay vào đó, hệ thống tận dụng **chính tính năng Auto-pathfinding của Game Client** (nhấn vào tên NPC trên menu hoặc gửi tọa độ qua UI) để di chuyển nhân vật một cách tự nhiên và an toàn tuyệt đối.
