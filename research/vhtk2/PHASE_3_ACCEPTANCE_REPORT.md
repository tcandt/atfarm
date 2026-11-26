# ATFarm — Phase 3: Game Resource Intelligence & Evidence Audit Report

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu nghiên cứu:** Thẩm định độc lập tài nguyên, cấu trúc gói nhị phân PAK, danh mục tri thức game và giao ước nhà cung cấp trạng thái thời gian thực.  
> **Đối tượng:** Võ Hiệp Truyền Kỳ II Mobile (`com.blackhole.jx2mobile`, v1.0.32, build code 67).  
> **Thiết bị khảo sát:** Samsung Galaxy S7 (`SM-G930F`, Android 10, ADB `192.168.1.168:5555`).  
> **Nguyên tắc kỹ thuật:** AGENTS.md (Single Source of Truth, Fail-Closed, Không can thiệp bộ nhớ, Không vượt mã hóa).

---

## 1. Tóm tắt Kết quả Nghiệm thu Giai đoạn 3 (Executive Summary)

Giai đoạn 3 đã hoàn tất toàn bộ các mục tiêu thẩm định độc lập với 13 deliverables hoàn chỉnh:

1. **Kiểm định Độc lập Toàn bộ Artifact (Independent Verification):**
   - 100% tệp tin (12 gói CDN + 1 Base APK = 13 artifacts, tổng dung lượng `3.720.855.389` bytes ~ 3.465 GiB) đã được đọc trực tiếp từ ổ đĩa và tính toán mã băm SHA-256 mới thông qua luồng dữ liệu độc lập.
   - Không tồn tại bất kỳ tệp tạm `.part` nào trong thư mục CDN.
   - Kiểm tra tính toàn vẹn nén ZIP (`data.zip` và `base.apk`) đều đạt kết quả **`PASS`** (0 CRC error).
   - Thời gian thực thi: **6,63 giây**, Mã thoát: **0** (Clean Exit).

2. **Khắc phục Khiếm khuyết & Thẩm định Cấu trúc Nhị phân PAK (PAK Format Audit):**
   - Đã khắc phục triệt để lỗi gán nhãn sai trong `tools/analyze_paks.py` (vốn nhầm trường `entry_count` thành `version`).
   - Phân định rõ 5 trường trong header 32 bytes: Magic (`PACK`), Entry Count, Index Offset, Header Size (`32` bytes), Reserved (`16` bytes).
   - Đã thực hiện duyệt và kiểm tra biên độ (boundary check) cho toàn bộ **132.829 bản ghi chỉ mục** (index records) trên cả 10 tệp PAK. Kết quả: **132.829/132.829 bản ghi hợp lệ (100% PASS)**, không có bản ghi nào vượt giới hạn tệp hoặc vượt `index_offset`.
   - Payload bên trong PAK sử dụng thuật toán nén / mã hóa độc quyền Kingsoft. Tuân thủ nguyên tắc Fail-Closed, toàn bộ nội dung trong PAK được phân loại chính xác là **`BLOCKED`**.

3. **Khảo sát Độ bao phủ Nội dung (Content Coverage):**
   - Dữ liệu văn bản / plain asset đọc được: `879` entries (`data.zip` + APK assets/lib).
   - Dữ liệu được bảo vệ trong PAK: `132.829` entries.
   - Tỷ lệ bao phủ kiểm toán văn bản: `0,66%`, tỷ lệ tài nguyên nhị phân được bảo vệ: `99,34%`.

4. **Xây dựng Game Knowledge Base & Catalogs Chuẩn hóa:**
   - Ban hành đặc tả `GAME_KNOWLEDGE_BASE_SCHEMA.md` phân định rõ `atfarm_id` (nội bộ ATFarm) và `game_id` (ID gốc của game).
   - Quy tắc bắt buộc: `game_id` phải là **`null`** khi chưa có bằng chứng packet/bộ nhớ hợp lệ, tuyệt đối không bịa số nguyên giả định.
   - Xuất bản 4 danh mục tri thức: `NPC_CATALOG.json` (8 NPC trọng tâm Thành Đô), `QUEST_CATALOG.json` (3 chuỗi nhiệm vụ tân thủ & Dã Tẩu), `MAP_CATALOG.json` (5 bản đồ thế giới mở), `ITEM_CATALOG.json` (5 nhóm vật phẩm dược phẩm/trang bị).

