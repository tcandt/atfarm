# 09 — NPC Database: Non-Player Characters & Interactive Dialogs

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát danh mục NPC, tọa độ phân bố, hình ảnh đại diện, kịch bản hội thoại và cơ chế tương tác tại các thành thị lớn (trọng tâm Thành Đô).  
> **Phân loại kết quả:** `[OBSERVED]` (Xác thực 100% qua tính năng "Tìm NPC" trên màn hình Galaxy S7).

---

## 1. Danh mục NPC Thành Đô (Chengdu City Registry)

Thông qua chức năng bản đồ hệ thống ("Tìm NPC" tại Thành Đô) quan sát được trên màn hình thiết bị S7, hệ thống đã lập danh mục đầy đủ các NPC thường trực:

| STT | Tên NPC | Tọa độ ước tính | Chức năng nghiệp vụ | Tùy chọn tương tác quan sát được | Trạng thái |
| :---: | :--- | :---: | :--- | :--- | :---: |
| 1 | **Dã Tẩu** | Trung tâm Thành Đô | Giao nhận chuỗi nhiệm vụ Dã Tẩu | `Bái kiến Dã Tẩu`, `Xem nhiệm vụ`, `Hủy nhiệm vụ` | `[OBSERVED]` |
| 2 | **Hoàng Đại Thần** | (215/220) | Hướng dẫn tân thủ, tiếp dẫn hoạt động | `Hỏi đường`, `Nhận phúc lợi tân thủ` | `[OBSERVED]` |
| 3 | **Chủ Tiệm vũ khí** | (200/215) | Mua bán vũ khí sơ cấp, sửa chữa trang bị | `Mua vũ khí`, `Bán vật phẩm`, `Sửa trang bị` | `[OBSERVED]` |
| 4 | **Chủ Dược điếm** | (205/218) | Mua bán dược phẩm hồi phục (Máu, Mana)| `Mua dược phẩm`, `Bán thảo dược` | `[OBSERVED]` |
| 5 | **Chủ Tạp hóa** | (208/212) | Mua bán phù về thành, vật dụng hỗ trợ | `Mua tạp hóa`, `Mua Thổ Địa Phù` | `[OBSERVED]` |
| 6 | **Chủ Tiệm Nam phục** | (212/210) | Mua bán quần áo, giáp trụ cho nhân vật Nam| `Mua trang phục`, `Sửa trang phục` | `[OBSERVED]` |
| 7 | **Chủ Tiệm Nữ phục** | (214/210) | Mua bán trang phục cho nhân vật Nữ | `Mua trang phục`, `Sửa trang phục` | `[OBSERVED]` |
| 8 | **Chủ Kim hoàn** | (218/215) | Mua bán trang sức (Nhẫn, Dây chuyền, Bội) | `Mua trang sức`, `Chế tác ngọc` | `[OBSERVED]` |
| 9 | **Chủ tiền trang** | (210/225) | Giao dịch ngân phiếu, đổi vàng/bạc | `Đổi tiền`, `Gửi tiền bảo hộ` | `[OBSERVED]` |
| 10 | **Thủ kho Bắc** | Khu vực Bắc | Gửi và rút vật phẩm cất giữ trong rương | `Mở hòm đồ cá nhân`, `Mở khóa rương` | `[OBSERVED]` |
| 11 | **Thủ kho Tây** | Khu vực Tây | Gửi và rút vật phẩm cất giữ trong rương | `Mở hòm đồ cá nhân`, `Mở khóa rương` | `[OBSERVED]` |
| 12 | **Thủ kho Nam** | Khu vực Nam | Gửi và rút vật phẩm cất giữ trong rương | `Mở hòm đồ cá nhân`, `Mở khóa rương` | `[OBSERVED]` |
| 13 | **Xa phu** | Gần các cổng thành | Dịch chuyển nhanh giữa các thành và thôn | `Đi Biện Kinh`, `Đi Tương Dương`, `Đi Môn phái` | `[OBSERVED]` |
| 14 | **Bạch Hiểu Sinh** | (202/222) | Tra cứu thông tin võ lâm, sự kiện máy chủ| `Hỏi tin tức`, `Xem bảng xếp hạng` | `[OBSERVED]` |
| 15 | **Đại sứ công thành** | Khu quảng trường | Đăng ký và tham gia sự kiện Công Thành Chiến| `Xem lịch công thành`, `Đăng ký bang hội` | `[OBSERVED]` |
| 16 | **Chủ vật tư** | Khu chợ | Cung cấp vật liệu bang hội và công trình | `Đổi vật tư xây dựng` | `[OBSERVED]` |
| 17 | **Liên Đấu Tiếp Dẫn Quan**| Khu võ đài | Tiếp dẫn tham gia lôi đài tỉ võ liên đấu | `Báo danh liên đấu`, `Xem thể lệ` | `[OBSERVED]` |
| 18 | **Sứ giả Tàng Kiếm** | Khu vực ngoại vi | Tiếp dẫn phó bản Tàng Kiếm Sơn Trang | `Tiến vào Tàng Kiếm`, `Đổi điểm tích lũy` | `[OBSERVED]` |

---

## 2. Các điểm Cổng thành & Chuyển dịch (Gateways)

Các điểm giao thông kết nối Thành Đô với các vùng phụ cận:
- **Bắc môn Thành Đô:** Đi ra vùng phụ cận phía Bắc (bãi luyện công cấp thấp).
- **Tây môn Thành Đô:** Cổng hướng Tây.
- **Đông môn Thành Đô:** Cổng hướng Đông.
- **Nam môn Thành Đô:** Cổng hướng Nam.

---

## 3. Cơ chế Hộp thoại Tương tác NPC (Interactive Dialog State Machine)

Khi nhân vật di chuyển lại gần NPC và kích hoạt tương tác (qua danh sách nhiệm vụ hoặc chạm trực tiếp vào NPC):

```
[Bắt đầu tiếp cận NPC]
         |
         v
[Mở khung hội thoại NPC]
+-------------------------------------------------------------+
| Avatar NPC (Trái)       Tên NPC: Dã Tẩu                    |
|                         "Chào hiệp sĩ, ta có việc cần..."   |
+-------------------------------------------------------------+
| Danh sách lựa chọn (Phải / Dưới):                           |
| [1] Tiếp nhận nhiệm vụ Dã Tẩu                               |
| [2] Hỏi thăm tin tức võ lâm                                 |
| [3] Tạm biệt                                                |
+-------------------------------------------------------------+
         |
         +---> Người chơi / Task Runner chọn mục [1]
         |
         v
[Chuyển trạng thái: Cập nhật Bảng Nhiệm Vụ Quest Tracker]
```

### Quy tắc quan sát hộp thoại:
1. Tiêu đề hộp thoại và tên NPC được xác thực bằng RapidOCR.
2. Các dòng lựa chọn tương tác được bóc tách tọa độ tâm bounding box động `((x1+x2)/2, (y1+y2)/2)`.
3. Tuyệt đối không hardcode tọa độ chạm cố định để đảm bảo tương thích đa độ phân giải và vị trí hộp thoại động.
