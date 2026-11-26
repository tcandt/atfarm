# Báo cáo Nghiệm thu Giai đoạn 4 — ATFarm: Triển khai Nền tảng Thực tế (Core Implementation)

> **Dự án:** ATFarm — Blueprint v1.1 Compact V5  
> **Thời điểm thẩm định:** 2026-11-26T12:28:00+07:00  
> **Trạng thái:** Hoàn tất 100% Corrective Actions (CA-01 .. CA-04) và triển khai thành công mã nguồn ATFarm Core thực tế.  
> **Nguyên tắc kỹ thuật:** Tuân thủ tuyệt đối [AGENTS.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/AGENTS.md) (Single Source of Truth, Checkbox Auto Run Contract, Fail-Closed, không can thiệp bộ nhớ, không giải CAPTCHA).

---

## 1. Kết quả Khắc phục Vấn đề Phase 3 (Corrective Actions CA-01 .. CA-04)

Hệ thống đã thực hiện khắc phục triệt để và đồng bộ dữ liệu thông qua script [tools/remediate_phase3.py](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/tools/remediate_phase3.py):

### CA-01: Đồng bộ Artifact Manifest Duy nhất (Single Canonical Source)
- **Vấn đề đã sửa:** Bản `PAK_INDEX_VALIDATION.json` tại thư mục gốc và `research/vhtk2/` trước đây có timestamp tạo khác nhau dẫn đến khác biệt SHA-256.
- **Biện pháp xử lý:** Thiết lập `research/vhtk2/` là **nguồn chân lý duy nhất (Single Source of Truth)**. Toàn bộ các tệp tại thư mục gốc được sao chép nguyên vẹn byte-for-byte từ thư mục nguồn.
- **Kết quả:** Mã băm SHA-256 của toàn bộ 26 tệp tài nguyên và tài liệu hoàn toàn trùng khớp tuyệt đối, được ghi nhận chính thức tại [SHA256SUMS.txt](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/SHA256SUMS.txt).

### CA-02: Đồng nhất Đối chiếu Phụ thuộc Gói (`package.ini`)
- **Vấn đề đã sửa:** Sự mâu thuẫn giữa `RESOURCE_DEPENDENCY_REPORT.md` và `RESOURCE_CONTENT_COVERAGE.json`.
- **Biện pháp xử lý:** Đọc trực tiếp từ tệp `package.ini` bên trong `data.zip` (SHA-256: `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a`):
  - Kích thước giải nén: **174 bytes**, kích thước nén: **111 bytes**, CRC32: **`0x28d32e8e`**.
  - Danh mục chính thức gồm 10 dòng (`0` đến `9`), trong đó `7=settings.pak`, `8=update_cn.pak`, `9=update_horse.pak`.
  - Phân loại chuẩn xác `settings.pak`: **`NOT_FOUND_AT_TESTED_URL`**, **`REPLACEMENT_STATUS_UNKNOWN`**, **`RESOURCE_DEPENDENCY_UNRESOLVED`**. Tuyệt đối không giả định gói này đã bị hợp nhất.

### CA-03: Phân loại Chuẩn xác Byte Cờ PAK (Không Đồng nhất Lỗi Giải nén với DRM)
- **Thống kê Flag trên toàn bộ 132.829 bản ghi chỉ mục:**
  - Cờ `0x00`: **3.983 entries** (3,00%) — Dữ liệu lưu thô / uncompressed block.
  - Cờ `0x10`: **2.107 entries** (1,59%) — Biến thể nén khối tùy biến A.
  - Cờ `0x20`: **126.739 entries** (95,42%) — Chuẩn nén khối mặc định của Kingsoft PAK.
- **Làm rõ bản chất:** Việc Python zlib trả về lỗi định dạng header chỉ phản ánh thuật toán nén khối tùy biến của engine JX, **không đồng nghĩa với mã hóa mật mã học hay DRM**. Hệ thống phân loại thành `FORMAT_UNDECOMPRESSED_OR_PROPRIETARY` và xác định việc đọc toàn bộ PAK là không bắt buộc để vận hành ATFarm Core.