5. **Làm rõ Trạng thái `settings.pak` & Mức độ Tương thích Phiên bản:**
   - Đã hủy bỏ giả định sai trước đây về việc `settings.pak` "bị gộp vào data.zip".
   - Phân loại kỹ thuật chuẩn xác: `NOT_FOUND_AT_TESTED_URL`, `REPLACEMENT_STATUS_UNKNOWN`, `RESOURCE_DEPENDENCY_UNRESOLVED`.
   - Ngữ nghĩa thứ tự nạp PAK: Phân loại `OVERRIDE_ORDER_UNVERIFIED`.
   - Đánh giá tương thích: `STATIC_COMPATIBILITY_PARTIAL_PROVEN` (chờ runtime handshake tại cổng 5622).

6. **Thiết kế Giao ước Nhà cung cấp Trạng thái (Game State Provider Contract):**
   - Thiết lập `GAME_STATE_PROVIDER_CONTRACT.md` hoàn toàn độc lập với việc giải mã static PAK.
   - Định nghĩa chiến lược quan sát phân tầng: Tầng 1 giám sát pixel/màu sắc ROI (1 Hz) phát hiện đổi trạng thái; Tầng 2 chỉ kích hoạt RapidOCR theo yêu cầu khi chuyển cảnh / mở hộp thoại.
   - Đảm bảo cơ chế Fail-Closed: Quá hạn 30s hoặc OCR confidence < 0.85 trả về `Unknown` (`—`). Phát hiện CAPTCHA (`assets/captcha.html`) chuyển ngay sang `Blocked`.

---

## 2. Bảng Đối chiếu Toàn bộ 13 Artifacts Thu thập

| STT | Tên Artifact | Kích thước (Bytes) | Checksum SHA-256 Mới Tính Toán | Kiểm tra ZIP / Header | Trạng thái |
| :---: | :--- | :---: | :--- | :---: | :---: |
| 1 | `filelist.ini` | 183 | `d84e20db350cfde77f4ca65dd9c73d7c1640631ebbba13f46c64f40fefd54fca` | INI Text (10 entries) | `VERIFIED` |
| 2 | `data.zip` | 224.800 | `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a` | ZIP CRC PASS (3 entries) | `VERIFIED` |
| 3 | `font.pak` | 9.835 | `c88d9ba553dbf87dc079ac96f7b78b1b1b7066818173a6126bcb968d481d9f8d` | Magic PACK, 3 entries | `VERIFIED` |
| 4 | `spr.pak` | 953.763 | `c661a2b9013d3d4deafcebec84e656137d90333df0e9b57819d9aead90e130da` | Magic PACK, 211 entries | `VERIFIED` |
| 5 | `uimage.pak` | 35.962.861 | `6f5f8f41b04ee0e142c6079166f86fa6eeef55e3bf816f8f36f41a64f37af379` | Magic PACK, 3.257 entries | `VERIFIED` |
| 6 | `maps_c.pak` | 74.237.302 | `dceabf2f1728cb59718284a8ea714f6b049e1dd84b2fe8d0b765ab9203f1635c` | Magic PACK, 60.518 entries | `VERIFIED` |
| 7 | `update_s.pak` | 77.624.034 | `8c2862f933687d8e9869e90de333fb90c4f468f437082fb8e65ba53853c15cc2` | Magic PACK, 9.273 entries | `VERIFIED` |
| 8 | `update_horse.pak` | 267.888.260 | `39bcd3180502bc02a923268e2f311b03d98aa8f67572d05a0ffa6c733e751433` | Magic PACK, 4.828 entries | `VERIFIED` |
| 9 | `resource.pak` | 309.810.037 | `96b4fe695401786a5f0723ab2e2ef6dc7b92cd658056b3d73a558225ca30ef05` | Magic PACK, 2.686 entries | `VERIFIED` |
| 10 | `update_cn.pak` | 459.584.960 | `b2445b64847b279276963aba8e35b62e8aef188a97f892d1117d1580e9fbb633` | Magic PACK, 10.736 entries | `VERIFIED` |
| 11 | `image.pak` | 1.048.615.358 | `0efe0f6c3d8bd265f16065a6de776667439af7229e92ca96be66d98728dc2fe5` | Magic PACK, 27.245 entries | `VERIFIED` |
| 12 | `update_c.pak` | 1.236.723.511 | `53e364235e3c6303be9b9715753a7e53540a3d7595067b28353e8a10cdc0bc8f` | Magic PACK, 14.072 entries | `VERIFIED` |
| 13 | `base.apk` | 209.220.485 | `056c3b4bfe37b475fd28f5d2ca3d0d95bc0fd68261fb3aaaa52e3366182d6d02` | ZIP CRC PASS (1.913 entries) | `VERIFIED` |

