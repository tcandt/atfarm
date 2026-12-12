# Chính tuyến — checkpoint quan sát thực địa ngày 12/12/2026

**PARTIAL. Chưa nghiệm thu thực thi Task 741 hoặc toàn tuyến Lv1–76.**
Baseline nghiên cứu: `95d433e`, `d0324bc`. Tái sử dụng source và bằng chứng
hiện có, không tạo project hay thay thế primitive di chuyển/chiến đấu.

## Trạng thái thực tế cuối lượt kiểm tra

| Trường | Kết quả quan sát |
| --- | --- |
| Level / EXP | 19 / 1.446 trên ngưỡng 15.000 |
| Bản đồ | 350, Tương Dương |
| Môn phái / hệ phái trong RAM | 2 / 15 |
| Task cần xử lý | 741, Nhiệm vụ Khấu Chuẩn |
| Lưu Manh | **UNKNOWN / 20** |
| Thiêu tửu trong hành lý | **34 / 10**, tuple `(genre=2, detail=1, particular=12)`, place 2 |
| Nhiệm vụ kế tiếp | UNKNOWN; không tự chọn Task 742 |
| Nhận thưởng / hoàn tất Task 741 | UNVERIFIED |
| Nhiệm vụ cuối cùng hoàn thành trong lượt này | Chưa quan sát được nhiệm vụ hoàn thành |
| Level 76 | NOT_REACHED |
| Hoàn tất phạm vi chính tuyến đến Level 76 | UNVERIFIED |

Task 756 giữ riêng nhánh kỹ năng sống; Task 1714 thuộc Sư Môn. Không dùng
sự hiện diện đồng thời để tạo cạnh phụ thuộc chính tuyến. Level quan sát
không được ghi thành level mở khóa.

## Thay đổi đã triển khai trong workspace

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

## Bằng chứng và giới hạn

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
| Cargo test offline workspace | 298 passed, 0 failed |
| Desktop test | 36 passed |
| Desktop build | Exit 0 |
| Build canonical atfarm offline | Exit 0 |
| SQLite integrity / foreign keys thực tế | ok / 0 vi phạm |
| Hai lượt checkpoint sau sửa | PASS_LIVE_OBSERVATION_CHECKPOINT |
| Hoàn thành quest / lên cấp | Chưa thực hiện thành công |
| Benchmark CPU/RAM/giảm lệnh | Chưa thực hiện |

Log nguyên bản năm cổng ở
`qa/verify-main-quest-live-20261212/offline-round2/`.
Cargo.lock giữ SHA-256
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
Binary chuẩn đã chạy live: `target/debug/atfarm.exe`, SHA-256
`50e7adc8a8320061e18a8444104da46808aba2c452ed4b2ff63b393aa171e7eb`.
Các cổng kiểm thử xác nhận workspace đang làm việc; không phải chứng nhận
một checkout sạch của commit nghiên cứu cũ.

## Điều kiện để tiếp tục gameplay

1. Khép kín binding bộ đếm/điều kiện kill của Task 741 từ nguồn runtime có
   thẩm quyền; không suy đoán một KTask có giá trị trông giống số kill.
2. Xác minh NPC trả nhiệm vụ, lựa chọn hội thoại, ACK hoàn tất và phần thưởng.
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
