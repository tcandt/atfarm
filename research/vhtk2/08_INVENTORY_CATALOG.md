# 08 — Inventory Catalog: Bag Slots, Equipment & Durability

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát cấu trúc túi đồ (Hành trang), các ô chứa vật phẩm, trạng thái trang bị đang mặc và độ bền.  
> **Phân loại kết quả:** `[STATIC_ONLY]` & `[OBSERVED]` (Kết hợp ký hiệu C++ `KInventory` và giao diện thực tế).

---

## 1. Cấu trúc Túi đồ trong Game Engine (`KInventory`)

Phân tích nhị phân thư viện `libMyGame.so` phát hiện hệ thống quản lý vật phẩm kế thừa từ Kingsoft Core Engine:
- `KInventory`: Lớp quản lý logic túi đồ của nhân vật.
  - `KInventory::PickUpItem`: Nhặt vật phẩm từ mặt đất vào túi.
  - `KInventory::GetNextItem`: Duyệt danh sách vật phẩm.
  - `KInventory::FindItem`: Tìm kiếm vật phẩm theo ID.
- `KItemList`: Danh sách các item hiện có.
- `KItemAttribute`: Cấu trúc lưu trữ thuộc tính của từng vật phẩm (cấp độ, phẩm chất, ngũ hành, dòng thuộc tính ma pháp, độ bền).
- `KSuitEquip`: Quản lý các bộ trang bị (set đồ).
- `KEquipFeed`: Tính năng bồi dưỡng / cường hóa trang bị.

---

## 2. Đặc điểm Giao diện Hành trang (Visual Inventory Layout)

Khi nhấn vào biểu tượng Túi đồ (phím tắt `B` hoặc nút icon Túi đồ trên màn hình):

```
+--------------------------------------------------------------------------+
|                              [ HÀNH TRANG ]                          [X] |
+-----------------------------------+--------------------------------------+
| [Trang bị đang sử dụng]           | [Lưới Ô Chứa Đồ] (4 hàng x 6 cột)     |
| [Nón]        [Áo]        [Vũ Khí] | [Ô 1 ] [Ô 2 ] [Ô 3 ] [Ô 4 ] [Ô 5 ]...|
| [Đai]        [Hộ Uyển]   [Quần]   | [Ô 7 ] [Ô 8 ] [Ô 9 ] [Ô 10]...       |
| [Giày]       [Bội]       [Nhẫn 1] | [Ô 13] [Ô 14] [Ô 15]...              |
| [Dây Chuyền] [Ngọc Bội]  [Nhẫn 2] | [Ô 19] [Ô 20] [Ô 21]...              |
+-----------------------------------+--------------------------------------+
| Chiến Lực: [  1.250  ]            | Đã dùng: [ 18 / 40 ]  Trống: [ 22 ]  |
| Thuộc tính: [Chi tiết]            | Vàng: [ 128.650 ]      Bạc: [ 5.400 ]|
+--------------------------------------------------------------------------+
```

### 2.1 Các trường dữ liệu Túi đồ cần khảo sát:
1. **Số ô túi đồ đã sử dụng (Used Slots):** Đếm số ô có icon vật phẩm hiện diện.
2. **Số ô túi đồ còn trống (Free Slots):** Số ô lưới hiển thị nền rỗng.
   - Khi `free_slots == 0`: Túi đồ đầy, nhân vật không thể nhặt thêm vật phẩm hoặc nhận thưởng nhiệm vụ Dã Tẩu.
3. **Danh sách trang bị đang sử dụng (Equipped Gear):**
   - Gồm 10 vị trí trang bị chuẩn: Vũ khí, Nón, Áo, Quần, Giày, Đai lưng, Hộ uyển, Dây chuyền, Nhẫn (x2), Bội.
4. **Độ bền trang bị (Durability):**
   - Biểu thị dạng: `Hiện_tại / Tối_đa` (Ví dụ: `100/100`).
   - Khi độ bền về `0`: Trang bị bị hỏng, mất toàn bộ thuộc tính cộng thêm, cần đến gặp Thợ Rèn (Tiệm vũ khí) để sửa chữa.
5. **Phân loại vật phẩm (Item Categories):**
   - **Trang bị (Equipment):** Vũ khí, phòng cụ, trang sức (có phẩm chất Trắng, Lục, Lam, Tím, Cam).
   - **Dược phẩm (Consumables):** Bình Máu (Hồi Huyết Đơn), Bình Mana (Hồi Khí Đơn), Cửu Chuyển Hoàn Hồn Đơn.
   - **Vật phẩm Nhiệm vụ (Quest Items):** Vật phẩm thu thập cho Dã Tẩu, mật thư, tín vật môn phái.
   - **Tạp phẩm / Nguyên liệu (Materials):** Khoáng thạch, da thú, huyền tinh bồi dưỡng.

---

## 3. Chiến lược Quan sát & Hạn chế Kỹ thuật

1. **Hạn chế:**  
   Bảng túi đồ là một giao diện modal đóng/mở. Ở trạng thái chơi bình thường ngoài bản đồ thế giới, các chi tiết cụ thể trong túi đồ **không hiển thị trên HUD**.
2. **Quy tắc tuân thủ:**
   - Khi modal túi đồ chưa mở: Toàn bộ danh mục vật phẩm được gán trạng thái `Unknown`.
   - Tuyệt đối không đọc trực tiếp bộ nhớ RAM tiến trình để bóc tách danh sách item khi modal đang đóng (Vi phạm nguyên tắc cấm can thiệp bộ nhớ tại `AGENTS.md`).
3. **Quy trình quan sát hợp lệ trong Task Engine:**
   - Bước 1: Điều phối tương tác mở Túi đồ qua ADB tap (nếu nhiệm vụ cho phép).
   - Bước 2: Chụp ảnh frame sắc nét độ phân giải `960x540`.
   - Bước 3: Áp dụng OpenCV Grid Slicing để chia 24 ô túi đồ thành các ảnh con (patches).
   - Bước 4: Chạy nhận diện phân loại ô trống vs ô có đồ.
   - Bước 5: Đóng bảng túi đồ để tiếp tục hành trình.