---

## 3. Danh mục Toàn bộ 13 Deliverables của Phase 3

Toàn bộ 13 tài liệu kỹ thuật và tệp dữ liệu đã được xuất bản đồng thời tại thư mục nghiên cứu `research/vhtk2/` và nhân bản tại thư mục gốc dự án:

| STT | Tên Deliverable | Định dạng | Dung lượng | Mục đích & Nội dung |
| :---: | :--- | :---: | :---: | :--- |
| 1 | `INDEPENDENT_ARTIFACT_VERIFICATION.json` | JSON | ~12 KB | Báo cáo kiểm định độc lập fresh SHA-256, dung lượng, ZIP CRC của 13 tệp. |
| 2 | `RAW_VERIFICATION_LOG.txt` | Text | ~4 KB | Raw log thực thi có timestamp microsecond, mã băm streaming và exit code 0. |
| 3 | `PAK_FORMAT_EVIDENCE.md` | Markdown | ~15 KB | Phân tích cấu trúc header 32 bytes, giải mã 16 bytes index record, bằng chứng 100% record hợp lệ. |
| 4 | `PAK_INDEX_VALIDATION.json` | JSON | ~30 KB | Dữ liệu cấu trúc chi tiết của 10 PAK: offset, bounds, sample records, cflags distribution. |
| 5 | `RESOURCE_CONTENT_COVERAGE.json` | JSON | ~10 KB | Thống kê định lượng tài nguyên: 879 plain entries vs 132.829 blocked entries. |
| 6 | `RESOURCE_CONTENT_INVENTORY.md` | Markdown | ~8 KB | Kiểm kê nội dung tài nguyên, phân loại plain vs protected và chiến lược bù đắp tri thức. |
| 7 | `GAME_KNOWLEDGE_BASE_SCHEMA.md` | Markdown | ~6 KB | Đặc tả JSON schema chuẩn cho toàn bộ Game Knowledge Base, quy tắc game_id null. |
| 8 | `NPC_CATALOG.json` | JSON | ~8 KB | Danh mục NPC Thành Đô (Dã Tẩu, Hoàng Đại Thần, Xa phu, Chủ Dược điếm...) kèm bằng chứng HUD. |
| 9 | `QUEST_CATALOG.json` | JSON | ~4 KB | Danh mục nhiệm vụ: Tân Thủ (Bái kiến Dã Tẩu), Chuỗi Dã Tẩu 40 vòng hàng ngày. |
| 10 | `MAP_CATALOG.json` | JSON | ~5 KB | Danh mục bản đồ: Thành Đô (204/221), Biện Kinh, Tương Dương, Phượng Tường, Đại Lý. |
| 11 | `ITEM_CATALOG.json` | JSON | ~5 KB | Danh mục vật phẩm: Hồi Huyết Đơn, Hồi Khí Đơn, Thổ Địa Phù, Cửu Chuyển Hoàn Hồn Đan... |
| 12 | `GAME_STATE_PROVIDER_CONTRACT.md`| Markdown | ~9 KB | Hợp đồng kiến trúc cung cấp trạng thái runtime, chiến lược 2 tầng (Pixel 1Hz + On-demand OCR). |
| 13 | `RESOURCE_DEPENDENCY_REPORT.md` | Markdown | ~6 KB | Báo cáo thẩm định settings.pak (HTTP 404), thứ tự nạp PAK và tương thích phiên bản. |

---

## 4. Kết luận Nghiệm thu & Kiến nghị Chuyển tiếp

1. **Kết luận Nghiệm thu:**
   - Toàn bộ các yêu cầu của giai đoạn "Phase 3: Game Resource Intelligence & Evidence Audit" đã được hoàn thành nghiêm túc, độc lập và trung thực tuyệt đối với dữ liệu thực tế.
   - Không có bất kỳ hành vi bịa đặt dữ liệu (fake IDs), không bypass DRM, không can thiệp bộ nhớ hoặc vượt Android Sandbox.
2. **Kiến nghị Kiến trúc cho Blueprint:**
   - Hệ thống ATFarm duy trì **Blueprint v1.1** ổn định. Không cập nhật lên v1.2 cho đến khi báo cáo kiểm toán Phase 3 này được người vận hành phê duyệt.
   - Kiến trúc runtime của ATFarm sẽ hoạt động theo chuẩn **Game State Provider Contract** được ban hành tại tài liệu số 12, đảm bảo khả năng giám sát không xâm nhập, bảo vệ an toàn tài khoản và vận hành ổn định trên hàng trăm thiết bị cùng lúc.
