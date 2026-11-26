# 07 — HP & Mana Observation: Bars, Numeric Scales & TTL

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát thanh sinh lực (HP), nội lực (Mana/MP), thể lực (Stamina) và kinh nghiệm (EXP) trên giao diện HUD.  
> **Phân loại kết quả:** `[OBSERVED]` (Xác thực trực tiếp trên màn hình Samsung Galaxy S7).

---

## 1. Cấu trúc hiển thị Sinh lực & Nội lực trên HUD

Trong Võ Hiệp Truyền Kỳ II Mobile, cụm thông số sinh tồn nằm tại góc trên bên trái màn hình, gắn liền với khung Avatar nhân vật:

```
[Level Badge: 1]  (Tên nhân vật)
+------------------------------------+
| HP:  [====================] 100/100| (Thanh màu Đỏ / Hồng đậm)
| MP:  [=======             ] 15/15  | (Thanh màu Xanh nước biển)
| Thể: [====================] 100/100| (Thanh màu Xanh lá cây)
+------------------------------------+
| EXP: [                    ] 0(0.00%)/10
+------------------------------------+
```

### 1.1 Chi tiết các thanh trạng thái quan sát được:
1. **Thanh HP (Sinh lực):**
   - Màu sắc chủ đạo: Đỏ (`#C02020` đến `#FF3030`).
   - Định dạng văn bản in đè: `Hiện_tại / Tối_đa` (Ví dụ: `100/100` ở cấp 1).
   - Báo động nguy hiểm (Low HP Alert): Khi HP < 30%, thanh chuyển sang nhấp nháy hoặc hiển thị viền đỏ cảnh báo.
2. **Thanh MP (Nội lực / Mana):**
   - Màu sắc chủ đạo: Xanh lam (`#2060D0` đến `#3080FF`).
   - Định dạng văn bản in đè: `Hiện_tại / Tối_đa` (Ví dụ: `15/15` ở cấp 1).
   - Suy kiệt nội lực: Khi MP không đủ thi triển kỹ năng, hệ thống hiện thông báo "Nội lực không đủ".
3. **Thanh Thể lực (Stamina):**
   - Màu sắc: Xanh lục (`#20B020`).
   - Tiêu hao khi: Khinh công, chạy bộ, nhảy vượt địa hình. Tự động hồi phục khi đứng yên.
4. **Thanh EXP (Kinh nghiệm):**
   - Nằm ở dưới cùng của cụm Avatar hoặc một dải mỏng ở đáy màn hình.
   - Định dạng hiển thị trực quan: `Giá_trị_hiện_tại (Phần_trăm %) / Giá_trị_cần_lên_cấp`.
   - Quan sát thực tế tại Cấp 1: `"0(0.00%)/10"` (Cần 10 điểm EXP để lên Cấp 2).

---

## 2. Phương pháp trích xuất kép (Dual-Method Observation)

Để đảm bảo độ chính xác tuyệt đối, ATFarm sử dụng chiến lược kiểm chứng chéo 2 lớp:

### Lớp 1: Optical Character Recognition (RapidOCR)
- Cắt ảnh vùng chữ nhật bao quanh nhãn số HP/MP: `[X1, Y1, X2, Y2]`.
- Chạy nhận diện ký tự: Thu được chuỗi text dạng `100/100`.
- Tách biểu thức chính quy (Regex): `^(\d+)\s*/\s*(\d+)$` -> `current = $1`, `max = $2`.
- Tính tỷ lệ phần trăm: $\text{ratio} = \frac{\text{current}}{\text{max}}$.

### Lớp 2: Computer Vision Bar Fill Ratio (Pixel Color Counting)
- Trong trường hợp chữ số bị khói lửa kỹ năng hoặc chữ hiệu ứng bay lên (damage numbers) che khuất:
  - Quét lát cắt ngang của thanh máu (1 pixel height chạy từ trái sang phải).
  - Đếm số lượng pixel có màu đỏ (dải màu HP trong không gian HSV).
  - Ước lượng tỷ lệ: $\text{fill\_pct} = \frac{\text{red\_pixels}}{\text{total\_bar\_width}}$.
- Nếu Lớp 1 đọc được số cụ thể: Dùng Lớp 1 làm nguồn sự thật chính, Lớp 2 dùng để kiểm tra tính hợp lý (Sanity check).

---

## 3. Quy tắc an toàn sinh tồn (Survival Safety Rules)

1. **Ngưỡng an toàn (Health Threshold):**
   - Nếu $\text{HP\_ratio} < 0.35$ (Dưới 35%): Task Engine ưu tiên kích hoạt lệnh dùng Thuốc hồi phục (Dược phẩm) hoặc lùi về vị trí an toàn.
2. **Thời gian sống của dữ liệu (TTL 30s):**
   - Do nhịp độ chiến đấu diễn ra liên tục, dữ liệu HP/MP chỉ được xem là tin cậy trong phạm vi khung hình mới nhất.
   - Nếu quá trình chụp màn hình bị nghẽn (> 5 giây không có frame mới), hệ thống tạm hoãn hành động tấn công và chuyển sang thế phòng thủ.
3. **Hộp thoại che khuất:**
   - Khi có modal hệ thống hoặc bảng giao diện lớn mở ra, toàn bộ cụm HP/MP bị che mờ hoặc tối đi. Hệ thống đánh dấu trạng thái HP là `Unknown` để tránh quyết định sai lầm.