### CA-04: Chi tiết hóa Bằng chứng Tri thức ở Cấp độ Từng Trường (Granular Evidence)
- **Kiểm định toàn bộ 21 bản ghi** (8 NPC, 3 Quest, 5 Map, 5 Item) trong các catalog:
  - Phân tách rõ ràng giữa `observed_at` (thời điểm quan sát thực tế từ thiết bị/file nhị phân) và `generated_at` (thời điểm kết xuất JSON).
  - Mọi trường dữ liệu đều gắn kèm cấu trúc bằng chứng đầy đủ: `evidence_id`, `artifact_path`, `artifact_sha256`, `observed_at`, `generated_at`, `device_id`, `game_version`, `observation_method`, `confidence`, `raw_evidence_reference`.
  - Các trường tọa độ ước tính hoặc thông tin chưa kiểm chứng được gắn nhãn **`HYPOTHESIS`** và đánh dấu **`is_production_executable: false`**, đảm bảo không được đưa vào thực thi tự động ngoài production.

---

## 2. Kiến trúc & Công nghệ Triển khai ATFarm Core (Phase 4)

Hệ thống được xây dựng hoàn toàn độc lập theo mô hình đa tầng chuẩn Blueprint v1.1:
* **Ngôn ngữ lõi Backend:** Rust 1.96.0, Tokio 1.42 (Async Runtime).
* **Mô hình Tác tử (Actor Model):** Mỗi thiết bị là một async actor độc lập, giao tiếp qua bounded channel và điều khiển bởi cancellation token (`tokio::sync::watch`).
* **Cơ sở dữ liệu Bền vững:** SQLite (`crates/store`) với chế độ WAL (`PRAGMA journal_mode = WAL`), bảng di trú `schema_migrations`, lưu trữ cấu hình thiết bị, nhật ký vàng và bằng chứng ảnh chụp.
* **Hợp đồng Checkbox Auto Run (Section 08.2.1):**
  - Trạng thái `armed` chỉ tồn tại trong bộ nhớ RAM, khi khởi động lại ứng dụng luôn mặc định là `false` (Fail-Closed).
  - Không có bất kỳ nút bấm Start/Pause/Stop công khai nào trên UI hay IPC.
  - Hệ thống chỉ chuyển sang `Preflight -> Running` khi đồng thời thỏa mãn: `device.armed == true` VÀ `task.enabled == true` VÀ `task.availability == "released"` VÀ thiết bị nằm trong allowlist (`192.168.1.168:5555`), online, đúng generation và đúng foreground package (`com.blackhole.jx2mobile`).

---

## 3. Đặc tả Hợp đồng Game State Provider v1.1

Hợp đồng [GAME_STATE_PROVIDER_CONTRACT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/GAME_STATE_PROVIDER_CONTRACT.md) được thiết lập với các thuộc tính chuẩn:
1. **Trường dữ liệu độc lập (`StateField<T>`):** Gồm `value`, `source`, `observed_at`, `confidence`, `ttl_seconds`, `validity`, `generation`, `evidence_id`.
2. **TTL phân bổ riêng biệt:**
   - HP / Mana: **5 giây** (biến thiên nhanh).
   - EXP / Gold / Silver / Active Quest: **30 giây**.
   - Map: **60 giây**.
   - Level / Max HP / Max Mana / Inventory: **120 - 300 giây**.
   - Character Name: **3.600 giây**.
3. **Cơ chế Fail-Closed:** Khi frame quá hạn TTL (30s) hoặc độ tin cậy < 0.85, dữ liệu tự động chuyển sang `Expired` hoặc `Unknown`, giao diện hiển thị `—`. Khi phát hiện WebView CAPTCHA (`assets/captcha.html`), hệ thống dừng ngay lập tức và chuyển sang `Blocked`.

