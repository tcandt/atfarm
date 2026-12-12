# Chính tuyến KHT2M Level 1–76

Trạng thái: **PARTIAL**. Ưu tiên Võ Đang Tục Gia sau khi gia nhập môn phái.
Bộ dữ liệu dùng cho nghiên cứu; workflow Task 741 đã có tầng quan sát và
checkpoint trong Rust, vẫn ở DRAFT và chưa được cấp quyền thực thi gameplay.

Milestone live mới nhất: [LIVE_EXECUTION_REPORT.md](LIVE_EXECUTION_REPORT.md).
`CURRENT_QUEST_EXECUTION.json` xuất từ SQLite của host; roadmap hiển thị
checkpoint lưu, không phải kết nối live. Không dùng checkpoint này để tự tiếp
tục sau đổi nhân vật khi chưa xác minh định danh.

## Tra cứu

Mở `QUEST_ROADMAP_LV1_76.html` trực tiếp hoặc chạy:

```powershell
py -m http.server 8776 --bind 127.0.0.1 --directory docs/research/main-quest-lv1-76
```

Địa chỉ: <http://127.0.0.1:8776/QUEST_ROADMAP_LV1_76.html>.
Trang HTML nhúng toàn bộ dữ liệu và Cytoscape 3.30.4, không cần CDN.
Sáu tab gồm tổng quan, sơ đồ nhánh, bảng lọc, chi tiết, bản đồ và bằng chứng.
Nút phóng/thu, kéo nền đồ thị, toàn màn hình, tìm node và thu gọn chuỗi dùng
trên dữ liệu đã trích xuất. Nội dung đầy đủ nằm trong phần chi tiết.
Toàn màn hình dùng overlay toàn vùng trang.

`QUEST_LIST.xlsx` có bảng Quest ID, bước UI và nguồn bằng chứng, kèm bộ lọc
và hàng tiêu đề cố định. Các ô UNKNOWN không được hiểu thành giá trị 0.

## Phân biệt danh tính và bằng chứng

- `quest_id`: Task_ID thực trong bảng nhiệm vụ client.
- `ui_task_id`: ID của chuỗi hướng dẫn, không thay thế Task_ID.
- `node_key`, `step_key`, `chain_id`: khóa nội bộ để liên kết dữ liệu nghiên cứu.
- `VERIFIED_RESOURCE`: chỉ xác nhận trường được nêu trong `verification_scope`.
- `observed_active`: đã thấy ID trong snapshot RAM; không chứng minh hoàn tất.
- `ui_display_order`: thứ tự được lưu trong resource; không chứng minh điều
  kiện nhận nhiệm vụ phía server.
- `null`, `UNKNOWN`, `UNVERIFIED`: dữ liệu còn thiếu, không phải điều kiện cho qua.
- `execution_ready: false`: chưa cấp quyền thực thi từ catalog nghiên cứu.

Catalog giữ cả nhiệm vụ hằng ngày và nhiệm vụ phụ để tránh bỏ sót hoặc nhận
nhầm chúng thành chính tuyến. Phân nhóm nhánh là phân loại nghiên cứu;
không tự tạo cạnh tuần tự giữa các Quest ID.

## Các tệp chính

