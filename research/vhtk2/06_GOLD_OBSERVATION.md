# 06 — Gold Observation: Numeric Formatting & Integrity Contract

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát cơ chế biểu diễn số Vàng, đơn vị tiền tệ, định dạng phân cách hàng ngàn kiểu Việt Nam và hợp đồng trung thực dữ liệu cho trường Vàng.  
> **Phân loại kết quả:** `[OBSERVED]` & `[VERIFIED]` (Xác thực qua OCR và phân tích cấu trúc số).

---

## 1. Vai trò của trường Vàng trong kiến trúc ATFarm

Trường **Vàng (Gold)** là một trong những chỉ số vận hành quan trọng nhất trong hệ thống ATFarm:
- Được dùng để đánh giá năng suất cày cuốc của từng thiết bị.
- Là căn cứ tính tổng tài sản tích lũy trên toàn bộ cụm máy móc (`Online Gold Aggregate`).
- Do tính chất nhạy cảm liên quan đến tài sản ảo, quy tắc kỹ thuật nghiêm cấm tuyệt đối việc "hiển thị 0 giả" hoặc "làm tròn tùy tiện".

---

## 2. Đặc điểm hiển thị & Định dạng số Vàng trong Võ Hiệp Truyền Kỳ II Mobile

### 2.1 Vị trí hiển thị Vàng
1. **Giao diện Túi đồ (Hành trang - B):**  
   Nằm ở cạnh dưới của bảng túi đồ, hiển thị kèm biểu tượng đĩnh vàng nhỏ và chuỗi số dư khả dụng.
2. **Giao diện Tiền trang / Giao dịch:**  
   Hiển thị số Vàng đang có và số Vàng muốn rút/gửi.
3. **Cửa sổ phần thưởng nhiệm vụ:**  
   Hiển thị số Vàng nhận được khi hoàn tất nhiệm vụ Dã Tẩu hoặc Tân Thủ.

### 2.2 Quy chuẩn phân cách hàng ngàn (Locale vi-VN Standard)
Game áp dụng chuẩn định dạng số của Việt Nam:
- Sử dụng dấu chấm (`.`) để ngăn cách hàng ngàn.
- Ví dụ quan sát:
  - `128.650` -> Đại diện cho số nguyên `128650`.
  - `9.007.199.254.740.993` -> Đại diện cho số nguyên lớn `9007199254740993`.
- **Cảnh báo OCR nguy hiểm:**
  - Font chữ bitmap của game (`assets/font/MainFont.fnt`) có thể làm dấu chấm (`.`) bị mờ hoặc nhầm thành dấu phẩy (`,`) hoặc dấu gạch dưới (`_`).
  - Hệ thống Vision/OCR của ATFarm phải chuẩn hóa: loại bỏ toàn bộ dấu chấm và ký tự phân cách phi số trước khi parse thành chuỗi số nguyên thập phân chuẩn (`canonical decimal string`).

---

## 3. Cấu trúc dữ liệu & Hợp đồng Rust Service

### 3.1 Kiểu dữ liệu lưu trữ (Canonical Decimal Representation)
Tuyệt đối không sử dụng kiểu số thực dấu phẩy động (`f64` hoặc `f32`) trong Rust hay TypeScript để tránh lỗi mất độ chính xác (floating-point precision loss) khi số vàng đạt giá trị lớn ($> 2^{53} - 1$).
- **Trong Rust:** Sử dụng `String` chứa các chữ số thuần túy `[0-9]+` hoặc kiểu `u128` / `num_bigint::BigUint`.
- **Trong IPC JSON & Web UI:** Chuyển giao dưới dạng chuỗi `"128650"` kèm thuộc tính định dạng hiển thị locale `"128.650"`.

### 3.2 Bộ chuyển đổi chuẩn hóa (Normalization Pipeline)
```rust
// Logic chuẩn hóa chuỗi Vàng từ OCR:
pub fn normalize_gold_ocr(raw_text: &str) -> Option<String> {
    // 1. Loại bỏ các từ định danh: "Vàng:", "vang", icon artifacts
    let cleaned = raw_text.replace("Vàng", "").replace("Vang", "").replace(":", "");
    // 2. Chỉ giữ lại các chữ số ASCII
    let digits: String = cleaned.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}
```

---

## 4. Hợp đồng Thất bại Đóng (Fail-Closed Contract for Gold)

| Tình huống thực tế | Hành vi bắt buộc của hệ thống | Hiển thị giao diện |
| :--- | :--- | :---: |
| Màn hình đang mở hộp thoại che mất túi đồ | Trả về `Unknown` | `—` |
| Ảnh chụp màn hình bị mờ hoặc độ tin cậy OCR < 0.90 | Trả về `Unknown` | `—` |
| Tuổi thọ frame > 30 giây (TTL expired) | Đánh dấu Stale, trả về `Unknown` | `—` |
| Mới khởi động thiết bị, chưa mở túi đồ lần nào | Chưa có dữ liệu quan sát, trả về `Unknown` | `—` |
| Đọc được số 0 thực sự trong túi đồ | Trả về `"0"` (Verified) | `0` |

> **Nguyên tắc vàng:** "Chưa đọc được thì nói là chưa đọc được (`—`). Tuyệt đối không bao giờ hiển thị `0` khi đang ở trạng thái chưa rõ!"