---

## 4. Báo cáo Kết nối Thiết bị Thực nghiệm: Samsung Galaxy S7

Báo cáo chi tiết tại [S7_CONNECTION_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/S7_CONNECTION_REPORT.md):
- **Endpoint kiểm định:** `192.168.1.168:5555`.
- **Thiết bị:** Samsung Galaxy S7 (`SM-G930F`), Android 10 (SDK 29), CPU `arm64-v8a`.
- **Trạng thái:** `Online`, heartbeat ping trung bình **~770 ms**.
- **Ứng dụng tiền cảnh:** `com.blackhole.jx2mobile/org.cocos2dx.cpp.AppActivity` (đạt điều kiện preflight).
- **Quyền hạn ADB:** `uid=2000(shell)` hoàn toàn không root, không can thiệp bộ nhớ hoặc phá vỡ sandbox Android.

---

## 5. Kết quả Benchmark Đa Tầng (Simulated Actors vs Real Hardware)

Bộ benchmark suite thực thi qua binary `atfarm-benchmark` đã thu thập dữ liệu thô tại [BENCHMARK_RAW_RESULTS.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/BENCHMARK_RAW_RESULTS.json) và tổng hợp tại [BENCHMARK_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/BENCHMARK_REPORT.md):

| Phân loại | Số Tác tử | Loại Thiết bị | Tổng Sự kiện | Throughput (ev/s) | P50 (ms) | P95 (ms) | P99 (ms) | Hủy (ms) | Tái KN (ms) | RAM Cuối | RAM Tăng | RAM/Actor |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Baseline S7** | 1 | **Real Hardware (S7)** | 1 | 1 | 776.99 | 776.99 | 776.99 | 0.05 | 776.99 | 18.6 MB | +0.10 MB | 102.4 KB |
| **Simulated** | 1 | Simulated Actor | 100 | 28.163 | 0.02 | 0.03 | 0.04 | 0.05 | 0.00 | 18.5 MB | +0.01 MB | 14.8 KB |
| **Simulated** | 10 | Simulated Actor | 1.000 | 178.377 | 0.03 | 0.04 | 0.07 | 0.05 | 0.00 | 18.6 MB | +0.14 MB | 14.8 KB |
| **Simulated** | 50 | Simulated Actor | 5.000 | 218.083 | 0.03 | 0.04 | 0.13 | 0.05 | 0.00 | 19.2 MB | +0.72 MB | 14.8 KB |
| **Simulated** | 100 | Simulated Actor | 10.000 | 230.372 | 0.03 | 0.04 | 0.16 | 0.05 | 0.00 | 19.9 MB | +1.45 MB | 14.8 KB |
| **Simulated** | 500 | Simulated Actor | 25.000 | 248.541 | 0.03 | 0.04 | 0.17 | 0.05 | 0.00 | 25.7 MB | +7.23 MB | 14.8 KB |
| **Simulated** | 1.000 | Simulated Actor | 20.000 | 241.407 | 0.03 | 0.04 | 0.15 | 0.05 | 0.00 | 33.0 MB | +14.45 MB | 14.8 KB |

> [!IMPORTANT]
> **Tuyên bố Trung thực Kỹ thuật:**
> Kết quả đo lường mốc 10 đến 1.000 tác tử là **mô phỏng actor Tokio với Mock Provider trong bộ nhớ**, chứng minh năng lực chịu tải và tiêu hao RAM cực thấp (~15 KB/actor) của kiến trúc async. **Tuyệt đối không tuyên bố hỗ trợ 1.000 thiết bị vật lý thật.**

---

## 6. Giao diện Người dùng Compact V5 (UI/UX)

