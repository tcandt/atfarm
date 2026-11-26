# 18 — Research Limitations: Boundaries, Permissions & Safe Interventions

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Báo cáo chi tiết các giới hạn kỹ thuật, ranh giới phân quyền, các rào cản bất khả xâm phạm và cơ chế can thiệp an toàn.  
> **Phân loại kết quả:** `[BLOCKED]` & `[VERIFIED]` (Xác lập ranh giới bảo mật và kỹ thuật).

---

## 1. Ranh giới Phân quyền Hệ điều hành (Android Sandbox & Non-Root Boundary)

| Khu vực dữ liệu | Trạng thái quyền hạn | Hiện tượng quan sát thực tế | Ranh giới ATFarm |
| :--- | :---: | :--- | :--- |
| **Thư mục ứng dụng cục bộ** (`/data/user/0/com.blackhole.jx2mobile`) | **BỊ CHẶN (Blocked)** | Lệnh `ls` báo `Permission denied`. Lệnh `run-as` báo `package not debuggable`. | **Tuyệt đối không root máy, không vượt quyền.** Báo cáo giới hạn và chỉ quan sát qua màn hình ngoài. |
| **Bộ nhớ ngoài Android Data** (`/sdcard/Android/data/com.blackhole.jx2mobile`) | **Không tồn tại** | Game không tạo thư mục này, không có file lộ lọt ngoài thẻ nhớ. | Phù hợp thiết kế bảo mật của game. |
| **Bộ đệm đồ họa Cocos2d-x Canvas** | **Không có Node Accessibility** | UIAutomator chỉ xuất được 1 thẻ `android.view.View` duy nhất, không có text tree. | Chuyển dịch toàn bộ sang kênh quan sát hình ảnh (Screencap + RapidOCR). |
| **Bộ nhớ tiến trình RAM** (`/proc/[pid]/mem`) | **BỊ CHẶN (Blocked)** | Không có quyền đọc bộ nhớ tiến trình khác dưới user `shell` (`uid=2000`). | Không can thiệp, không quét RAM (Tuân thủ `AGENTS.md`). |

---

## 2. Ranh giới Bảo mật Chống Bot: Google reCAPTCHA v3 Gate

Trong tệp `assets/captcha.html` bên trong APK có đoạn mã:
```html
<script src="https://www.google.com/recaptcha/api.js?render=SITE_KEY" async defer></script>
<script>
    grecaptcha.ready(function() {
        grecaptcha.execute('SITE_KEY', {action: 'submit'}).then(function(token) {
            CaptchaCallback.onCaptchaComplete(token);
        });
    });
</script>
```

### Chính sách Ứng phó Cốt lõi của ATFarm:
1. **Quy tắc Bất khả xâm phạm (Golden Safety Rule):**  
   ATFarm **tuyệt đối không bao giờ** tìm cách giải tự động, vượt qua, dùng AI bypass hay đánh lừa Google reCAPTCHA hoặc các cơ chế kiểm tra người dùng.
2. **Hành vi chuyển trạng thái bắt buộc:**  
   Khi phát hiện hộp thoại CAPTCHA xuất hiện trên màn hình:
   - Dừng ngay mọi lệnh chạm/thao tác ADB.
   - Chuyển `run_status` của thiết bị sang `Blocked`.
   - Lưu trữ ảnh chụp bằng chứng vào thư mục chẩn đoán (`diagnostics`).
   - Giữ nguyên trạng thái để người vận hành (con người) giải quyết trực tiếp trên màn hình Galaxy S7.

---

## 3. Giới hạn Phần cứng & Băng thông Mạng Samsung Galaxy S7

1. **Hiệu năng CPU Exynos 8890 trên Galaxy S7:**  
   - Thiết bị đã qua sử dụng lâu năm có hiện tượng suy giảm hiệu năng do nhiệt (thermal throttling) nếu CPU hoạt động liên tục ở mức 100%.
   - Do đó, việc chạy OCR trực tiếp trên điện thoại là bất khả thi và gây lag game. Toàn bộ tác vụ OCR nặng được đẩy về máy tính chủ (Host PC) qua việc phân tích ảnh chụp.
2. **Băng thông ADB qua Wi-Fi (54Mbps / 72Mbps):**  
   - Tốc độ truyền tải ảnh chụp `screencap` dao động từ `3 đến 5 khung hình/giây (FPS)`.
   - Đây là nhịp độ hoàn toàn đủ cho các tác vụ làm nhiệm vụ Tân thủ và Dã Tẩu (vốn không đòi hỏi phản xạ tính bằng mili-giây như game đối kháng hay eSports).

---

## 4. Tóm tắt Cam kết Tuân thủ Đạo đức Kỹ thuật (Compliance Statement)

Dự án nghiên cứu kỹ thuật ATFarm được thực hiện hoàn toàn minh bạch, phục vụ mục đích học thuật và nghiên cứu giao diện tự động hóa an toàn, không chứa bất kỳ hành vi gây hại nào đối với hệ thống máy chủ trò chơi hoặc trải nghiệm của người chơi khác trong cộng đồng.
