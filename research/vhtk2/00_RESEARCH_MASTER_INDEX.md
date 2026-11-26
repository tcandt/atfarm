# 00 — Research Master Index: Võ Hiệp Truyền Kỳ II Mobile (ATFarm)

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Nghiên cứu kỹ thuật độc lập phục vụ thiết kế và vận hành Task Engine cho game Võ Hiệp Truyền Kỳ II Mobile trên thiết bị Android vật lý.  
> **Phiên bản tài liệu:** 1.0.0  
> **Ngày hoàn thành:** 2026-11-26  
> **Trạng thái tuân thủ:** 100% tuân thủ quy tắc `AGENTS.md` (Fail-Closed, Data Honesty, No Memory Tampering, No Hooking, No CAPTCHA Bypass).

---

## 1. Tổng quan dự án nghiên cứu

Tài liệu này đóng vai trò là Mục lục và Khung điều phối toàn diện cho 20 tài liệu nghiên cứu kỹ thuật độc lập về game **Võ Hiệp Truyền Kỳ II Mobile** (Package: `com.blackhole.jx2mobile`, Version: `1.0.32`, Build Code: `67`) đang vận hành trên thiết bị mục tiêu **Samsung Galaxy S7 (SM-G930F)** kết nối qua ADB tại địa chỉ `192.168.1.168:5555`.

### 1.1 Nguyên tắc cốt lõi & Quy định đạo đức
1. **Phạm vi thẩm quyền (Authorized Scope):** Chỉ nghiên cứu các bề mặt dữ liệu hợp lệ (ADB screencap, Android Accessibility, phân tích tĩnh file APK được xuất chính ngạch từ thiết bị, API công khai cập nhật phiên bản).
2. **Không can thiệp trái phép (No Unauthorized Tampering):** Tuyệt đối không chỉnh sửa file APK, không sửa đổi bytecode DEX, không vá/hook thư viện native (`libMyGame.so`), không can thiệp bộ nhớ RAM runtime, không giả mạo giao thức mạng nội bộ hoặc can thiệp kết quả trò chơi.
3. **An toàn & Chống Bot (CAPTCHA Gate):** Ứng dụng tích hợp Google reCAPTCHA v3 (`assets/captcha.html`). ATFarm tuân thủ nguyên tắc fail-closed: khi phát hiện CAPTCHA hoặc hộp thoại bảo vệ, hệ thống lập tức chuyển sang trạng thái `Blocked` và thông báo người vận hành, tuyệt đối không tự động vượt hoặc giải captcha.
4. **Trung thực dữ liệu (Data Honesty):** Dữ liệu chưa đọc được hoặc ảnh quá hạn TTL (30s) / khác generation bắt buộc trả về `Unknown` (`—`). Không bao giờ hiển thị `0` giả hoặc giả mạo kết quả PASS.

---

## 2. Hệ thống phân loại bằng chứng (Evidence Classification Standard)

Mọi nhận định và phát hiện trong toàn bộ bộ tài liệu đều được gắn nhãn nghiệm thu chính thức:

| Nhãn phân loại | Định nghĩa kỹ thuật | Mức độ tin cậy |
| :--- | :--- | :--- |
| `[VERIFIED]` | Đã kiểm chứng trực tiếp bằng lệnh thực thi, hash SHA-256 hoặc trích xuất nhị phân thực tế. | Tuyệt đối (100%) |
| `[STATIC_ONLY]` | Xác định chắc chắn từ phân tích tĩnh APK/DEX/ELF nhưng chưa thể hiện trạng thái runtime. | Rất cao (Tĩnh) |
| `[OBSERVED]` | Đã quan sát và trích xuất thành công từ khung hình màn hình runtime trên thiết bị thật S7. | Cao (Phụ thuộc frame) |
| `[HYPOTHESIS]` | Giả thuyết kỹ thuật logic dựa trên codebase gốc nhưng cần fixture frame để chuẩn hóa. | Trung bình |
| `[UNKNOWN]` | Chưa xác định được dữ liệu do bị che khuất hoặc thiếu nguồn thông tin hợp lệ. | Cần điều tra bổ sung |
| `[BLOCKED]` | Bị giới hạn bởi quyền hạn truy cập (Android sandbox `uid=2000`, non-debuggable). | Rào cản quyền hạn |

---

## 3. Mục lục danh mục 20 tài liệu nghiên cứu

