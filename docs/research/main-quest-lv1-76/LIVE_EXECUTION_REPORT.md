# Chính tuyến — checkpoint quan sát thực địa ngày 12/12/2026

**PARTIAL. Đã trả Task 741 trong QA live, Task 742 đang active. Chưa nghiệm
thu ATFarm tự thực thi toàn bộ nhiệm vụ hoặc toàn tuyến Lv1–76.**
Baseline nghiên cứu: `95d433e`, `d0324bc`. Tái sử dụng source và bằng chứng
hiện có, không tạo project hay thay thế primitive di chuyển/chiến đấu.

## Trạng thái thực tế cuối lượt kiểm tra

| Trường | Kết quả quan sát |
| --- | --- |
| Level / EXP | 19 / 1.834 trên ngưỡng 15.000 |
| Bản đồ | 205, Đông Biện Kinh |
| Môn phái / hệ phái trong RAM | 2 / 15 |
| Task cần xử lý | 742, Nhiệm vụ Khấu Chuẩn: trừng trị 10 Côn đồ |
| Bộ đếm Côn đồ | **UNKNOWN / 10**, không thay bằng 0/1 |
| Bộ đếm Lưu Manh trước khi trả Task 741 | Vẫn UNKNOWN; không ghi ngược thành 20 |
| Thiêu tửu trong hành lý | **24**, giảm từ 34 sau khi trả; tuple `(genre=2, detail=1, particular=12)`, place 2 |
| Chuyển nhiệm vụ quan sát được | **741 → 742**, không suy từ thứ tự ID |
| Hoàn tất Task 741 | VERIFIED_RUNTIME trong phạm vi QA có thao tác thủ công |
| Nhiệm vụ cuối cùng hoàn thành trong lượt này | 741, tại Xa Thái Quân, map 219 |
| Hoàn tất Task 742 | Chưa xác minh |
| Level 76 | NOT_REACHED |
| Hoàn tất phạm vi chính tuyến đến Level 76 | UNVERIFIED |

Task 756 giữ riêng nhánh kỹ năng sống; Task 1714 thuộc Sư Môn. Không dùng
sự hiện diện đồng thời để tạo cạnh phụ thuộc chính tuyến. Level quan sát
không được ghi thành level mở khóa.

## Trả Task 741 và bắt đầu Task 742

Người vận hành cho phép để việc giải bộ đếm Lưu Manh lại sau và thử trả
nhiệm vụ. Dùng liên kết NPC của game để đến Thiên Ba Dương phủ, mở hội
thoại Xa Thái Quân và chọn chính xác `Thăm hỏi Thái Quân`. Map đọc thực tế
là **219**, không phải map 604 trong catalog legacy.

Menu vào đã đối chiếu AutoKHT `NhiemVuPhuGoal.md:root.7@1462` và RAM thực.
Thêm bộ kiểm tra catalog dùng chung, ràng buộc task hiện hành, map, NPC
Kind 6 duy nhất, toàn văn trang và nhãn lựa chọn duy nhất. Rule chỉ cho
phép trang vào; không tự cho phép trang kế tiếp hoặc xác nhận hoàn tất.
Một câu trả lời menu dùng production native bridge; sáu trang nói chuyện
tiếp theo được thao tác QA thủ công và đọc RAM sau từng trang.

Ba snapshot cuối trong `turnin-after-advance6.json` cùng xác nhận Task 741
biến mất và Task 742 xuất hiện. EXP 1446 → 1834, Thiêu tửu 34 → 24 và
`KTask[110]` 3 → 4. Đây là bằng chứng chuyển nhiệm vụ/thưởng, không phải
binding bộ đếm kill hoặc bằng chứng level mở khóa.

Đã lưu chuyển nhiệm vụ, chuỗi hội thoại và hash nguồn vào
`OBSERVED_QUEST_TRANSITIONS.json`, graph và SQLite nghiên cứu. Cạnh này
không được cấp quyền làm prerequisite server chung. Workflow 741 version 2
ghi Task tiếp theo 742; workflow 742 version 1 có một mục tiêu KILL 10
Côn đồ, binding bộ đếm còn null. Cả hai vẫn DRAFT.

Liên kết Côn đồ của game đã đưa nhân vật đến Đông Biện Kinh, map 205.
`task742-route-status.json` quan sát được 13 Côn đồ Kind 0. Hai lượt native
QA trước đó chỉ phát lệnh tiếp cận, không chứng minh cast/sát thương/kill.
Các lần chạm QA thêm chưa có bằng chứng tiến độ; không được tính là kill.
Snapshot `task742-current.json` xác nhận PID 10804, level 19, map 205,
Task 742 và HP 2050. Không ghi nhận Task 742 đã hoàn tất.

