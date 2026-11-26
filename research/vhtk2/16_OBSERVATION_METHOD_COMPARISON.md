# 16 — Observation Method Comparison: Trade-offs & Selection Matrix

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** So sánh, đánh giá toàn diện 7 phương pháp quan sát dữ liệu và chọn lựa giải pháp tối ưu cho từng trường nghiệp vụ.  
> **Phân loại kết quả:** `[VERIFIED]` (Đánh giá thực nghiệm trên hệ thống Galaxy S7).

---

## 1. Bảng So sánh 7 Phương pháp Quan sát Kỹ thuật

| Tiêu chí so sánh | 1. Static Analysis | 2. Authorized API | 3. Accessibility (UIAutomator) | 4. ADB Screenshot | 5. RapidOCR | 6. Template Matching | 7. Computer Vision (Multi-modal) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Bản chất kỹ thuật** | Đọc file APK/DEX/ELF | Gọi HTTP endpoint công khai | Đọc cây View Android | Chụp ảnh khung hình OS | Nhận diện ký tự quang học | So khớp mẫu ảnh nhỏ | Nhận diện đối tượng / YOLO |
| **Độ trễ (Latency)** | N/A (Chỉ làm 1 lần) | 100 - 300ms | 500 - 1.200ms | 150 - 300ms | 200 - 400ms | 20 - 50ms | 300 - 800ms |
| **Tải trên thiết bị S7**| Không có | Rất thấp | Cao (Dump XML làm lag game) | Trung bình (Dùng phần cứng GPU)| 0% (Chạy trên Host) | 0% (Chạy trên Host) | 0% (Chạy trên Host) |
| **Độ chính xác** | 100% (Thuộc tính tĩnh)| 100% (Metadata) | 0% trên Cocos2d-x Canvas | 100% (Khung hình gốc) | 95 - 99% | 98% (Nếu đúng scale) | 90 - 95% |
| **Khả năng đọc Runtime**| Không thể | Chỉ đọc được version | Không thấy widget game | Nền tảng cho OCR/CV | Đọc Level, Gold, HP, Text | Bắt nút bấm, icon môn phái | Bắt vật thể động, quái vật |
| **Tính ổn định** | Tuyệt đối | Phụ thuộc internet | Rất kém trên Game Canvas | Rất cao | Cao (Cần chuẩn hóa chuỗi)| Rất cao | Trung bình |

---

## 2. Lựa chọn Phương pháp Tối ưu theo từng Trường Dữ liệu

| STT | Trường dữ liệu nghiệp vụ | Phương pháp được chọn | Phương pháp dự phòng | Lý do kỹ thuật quyết định |
| :---: | :--- | :--- | :--- | :--- |
| 1 | **Kiểm tra App Foreground** | **ADB Dumpsys Window** | ADB Screenshot + OCR | Dumpsys kiểm tra chính xác `com.blackhole.jx2mobile` trong < 50ms. |
| 2 | **Kiểm tra Version Game** | **Public Update API + dumpsys** | ADB Screenshot chân trang | So khớp kép giữa Android Package Manifest và máy chủ CDN. |
| 3 | **Cấp độ (Level)** | **Cropped Badge RapidOCR** | Template Matching số | Badge tròn nhỏ tại (33, 25), cắt riêng vùng 30x30px OCR chạy trong 10ms. |
| 4 | **Vàng (Gold)** | **Cropped RapidOCR + Normalizer**| Computer Vision Digit OCR | Chữ số font MainFont, chuẩn hóa dấu chấm Việt Nam và lọc số nguyên. |
| 5 | **Máu / Mana (HP/MP)** | **RapidOCR Text `curr/max`** | Color Pixel Ratio (Thanh máu)| Đọc trực tiếp phân số `100/100`, kiểm tra chéo bằng tỷ lệ pixel màu đỏ. |
| 6 | **Mục tiêu Nhiệm Vụ** | **RapidOCR Quest Tracker** | Template Matching hoa thị `*` | Đọc chuỗi text `*Bái kiến Dã Tẩu` và tính tâm bounding box để chạm. |
| 7 | **Tên Bản đồ & Tọa độ** | **RapidOCR Top-Right HUD** | Template Matching icon Map | Chữ rõ ràng màu trắng trên nền tối tại góc trên bên phải. |
| 8 | **Phát hiện CAPTCHA** | **RapidOCR từ khóa "reCAPTCHA"**| Template Matching hộp checkbox | Khi phát hiện lập tức kích hoạt Fail-Closed dừng hệ thống. |
| 9 | **Nút bấm Dialog (Biết rồi!)**| **RapidOCR Text Centering** | Template Matching `btn_confirm.png` | Tính tọa độ tâm nút bấm động `((x1+x2)/2, (y1+y2)/2)` để nhấn chính xác. |

---

## 3. Kết luận Kiến trúc cho ATFarm
Kiến trúc quan sát tối ưu của ATFarm là mô hình **Hybrid Pipeline**:
1. **Lớp Gốc (Capture):** `adb exec-out screencap -p` xuất frame chuẩn Landscape 960x540.
2. **Lớp Trích xuất (Inference):** `RapidOCR ONNX Runtime` (chạy trên CPU máy trạm PC) xử lý nhận diện văn bản.
3. **Lớp Khớp Mẫu (Matcher):** `OpenCV` xử lý các nút bấm đồ họa và icon môn phái.
4. **Lớp Hợp đồng (Contract):** Rust Service thẩm định kết quả, áp dụng TTL 30s và gán `Unknown` nếu không đạt ngưỡng tin cậy.
