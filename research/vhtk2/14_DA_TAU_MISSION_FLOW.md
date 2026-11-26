# 14 — Da Tau Mission Flow: Dialog Trees, Branching & Actions

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát chi tiết luồng nhiệm vụ Dã Tẩu, cây hội thoại, các biến thể nhiệm vụ và chiến lược xử lý phân nhánh an toàn.  
> **Phân loại kết quả:** `[OBSERVED]` & `[HYPOTHESIS]` (Kết hợp quan sát hội thoại thực tế và kiến trúc Kingsoft Dã Tẩu).

---

## 1. Vai trò của Chuỗi Nhiệm vụ Dã Tẩu

NPC **Dã Tẩu** là nhân vật trung tâm xuyên suốt trò chơi:
- Cung cấp chuỗi nhiệm vụ lặp lại hàng ngày (thường gồm 10, 20 hoặc 40 vòng nhiệm vụ).
- Là nguồn thu thập điểm kinh nghiệm (EXP), Vàng, danh vọng và các trang bị/vật phẩm giá trị.
- Đối với tân thủ (Level 1 - 10), Dã Tẩu đóng vai trò là người hướng dẫn đầu tiên trao nhiệm vụ nhập môn.

---

## 2. Bốn Biến thể Nhiệm vụ Dã Tẩu Cốt lõi (Task Variants)

Dựa trên cấu trúc game kinh điển và phân tích chuỗi nhị phân `libMyGame.so`:

```
                           [ NHIỆM VỤ DÃ TẨU ]
                                   |
         +-----------------+-------+-------+-----------------+
         |                 |               |                 |
    [1. Tìm Đồ]       [2. Mua Thuốc]   [3. Diệt Quái]   [4. Giao Thư]
    - Mua tại shop    - Mua Hồi Huyết  - Đánh nhím,     - Đến gặp NPC
    - Nhặt dã ngoại     Đơn tại Dược     sói ngoài cổng   chỉ định nói
    - Giao nộp lại      điếm giao nộp    thành x con      chuyện
```

| Loại nhiệm vụ | Yêu cầu hành vi | Độ phức tạp | Khả năng tự động hóa |
| :--- | :--- | :---: | :---: |
| **Giao Thư (Talk to NPC)** | Chạy đến gặp một NPC khác trong thành, nói chuyện rồi quay lại | Thấp | **100% Khả thi** |
| **Mua Thuốc (Buy Consumable)** | Đến Chủ Dược điếm hoặc Chủ Tạp hóa mua 1 bình thuốc rồi giao nộp | Thấp | **100% Khả thi** |
| **Tìm Trang Bị (Find Item)** | Mua vũ khí/quần áo sơ cấp tại Tiệm vũ khí/nam phục giao nộp | Trung bình | **Khả thi** (nếu shop có bán) |
| **Diệt Quái (Defeat Monsters)** | Ra cổng thành đánh một số lượng quái sơ cấp (Ví dụ: 10 con Nhím) | Trung bình | **Cần giám sát HP** |

---

## 3. Cây Hội thoại & Phân nhánh Quyết định (Dialog Tree & Decision Logic)

Khi mở hộp thoại với Dã Tẩu:

```
[Bắt đầu đối thoại Dã Tẩu]
         |
         +---> Kiểm tra: Đã có nhiệm vụ chưa?
                 |
                 +--- [Chưa có] ---> Hiện nút: "Tiếp nhận nhiệm vụ"
                 |                        |
                 |                        v (Bấm Tiếp nhận)
                 |                   [Hiển thị yêu cầu nhiệm vụ]
                 |
                 +--- [Đang có] ---> Kiểm tra: Đã hoàn thành chưa?
                         |
                         +--- [Đã xong] ---> Hiện nút: "Giao nộp & Nhận thưởng"
                         |                        |
                         |                        v (Chọn phần thưởng: EXP/Vàng)
                         |                   [Kết thúc 1 vòng Dã Tẩu]
                         |
                         +--- [Chưa xong] -> Hiện 2 lựa chọn:
                                              1. "Tiếp tục làm nhiệm vụ"
                                              2. "Hủy bỏ nhiệm vụ này"
```

### 3.1 Chính sách xử lý an toàn (Safe Handling Policy):
1. **Tuyệt đối không tự ý bấm "Hủy bỏ nhiệm vụ":**  
   Việc hủy nhiệm vụ Dã Tẩu có thể bị trừ điểm tích lũy vòng hoặc yêu cầu vật phẩm đặc biệt. Khi gặp trạng thái bế tắc hoặc nhiệm vụ quá khó, Task Engine phải tạm dừng và chuyển sang trạng thái chờ (`pause_and_request_operator_if_unverified`).
2. **Lựa chọn phần thưởng:**  
   Ưu tiên chọn nhận Kinh nghiệm (EXP) trong giai đoạn Level 1 - 10 để đẩy nhanh tốc độ đạt điều kiện hoàn thành Tân Thủ.