| STT | Mã tài liệu | Tên tài liệu | Trạng thái | Tóm tắt nội dung |
| :---: | :--- | :--- | :---: | :--- |
| 1 | `00_RESEARCH_MASTER_INDEX.md` | Research Master Index | `[VERIFIED]` | Mục lục tổng, phương pháp luận, ma trận đối chiếu. |
| 2 | `01_DEVICE_INFORMATION.md` | Device Information | `[VERIFIED]` | Khảo sát phần cứng Samsung Galaxy S7, OS Android 10, hiển thị 960x540. |
| 3 | `02_APK_EXPORT_MANIFEST.md` | APK Export Manifest | `[VERIFIED]` | Quá trình xuất APK từ `/data/app/...`, chữ ký số v1/v2, SHA-256. |
| 4 | `03_GAME_ENGINE_ARCHITECTURE.md` | Game Engine Architecture | `[VERIFIED]` | Phân tích Cocos2d-x v3.17.2, Kingsoft C++ core, Tech3C SDK, Crashlytics. |
| 5 | `04_RESOURCE_CATALOG.md` | Resource Catalog | `[VERIFIED]` | Kiểm kê 1.913 tệp trong APK, hệ thống PAK (`maps_c.pak`), phân vùng lưu trữ. |
| 6 | `05_CHARACTER_STATE.md` | Character State | `[OBSERVED]` | Quan sát Level, EXP, HP, Mana, Vàng, Môn phái, Tọa độ, Trạng thái chiến đấu. |
| 7 | `06_GOLD_OBSERVATION.md` | Gold Observation | `[OBSERVED]` | Định dạng số Vàng (Việt Nam `.` ngăn ngàn), số thực, nguyên tắc tổng dồn. |
| 8 | `07_HP_MANA_OBSERVATION.md` | HP & Mana Observation | `[OBSERVED]` | Cơ chế thanh máu/năng lượng `100/100`, `15/15`, màu sắc, thanh EXP, TTL 30s. |
| 9 | `08_INVENTORY_CATALOG.md` | Inventory Catalog | `[STATIC_ONLY]` | Cấu trúc túi đồ `KInventory`, trang bị, độ bền, ô trống, phân loại vật phẩm. |
| 10 | `09_NPC_DATABASE.md` | NPC Database | `[OBSERVED]` | Danh mục NPC Thành Đô (Hoàng Đại Thần, Dã Tẩu, Xa phu, Tiệm vũ khí,...). |
| 11 | `10_MAP_DATABASE.md` | Map Database | `[OBSERVED]` | Hệ thống bản đồ (Thành Đô 204/221, môn phái, cổng thành, cơ chế tọa độ). |
| 12 | `11_QUEST_DATABASE.md` | Quest Database | `[OBSERVED]` | Cấu trúc nhiệm vụ, `KUiTaskNote`, Quest Tracker HUD, phân loại nhiệm vụ. |
| 13 | `12_DAILY_MISSIONS.md` | Daily Missions | `[STATIC_ONLY]` | Hệ thống nhiệm vụ hàng ngày (Dã Tẩu, Sư Môn, Bát Nhã, Yến Tiệc Thỏ Nướng). |
| 14 | `13_TUTORIAL_LEVEL_1_TO_10.md` | Tutorial Level 1 to 10 | `[OBSERVED]` | Luồng nhiệm vụ Tân thủ từ Lv 1 đến Lv 10, điều kiện kép nghiệm thu. |
| 15 | `14_DA_TAU_MISSION_FLOW.md` | Da Tau Mission Flow | `[OBSERVED]` | Khảo sát chi tiết chuỗi Dã Tẩu, đối thoại, lựa chọn, từ chối/tiếp nhận. |
| 16 | `15_AUTHORIZED_INTERFACE_CATALOG.md` | Authorized Interface Catalog | `[VERIFIED]` | Danh mục API/URI hợp lệ: ADB Screencap, RapidOCR, JSON version public. |
| 17 | `16_OBSERVATION_METHOD_COMPARISON.md` | Observation Method Comparison | `[VERIFIED]` | Ma trận so sánh 7 phương pháp quan sát (Static, API, Accessibility, OCR,...). |
| 18 | `17_ATFARM_INTEGRATION_PLAN.md` | ATFarm Integration Plan | `[VERIFIED]` | Thiết kế tích hợp vào các crates Rust ATFarm và UI React/TypeScript. |
| 19 | `18_RESEARCH_LIMITATIONS.md` | Research Limitations | `[BLOCKED]` | Báo cáo chi tiết các rào cản kỹ thuật (Sandbox, No-Root, PAK encrypt, Captcha). |
| 20 | `19_VERIFICATION_REPORT.md` | Verification Report | `[VERIFIED]` | Báo cáo nghiệm thu bằng chứng, log thực thi, kết luận sẵn sàng G0/G1. |

---

## 4. Bảng kiểm tra nguồn cấp bằng chứng (Provenance Ledger)

```
[Device: Samsung S7 (192.168.1.168:5555)]
  |
  +---> ADB pull /data/app/.../base.apk ---> research/vhtk2/pulled_apk/base.apk
  |       SHA-256: 056c3b4bfe37b475fd28f5d2ca3d0d95bc0fd68261fb3aaaa52e3366182d6d02
  |       Phân tích tĩnh: ZipFile, JNI/ELF inspection, filelist (1).ini, captcha.html
  |
  +---> ADB screencap -p (Landscape 960x540) ---> tools/current_screen.png
  |       SHA-256: 53c301cb...
  |       Phân tích quang học: RapidOCR ONNX, Template Matching OpenCV
  |
  +---> Public Version Endpoint: https://dl.3cgame.vn/vhtk2/android-version.json
          Phản hồi: HTTP 200 OK, Version: v1.0.32
```