- **Kích thước tiêu chuẩn:** 660 × 720 DIP, không sidebar, không dashboard phức tạp.
- **Header Fluent:** Chiều cao 38 DIP, hỗ trợ kéo cửa sổ, logo ATFarm, nút chuyển đổi theme (Light / Dark / System).
- **Danh sách Thiết bị:** Mỗi thiết bị hiển thị đúng 1 dòng (Checkbox, Tên thiết bị, Endpoint, Trạng thái Online, Level, Vàng, Trạng thái chạy, Menu 3 chấm).
- **Tổng Vàng Online:** Tính toán độc quyền từ các quan sát hợp lệ còn trong hạn TTL.
- **3 Tab Chức năng:** 1. Điều khiển, 2. Tiện ích, 3. Thông tin.
- **Ảnh chụp giao diện thật:** Đã xuất bản tại [compact_v5_ui.png](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/compact_v5_ui.png).

---

## 7. Danh mục Toàn bộ Deliverables của Phase 4

| STT | Tên Deliverable | Định dạng | Mô tả Nghiệm thu |
| :---: | :--- | :---: | :--- |
| 1 | [atfarm.exe](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/target/debug/atfarm.exe) | Binary | Bản phát triển ATFarm Core khởi chạy snapshot Compact V5 sạch sẽ. |
| 2 | [atfarm-benchmark.exe](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/target/debug/atfarm-benchmark.exe) | Binary | Công cụ benchmark đa tác tử 1..1.000 actors và đo thiết bị thật S7. |
| 3 | [BENCHMARK_RAW_RESULTS.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/BENCHMARK_RAW_RESULTS.json) | JSON | Dữ liệu thô kết quả benchmark: throughput, P50/P95/P99, RAM. |
| 4 | [BENCHMARK_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/BENCHMARK_REPORT.md) | Markdown | Báo cáo phân tích chuyên sâu hiệu năng và giới hạn mở rộng. |
| 5 | [S7_CONNECTION_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/S7_CONNECTION_REPORT.md) | Markdown | Báo cáo kiểm định kết nối Galaxy S7 thật qua ADB. |
| 6 | [compact_v5_ui.png](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/compact_v5_ui.png) | Image | Ảnh chụp màn hình giao diện Compact V5 kích thước 660×720 DIP. |
| 7 | [GAME_STATE_PROVIDER_CONTRACT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/GAME_STATE_PROVIDER_CONTRACT.md) | Markdown | Đặc tả hợp đồng Provider v1.1 với field-level TTL độc lập. |
| 8 | [RESOURCE_DEPENDENCY_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/RESOURCE_DEPENDENCY_REPORT.md) | Markdown | Báo cáo đối chiếu `package.ini` gốc và trạng thái `settings.pak`. |
| 9 | [PAK_FORMAT_EVIDENCE.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/PAK_FORMAT_EVIDENCE.md) | Markdown | Báo cáo phân loại byte cờ 0x00, 0x10, 0x20 không đánh đồng DRM. |
| 10 | [NPC_CATALOG.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/NPC_CATALOG.json) | JSON | Danh mục NPC chuẩn hóa có bằng chứng OCR, `game_id: null`. |
| 11 | [QUEST_CATALOG.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/QUEST_CATALOG.json) | JSON | Danh mục nhiệm vụ phân tách `observed_at` và `generated_at`. |
| 12 | [MAP_CATALOG.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/MAP_CATALOG.json) | JSON | Danh mục bản đồ gắn cờ `is_production_executable: false`. |
| 13 | [ITEM_CATALOG.json](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/ITEM_CATALOG.json) | JSON | Danh mục vật phẩm chuẩn mực có metadata bằng chứng. |
| 14 | [SHA256SUMS.txt](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/SHA256SUMS.txt) | Text | Bảng kiểm tra toàn vẹn mã băm 26 tệp tài nguyên và deliverables. |
| 15 | [PHASE_4_ACCEPTANCE_REPORT.md](file:///c:/Users/TINH-NGUYEN/Downloads/ATFarm/PHASE_4_ACCEPTANCE_REPORT.md) | Markdown | Báo cáo tổng hợp nghiệm thu Giai đoạn 4 toàn diện. |