Toàn bộ gameplay trên có nhãn **QA thủ công + một câu trả lời menu native**,
không phải PASS tự chạy end-to-end của ATFarm. Trước thao tác, thiết bị/task
ATFarm đều bỏ tích và không quan sát thấy tiến trình AutoKHT. Pin chọn rõ
`coexist_autokht_10384`; không restart game/LDPlayer. Quyền ADB Tap/Swipe đã
tắt lại sau QA.

## Thay đổi quan sát/checkpoint đã triển khai trong workspace

- Rust đọc hai mục tiêu độc lập từ catalog workflow có version. Bộ đếm thiếu
  trả `None`; không dùng fallback `0/1`, `KTask[110]=3` hay thứ tự UI làm số kill.
- Chỉ cộng các stack hành lý có binding và tên chính xác, trong snapshot hành
  lý còn hạn. Snapshot mất xác minh SHA/identity đưa về RECONCILE.
- Dùng `SqliteStore` hiện hữu: workflow bất biến theo version, objective rows,
  checkpoint và sự kiện được ghi trong một transaction. Migration schema 2
  sao lưu dữ liệu đã commit trong WAL trước khi nâng schema.
- Session mới phải RECONCILE. Chưa xác minh khóa nhân vật bền vững nên không
  dùng checkpoint cũ để cấp quyền thực thi sau đổi nhân vật hoặc reconnect.
- Vòng điều phối dừng nhiệm vụ nháp/chưa rõ mục tiêu trước bước chuẩn bị UI
  và guard có thể phát hành động. Không thêm vòng điều khiển song song.
- InfoTab nhận dữ liệu từ Rust, hiển thị riêng kill/item, lý do chặn và checkpoint.
  Giữ cơ chế checkbox hiện hữu.
- Exporter đọc SQLite ở chế độ chỉ đọc, đối chiếu objective rows với payload
  rồi cập nhật `CURRENT_QUEST_EXECUTION.json`. Roadmap sáu tab hiển thị bản
  checkpoint lưu, không tự nhận là nguồn live.

Workflow 741 vẫn **DRAFT**, `execution_ready:false`. Đây là tầng quan sát,
checkpoint và chặn trạng thái chưa rõ; chưa phải executor nhận/đánh/trả/thưởng.
Registry hiện chặn mọi workflow yêu cầu bật thực thi khi chưa có executor
được chứng minh.

## Bằng chứng checkpoint trước khi trả nhiệm vụ

Các đoạn về Task 741 dưới đây là lịch sử kiểm thử checkpoint trước khi trả;
không thay thế trạng thái mới Task 742 ở đầu báo cáo.

Lượt đầu phát hiện lỗi thật: trước khi chặn Task 741, host ghi một thao tác
`TOGGLE_SKILL_WHEEL` và hai bước `OBSERVE_ONLY`. Giữ nguyên kết quả FAIL ở
`qa/verify-main-quest-live-20261212/live-checkpoint-attempt1.json`.
Không đổi tên kết quả này thành PASS.

Sau khi đưa cổng chặn lên trước chuẩn bị UI, hai lượt host tiếp theo lưu
checkpoint #2 và #3, cùng dữ liệu mục tiêu, **0 hành động game** trong ring
forensic. Lượt cuối đọc lại cấu hình để xác nhận thiết bị và tất cả task đã
bỏ tích sau kiểm thử. Kết quả chỉ mang tên
`PASS_LIVE_OBSERVATION_CHECKPOINT`, không phải PASS_LIVE hoàn thành nhiệm vụ.

Mỗi lượt chỉ bật `nv-chinhtuyen` trên LDPlayer-1; kiểm tra tiến trình không
thấy AutoKHT. Hồ sơ pin chọn tường minh `coexist_autokht_10384`; SHA-256:
`e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`.
Không đóng/restart game hoặc LDPlayer. Game PID đổi giữa các probe cũ;
không tái sử dụng PID cũ làm định danh. Lượt host cuối đọc PID 10804.

Ảnh QA sau cuộn danh sách nhiệm vụ xác nhận nội dung yêu cầu 20 Lưu Manh và
10 Thiêu tửu, nhưng không hiển thị bộ đếm kill hiện tại. Một thao tác chạm
biểu tượng sách không làm giao diện thay đổi; không ghi nhận nó là mở bảng
nhiệm vụ thành công. Chụp ảnh/cuộn/chạm QA nằm ngoài auto runtime, không
được tính là hành động của ATFarm.

Nguồn đối chiếu AutoKHT phục hồi
`qa/verify-phase-b/b10/recovered-source/projections/NhiemVuPhuGoal.md`
có nhánh so sánh Task 741 tại `root.7@6421`, kiểm tra 10 Thiêu tửu tại
`@6463`, gọi `FightCountMonster("Lưu Manh",25)` tại `@6542`.
Đây là tham số lời gọi tĩnh, **không phải bằng chứng server yêu cầu 25 kill**.
Không thay yêu cầu 20 của client bằng tham số đó.

