# 13 — Tutorial Level 1 to 10: Step-by-Step Flow & Dual Completion Gate

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát chi tiết hành trình tân thủ từ Cấp 1 đến Cấp 10, cấu trúc các nhánh preflight/observe/verify, và điều kiện cổng kép (Dual Completion Gate).  
> **Phân loại kết quả:** `[OBSERVED]` & `[VERIFIED]` (Xác thực trực tiếp trên màn hình Samsung Galaxy S7).

---

## 1. Tổng quan Hành trình Tân thủ (Tutorial Journey)

Nhân vật mới khởi tạo xuất hiện tại thành phố khởi đầu (Thành Đô, tọa độ `204/221`):
- **Cấp độ khởi điểm:** Cấp `1`.
- **Kinh nghiệm:** `0 / 10` (`0.00%`).
- **Sinh lực / Nội lực:** HP `100/100`, MP `15/15`, Thể lực `100/100`.
- **Trạng thái PK:** `Luyện công` (Màu xanh, không thể bị người chơi khác tấn công).
- **Mục tiêu đầu tiên trên Quest Tracker:** `*Bái kiến Dã Tẩu`.

---

## 2. Lưu đồ 5 Nhánh Thực thi (5-Branch Execution Flow)

Căn cứ tệp cấu hình `missions/vhtk2/tutorial/branches/branches.json`, luồng thực thi được chia thành 5 nhánh xác thực nghiêm ngặt:

```
[Nhánh 1: tutorial.preflight] (Thời hạn: 15s)
- Kiểm tra điều kiện đầu vào:
  + Thiết bị đã được bật Auto Run (device.armed == true)
  + Thiết bị online (192.168.1.168:5555)
  + Đúng gói com.blackhole.jx2mobile, phiên bản v1.0.32
  + Xử lý đóng các modal thông báo hệ thống nếu có (nút "Biết rồi!")
         |
         v (Đạt điều kiện)
[Nhánh 2: tutorial.observe] (Thời hạn: 30s)
- Chụp ảnh khung hình mới (fresh frame 960x540)
- Trích xuất: Level hiện tại, HP, EXP, mục tiêu Quest Tracker
- Đánh giá xem đã đạt cấp 10 hay chưa
         |
         v (Level < 10)
[Nhánh 3: tutorial.da_tau] (Thời hạn: 60s)
- Tương tác với dòng mục tiêu "*Bái kiến Dã Tẩu"
- Nhân vật tự động chạy đến gặp Dã Tẩu
- Nhận nhiệm vụ, nhận trang bị khởi đầu, học kỹ năng đầu tiên
- Đánh quái sơ cấp ngoài thành hoặc đối thoại theo yêu cầu
         |
         v
[Nhánh 4: tutorial.verify_level] (Thời hạn: 30s)
- Kiểm tra điều kiện cổng kép (Dual Completion Gate):
  1. level.verified >= 10
  2. da_tau_completed_verified == true
         |
         v (Chưa đạt -> Quay lại nhánh 2; Đạt -> Tiến tới nhánh 5)
[Nhánh 5: tutorial.finish] (Thời hạn: 10s)
- Hoàn tất một lần (one-shot), đánh dấu TERMINAL_COMPLETED
- Tự động hủy vũ trang (armed = false) theo hợp đồng
```

---

## 3. Điều kiện Cổng Kép Nghiệm thu (Dual Completion Gate Contract)

Để tránh việc hệ thống kết thúc sớm khi nhân vật mới chỉ đạt level 10 nhưng chưa xong nhiệm vụ Dã Tẩu (hoặc ngược lại):

$$\text{Tân Thủ Hoàn Thành} \iff (\text{Level}_{\text{verified}} \ge 10) \land (\text{Evidence}_{\text{DaTau}} == \text{PASSED})$$

1. **Chỉ số Cấp độ:**  
   Badge Level trên Avatar phải đọc được số $\ge 10$ với độ tin cậy OCR $\ge 0.95$. Tuyệt đối không chấp nhận các trường hợp glyph mờ (ví dụ: `Lv.1O` bị nhầm chữ `O`).
2. **Bằng chứng Dã Tẩu:**  
   Phải quan sát được dòng chữ hoàn tất nhiệm vụ bái kiến Dã Tẩu hoặc bảng thông báo chúc mừng hoàn thành hướng dẫn tân thủ.