| Tệp | Nội dung |
| --- | --- |
| MASTER_QUEST_CATALOG.json | 1.117 Task_ID và nội dung mục tiêu riêng từng nhiệm vụ |
| QUEST_STEPS.json | 158 chuỗi, 657 bước UI, phép so sánh KTask bằng giá trị |
| QUEST_BRANCHES.json | Nhóm tra cứu; điều kiện vào nhánh còn UNKNOWN |
| QUEST_DEPENDENCY_GRAPH.json | 499 cạnh UI nét đứt và cạnh 741 → 742 quan sát trong QA; chưa cấp quyền prerequisite server |
| QUEST_LEVEL_INDEX.json | Level 1–76; chỉ giữ mốc ghi trực tiếp trong nội dung |
| FACTION_QUESTS.json | Phạm vi Võ Đang Tục Gia và giới hạn xác minh hệ phái |
| MAP_UNLOCK_REQUIREMENTS.json | Danh sách map cần tìm điều kiện; không suy mở map từ điểm đến |
| QUEST_ITEM_REQUIREMENTS.json | Nhóm vật phẩm đã đọc chi tiết và vai trò sử dụng |
| NPC_QUEST_MAPPING.json | ActionPoint chưa định kiểu; có cả NPC và quái |
| QUEST_DATABASE.sqlite | Các bảng quan hệ, khóa ngoại và payload đầy đủ |
| SOURCE_EVIDENCE.json | Nguồn, hash resource và phạm vi từng kết luận |
| SOURCE_CONFLICTS.json | Khác tên NPC, lỗi mã hóa trong resource |
| LEGACY_IMPORT_CONFLICTS.json | 30 ID legacy chưa thể nâng thành Quest ID thực |
| USER_RESEARCH_LEADS.json | Đầu mối từ 13 ảnh, tách dữ liệu PC/video chưa kiểm chứng |
| COVERAGE_REPORT.json | Độ phủ và các khoảng trống thực tế |
| UNRESOLVED_QUESTS.md | Các vấn đề cần đóng trước khi bật Auto Chính Tuyến hàng loạt |
| VERIFICATION_REPORT.json | Biên nhận kiểm tra, hash artifact và giới hạn runtime |
| FINAL_RESEARCH_REPORT.md | Kết quả milestone và các điều kiện chưa nghiệm thu |
| OBSERVED_QUEST_TRANSITIONS.json | Chuyển nhiệm vụ thực tế, thưởng, tiêu thụ vật phẩm và attribution từng lượt QA |
| CURRENT_QUEST_EXECUTION.json | Checkpoint host mới nhất: Task 742, level 19, map 205, Côn đồ UNKNOWN/10 |
| LIVE_EXECUTION_REPORT.md | Trả Task 741, kiểm thử checkpoint, bằng chứng và giới hạn tự chạy |

Các tệp Mermaid tổng thể và `branches/*.mmd` là bản đồ dữ liệu resource.
Nhóm không có chuỗi UI không được tự nối với các nhánh khác.

## Tái tạo và kiểm tra

Đầu vào PAK chỉ tồn tại local tại
`qa/verify-main-quest-lv1-76-20261212/`, không đưa lên Git.
Các bộ giải mã hiện hữu của workspace được tái sử dụng.

```powershell
py -X utf8 tools/build_main_quest_research.py
py -X utf8 tools/validate_main_quest_research.py
py -X utf8 tools/build_main_quest_viewer.py
py -X utf8 tools/finalize_main_quest_research.py
```

Lệnh finalize cần các biên nhận QA hiện có từ kiểm tra dữ liệu, build và trình
duyệt; không tạo thay thế kết quả kiểm thử khi thiếu đầu vào.

Builder resource toàn phần tái tạo graph/database từ nguồn tĩnh. Sau khi chạy
builder này, phải nhập lại các quan sát live bằng
`tools/export_main_quest_turnin.py` với nguồn RAM gốc trước khi validate và
build viewer; không coi graph chỉ từ resource là bản cập nhật gameplay.
Để cập nhật riêng checkpoint từ host, dùng:

```powershell
py tools/export_main_quest_execution.py --database artifacts/runtime-data/atfarm.db
py tools/build_main_quest_viewer.py
```

`tools/main_quest_xlsx.mjs` dùng `@oai/artifact-tool` trong runtime đi kèm
Codex. Tạo junction `node_modules` trong thư mục QA tạm tới thư viện runtime,
đặt bản sao builder tại đó và truyền đường dẫn repo làm đối số.
Đây là công cụ xuất báo cáo, không thêm dependency cho ứng dụng Rust.

Kiểm tra cấu trúc PASS chỉ có nghĩa schema, tham chiếu và cơ sở dữ liệu hợp
lệ. Nó không nâng nghiệm thu Level 1–76 hoặc gameplay thành PASS.
