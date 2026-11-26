# 11 — Quest Database: Quest Architecture, Types & Tracking

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát kiến trúc hệ thống nhiệm vụ, cấu trúc bảng theo dõi Quest Tracker trên HUD và cơ chế chuyển đổi trạng thái nhiệm vụ.  
> **Phân loại kết quả:** `[OBSERVED]` & `[STATIC_ONLY]` (Quan sát Quest Tracker thực tế và ký hiệu `KUiTaskNote`).

---

## 1. Cấu trúc Giao diện Theo dõi Nhiệm vụ (HUD Quest Tracker)

Trên khung hình Landscape `960x540` từ Galaxy S7, bảng theo dõi nhiệm vụ nằm cố định ở cạnh trái màn hình, ngay phía dưới cụm Avatar nhân vật:

```
+-------------------------------------------------------------+
| [BẢNG THEO DÕI NHIỆM VỤ (QUEST TRACKER)]                    |
| Tiêu đề nhóm: [Nhiệm vụ hướng dẫn Tân Thủ]                 |
| Mục tiêu hiện tại: [*Bái kiến Dã Tẩu]                       |
| Vị trí HUD: X: 40..250, Y: 140..200                         |
+-------------------------------------------------------------+
```

### 1.1 Đặc điểm tương tác tự động tìm đường (Auto-Navigation)
- **Cơ chế kích hoạt:** Khi người chơi chạm (tap) vào dòng chữ mục tiêu nhiệm vụ (ví dụ: `*Bái kiến Dã Tẩu`), Game Client sẽ tự động kích hoạt tính năng dẫn đường:
  - Nhân vật tự động bật chế độ chạy.
  - Tự động vượt qua chướng ngại vật hướng về NPC hoặc bãi quái mục tiêu.
  - Khi đến nơi, trò chơi tự động kích hoạt hộp thoại tương tác với NPC mục tiêu.
- **Dấu hiệu nhận biết mục tiêu:** Mục tiêu nhiệm vụ thường bắt đầu bằng ký tự hoa thị `*` (ví dụ: `*Bái kiến Dã Tẩu`, `*Thu thập 5 nhánh cỏ`).

---

## 2. Phân loại Hệ thống Nhiệm vụ trong Game

Dựa trên phân tích nhị phân `libMyGame.so` (`KUiTaskNote`, `KUiTaskCan`) và danh mục nghiệp vụ:

| Nhóm nhiệm vụ | Mã định danh ATFarm | Tính khả dụng (Availability) | Vai trò trong hệ thống |
| :--- | :---: | :---: | :--- |
| **Nhiệm vụ Tân Thủ** | `tutorial` | `released` (MVP) | Hướng dẫn cơ bản, đưa nhân vật từ Lv 1 -> Lv 10. |
| **Nhiệm vụ Dã Tẩu** | `da_tau` | `released` (MVP) | Chuỗi nhiệm vụ hàng ngày tìm đồ, diệt quái, tăng cấp. |
| **Nhiệm vụ Gift Code**| `gift_code`| `unsupported` (LATER) | Nhập mã quà tặng tân thủ nhận vàng/vật phẩm. |
| **Nhiệm vụ Sư Môn** | `sect` | `unsupported` (LATER) | Làm nhiệm vụ môn phái sau khi gia nhập phái (Lv 10+). |
| **Thiên Môn Trận** | `thien_mon_tran` | `unsupported` (LATER) | Hoạt động chiến trường phó bản theo giờ. |
| **Trồng Hạt Giống** | `seed` | `unsupported` (LATER) | Canh tác nông trang thu hoạch nguyên liệu. |
| **Cây Bát Nhã nhỏ** | `bat_nha_small` | `unsupported` (LATER) | Thu hoạch cây Bát Nhã nhận kinh nghiệm lớn. |
| **Bát Nhã Chứng Thư** | `bat_nha_certificate` | `unsupported` (LATER) | Hoạt động trao đổi chứng thư môn phái. |
| **Yến Tiệc Thỏ Nướng**| `rabbit_banquet` | `unsupported` (LATER) | Sự kiện tiệc lửa trại dã ngoại bang hội. |

---

## 3. Cấu trúc Trạng thái Nhiệm vụ (Quest Lifecycle State Machine)

Mỗi nhiệm vụ trong ATFarm tuân thủ máy trạng thái 5 bước nghiêm ngặt:

```
[Chưa tiếp nhận (UNACCEPTED)]
             |
             v (Gặp NPC / Chạm nhận)
[Đã tiếp nhận (ACCEPTED)]
             |
             v (Tự động di chuyển / Thực hiện hành vi)
[Đang tiến hành (IN_PROGRESS)] (Theo dõi tiến độ: x/y)
             |
             v (Đạt điều kiện: Đủ số lượng quái/vật phẩm)
[Đã hoàn thành (COMPLETED_PENDING_REWARD)]
             |
             v (Nói chuyện với NPC trả nhiệm vụ)
[Kết thúc & Nhận thưởng (TERMINAL_FINISHED)]
```

### 3.1 Hợp đồng nghiệm thu hoàn thành nhiệm vụ:
- Hệ thống chỉ đánh dấu một nhiệm vụ là `TERMINAL_FINISHED` khi có bằng chứng quan sát:
  1. Hộp thoại trả thưởng xuất hiện và nút nhận thưởng được kích hoạt.
  2. Dòng mục tiêu nhiệm vụ biến mất khỏi Quest Tracker hoặc chuyển sang nhiệm vụ tiếp theo.
  3. Giá trị kinh nghiệm hoặc cấp độ nhân vật tăng tương ứng.
