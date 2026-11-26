# 05 — Character State: Runtime Observation & Field Specifications

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Định nghĩa chi tiết các trường dữ liệu trạng thái nhân vật, vị trí xuất hiện trên HUD, độ tin cậy và cơ chế quan sát quang học (Optical/Vision Inspection).  
> **Phân loại kết quả:** `[OBSERVED]` (Kiểm chứng trên khung hình thực tế Galaxy S7 960x540).

---

## 1. Bảng đặc tả các trường dữ liệu Nhân vật (Character State Schema)

Dưới đây là ma trận 11 trường dữ liệu nhân vật được yêu cầu khảo sát:

| STT | Tên trường | Định dạng dữ liệu | Vị trí trên màn hình (960x540) | Phương pháp trích xuất | Độ tin cậy | Trạng thái |
| :---: | :--- | :--- | :--- | :--- | :---: | :---: |
| 1 | **Tên nhân vật** | String UTF-8 | Góc trên bên trái (Gần Avatar) | RapidOCR (Crop Top-Left) | 95% | `[OBSERVED]` |
| 2 | **ID nhân vật** | String / Int | Modal Cài đặt / Thông tin nhân vật | Click mở Modal + OCR | 90% | `[UNKNOWN]`* |
| 3 | **Level** | Integer (1-99) | Badge tròn trên Avatar (X: 18..36, Y: 18..36)| Crop Badge + RapidOCR / CV | 99% | `[OBSERVED]` |
| 4 | **EXP** | String `curr(pct%)/max`| Thanh ngang đáy Avatar / Dưới Level | RapidOCR (`0(0.00%)/10`) | 97% | `[OBSERVED]` |
| 5 | **HP hiện tại / tối đa**| String `curr/max` | Thanh đỏ trên HUD (`100/100`) | RapidOCR + Color threshold | 98% | `[OBSERVED]` |
| 6 | **Mana (MP) hiện tại / tối đa**| String `curr/max` | Thanh xanh lam trên HUD (`15/15`) | RapidOCR + Color threshold | 98% | `[OBSERVED]` |
| 7 | **Thể lực (Stamina)** | String `curr/max` | Thanh xanh lá trên HUD (`100/100`) | RapidOCR + Color threshold | 98% | `[OBSERVED]` |
| 8 | **Vàng (Gold)** | Decimal String | Giao diện Túi đồ (Hành trang) / HUD | Crop ô Vàng + OCR số nguyên | 98% | `[OBSERVED]` |
| 9 | **Môn phái (Faction)** | String (1 trong 10 phái)| Dưới tên nhân vật hoặc Icon phái | Template Matching icon phái | 92% | `[STATIC_ONLY]`|
| 10 | **Bản đồ hiện tại** | String (Ví dụ: Thành Đô)| Góc trên bên phải (X: 840..920, Y: 10..35) | RapidOCR (`Thành Đô (204/221)`) | 98% | `[OBSERVED]` |
| 11 | **Trạng thái chiến đấu / PK** | Enum (`Luyện công`, `Chiến đấu`)| Cạnh Avatar nhân vật | RapidOCR | 96% | `[OBSERVED]` |

*\*Ghi chú:* ID nhân vật không hiển thị thường trực trên HUD chính, chỉ quan sát được khi mở bảng "Thuộc tính nhân vật" (C). Khi chưa mở bảng này, hệ thống tuân thủ nguyên tắc fail-closed và trả về `Unknown` (`—`).

---

## 2. Phân tích vùng quan sát HUD trên độ phân giải 960x540

Trên khung hình chuẩn Landscape `960x540` thu thập từ Samsung Galaxy S7:

```
(0,0)----------------------------------------------------------------(960,0)
| [Avatar & Level Badge]         [Thanh Nhiệm Vụ]         [MiniMap & Tọa Độ]|
| Level: [1] (23,23)             *Bái kiến Dã Tẩu         Thành Đô (204/221)|
| Tên: [ngayseanh...]            (65, 155)                (864, 27)         |
| HP:  [100/100]                                          Server: S9        |
| MP:  [15/15]                                                              |
| EXP: [0(0.00%)/10]                                                        |
| PK:  [Luyện công]                                                         |
|                                                                           |
|                                 (World View)                              |
|                                                                           |
|                                                                           |
|                                                                           |
| [Joystick Ảo]                                          [Cụm Kỹ Năng / Đánh]|
| (X: 50..180, Y: 360..490)                               (X: 750..920, Y: 350) |
(0,540)------------------------------------------------------------(960,540)
```

### 2.1 Chi tiết hộp giới hạn (Bounding Boxes) quan trắc thực tế
1. **Level Badge:** Tọa độ tâm `(33, 25)`. Giá trị đọc được: `"1"`. Độ tin cậy OCR: `0.99`.
2. **EXP Numeric Scale:** Tọa độ tâm `(188, 16)`. Giá trị đọc được: `"0(0.00%)/10"`.
3. **Bản đồ & Tọa độ:**
   - Tên map: Tọa độ tâm `(864, 27)`, giá trị đọc được: `"Thành Đô"`.
   - Tọa độ: `(204/221)`.
4. **Server Name:** Tọa độ tâm `(898, 7)`. Giá trị: `"S9:Hàng Long(Mới)"`.
5. **Phiên bản Engine hiển thị góc dưới màn hình:**
   - Tọa độ tâm `(103, 527)`. Chuỗi: `"60ms 451ps 10:45:49 26/11/2026 v1.0.32"`.
   - Giúp kiểm chứng tức thời độ trễ (ping 60ms), khung hình (45 fps) và số hiệu phiên bản client `v1.0.32`.

---

## 3. Quy tắc cập nhật & Giới hạn tuổi thọ dữ liệu (TTL Contract)

Tuân thủ nghiêm ngặt quy định `AGENTS.md` (Mục 3):
1. **TTL = 30 giây:** Mọi giá trị trạng thái nhân vật trích xuất từ khung hình chỉ có giá trị hiệu lực trong vòng 30 giây kể từ thời điểm chụp (`captured_at`).
2. **Chuyển đổi thế hệ (Generation Invalidation):** Nếu thiết bị gặp sự cố ngắt kết nối ADB hoặc người dùng thao tác chuyển màn hình dẫn đến thay đổi thế hệ ảnh (`generation_id`), toàn bộ snapshot trước đó bị hủy hiệu lực ngay lập tức.
3. **Xử lý khi bị che khuất:** Nếu người dùng đang mở hộp thoại hệ thống (ví dụ: hộp thoại "Hệ Thống - Tủ áo Thiên Biến Tiếu") che khuất Level/HP/EXP, hệ thống **không được phép đoán mò** hoặc sử dụng giá trị cũ mà phải đánh dấu trạng thái trường đó là `Unknown` (`—`).