Ba record task source đã đọc chưa cung cấp con trỏ condition/KillerCondition
cho nhiệm vụ hiện tại. Kiểm tra export của đúng binary e96f37bc không tìm thấy
tên export chứa KTask/KMission/KUiNewTask/KillerCondition; điều này chỉ nói
về tên export, không chứng minh các cấu trúc/hàm không tồn tại.
REA evidence bundle nằm local tại
`qa/verify-main-quest-live-20261212/native-exports-evidence.json`.

## Kiểm chứng

| Kiểm tra | Kết quả |
| --- | --- |
| Cargo clippy offline, workspace/all targets, warnings=error | Exit 0 |
| Cargo test offline workspace | 300 passed, 0 failed |
| Desktop test | 36 passed |
| Desktop build | Exit 0 |
| Build canonical atfarm offline | Exit 0 |
| SQLite integrity / foreign keys thực tế | ok / 0 vi phạm |
| Checkpoint Task 742 trong host thực tế | PASS_LIVE_OBSERVATION_CHECKPOINT, checkpoint #5 |
| Hoàn thành Task 741 trong QA | VERIFIED_RUNTIME có thao tác thủ công; level vẫn 19 |
| JSON/schema/SQLite và logic AND/OR | PASS cấu trúc, 4 test; coverage vẫn PARTIAL |
| Roadmap localhost | Tổng quan Task 742 và cạnh liền 741 → 742 đã kiểm tra bằng trình duyệt |
| Benchmark CPU/RAM/giảm lệnh | Chưa thực hiện |

Log nguyên bản năm cổng ở
`qa/verify-main-quest-live-20261212/offline-turnin-round2/`.
Cargo.lock giữ SHA-256
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
Binary chuẩn đã chạy live: `target/debug/atfarm.exe`, SHA-256
`66204c1f82e67b518f030f231f5912a0978e2db09537575b4505a3bc6982ccf7`.
Các cổng kiểm thử xác nhận workspace đang làm việc; không phải chứng nhận
một checkout sạch của commit nghiên cứu cũ.

Lượt `offline-turnin/` đầu có lỗi Clippy doc comment; giữ nguyên log FAIL.
Một lượt QA checkpoint Task 742 báo thiếu checkpoint do polling trước khi
host lưu xong (#4 vẫn có trong DB). Đã sửa QA chờ cả
`checkpoint_saved_at_ms`, kiểm thử lại đạt checkpoint #5; giữ nguyên biên
nhận lần thất bại. Không dùng kết quả retry để sửa biên nhận cũ.

Ảnh đã kiểm tra trực quan:
`screenshots/task742-after-turnin.png`,
`screenshots/roadmap-task742-overview.png`,
`screenshots/roadmap-task742-observed-edge.png`
trong thư mục QA trên. Graph thu gọn có 7 node, 1 cạnh; console không có
lỗi trong lượt kiểm tra sau sửa. Cạnh UI vẫn nét đứt, cạnh quan sát live
nét liền xanh. `CURRENT_CHARACTER_RESEARCH.json` đã đánh dấu snapshot
741/map350 cũ là lịch sử, bị thay thế bởi checkpoint hiện tại.

## Điều kiện để nghiệm thu tự chạy tiếp

1. Khép kín binding bộ đếm/điều kiện kill của Task 742 từ nguồn runtime có
   thẩm quyền; không suy đoán một KTask có giá trị trông giống số kill.
2. Xác minh chiến đấu, NPC trả Task 742, hội thoại và ACK phần thưởng.
3. Chỉ bổ sung cạnh chuyển nhiệm vụ khi quan sát được Task tiếp theo thật.
4. Bổ sung executor qua primitive hiện có, kiểm thử từng bước trước khi
   chuyển workflow khỏi DRAFT. Định danh nhân vật bền vững vẫn cần xác minh
   trước khi cấp quyền smart resume qua nhiều session.

Lệnh tái tạo checkpoint/roadmap:

```powershell
py tools/export_main_quest_execution.py --database artifacts/runtime-data/atfarm.db
py tools/build_main_quest_viewer.py
```

Không đưa runtime database, diagnostics, logs thiết bị, binary hay dữ liệu
tài khoản lên Git.

## Phạm vi lưu Git của milestone này

Workspace có nhiều thay đổi nguồn và module nền chưa được Git theo dõi từ
trước milestone. Không gom toàn bộ chúng vào commit nghiên cứu mới. Commit
milestone chỉ lưu catalog nháp, exporter, công cụ QA checkpoint, audit và
roadmap/báo cáo. Các sửa đổi tích hợp Rust/InfoTab đã build và kiểm tra trong
workspace vẫn nằm tại chỗ để tiếp tục; commit tài liệu này không được coi
là snapshot phát hành chứa đầy đủ thay đổi runtime.
