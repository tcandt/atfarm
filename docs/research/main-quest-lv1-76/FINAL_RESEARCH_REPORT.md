# Báo cáo nghiên cứu chính tuyến KHT2M

Ngày: 12/12/2026. Phạm vi ưu tiên: Võ Đang Tục Gia sau gia nhập môn phái.
Nghiệm thu toàn tuyến Lv1–76: **PARTIAL, chưa hoàn thành**.

## Kết quả có bằng chứng

Đã trích xuất trực tiếp các PAK hiện có trên phiên game, tái sử dụng bộ giải mã
của workspace và tạo bộ JSON, SQLite, XLSX, Mermaid cùng HTML tra cứu offline.
Không sửa runtime, APK, thư viện game hoặc triển khai chạy chính tuyến hàng loạt.

| Hạng mục | Kết quả | Phạm vi kết luận |
| --- | ---: | --- |
| Task_ID thực | 1.117 | ID, tên, nội dung client |
| Ứng viên chính tuyến | 493 | Phân loại nghiên cứu, chưa duyệt điều kiện server |
| Chuỗi hướng dẫn UI | 158 | ID UI riêng, không thay thế Task_ID |
| Bước UI | 657 | Nội dung và ánh xạ KTask bằng giá trị |
| Cạnh trong chuỗi UI | 499 | Thứ tự hiển thị, không phải điều kiện nhận |
| Cạnh phụ thuộc server đã duyệt | 0 | Còn thiếu bằng chứng |
| Cấp mở khóa Task_ID đã xác minh | 0 | Không lấy dải level PC thay cho Mobile |
| ID active quan sát trong RAM | 3 | 741, 756, 1714 |
| Nhiệm vụ hoàn tất đã kiểm thử live | 0 | Chưa thực hiện gameplay |
| ID legacy cần xử lý | 30 | Có xung đột với danh tính UI |

Nguồn và hash nằm trong `SOURCE_EVIDENCE.json`. Hash PAK hiện tại được giữ
riêng với hash bảng giải nén. Một archive settings khác manifest cũ nhưng
projection nhiệm vụ và UI trùng; không coi toàn bộ archive là cùng phiên bản.
Một record settings có codec chưa hỗ trợ vẫn là khoảng trống dữ liệu.

Hai cẩm nang Mobile Phong Đô và Công Tôn Thư đã đọc qua trình duyệt.
Nguồn PC Việt Nam, Trung Quốc, Đài Loan và bản Immortal chỉ là đầu mối hoặc
khác phiên bản. Chưa xem được video nguồn và chưa rà soát hết mọi nguồn.
URL ứng viên Phượng Tường chuyển về trang chủ nên không được dùng làm bằng chứng.

## Tiếp tục từ nhân vật hiện tại

Probe chỉ đọc ghi nhận level 19, map 350 Tương Dương. Hồ sơ pin là
`coexist_autokht_10384`, SHA-256 thư viện game:
`e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e`.
Ba snapshot có độ trễ 128/55/55 ms; đây không phải benchmark tổng quát.
Probe chưa xác nhận môn phái/hệ phái hoặc hoàn tất nhiệm vụ.

Task 741 yêu cầu **20 Lưu Manh và 10 Thiêu tửu**, hai mục tiêu riêng.
Task 756 yêu cầu gặp Lý Phong Thu tại Tuyền Châu, được giữ như nhánh kỹ năng
sống hỗ trợ; chưa có bằng chứng đó là tiền đề AND bắt buộc của chính tuyến.
Task 1714 không được tự nhập vào chuỗi thế giới chỉ vì đang active.

Chặng kiểm chứng tiếp theo là đọc KillerCondition đúng Task_ID 741, xác nhận
số lượng vật phẩm và đúng thực thể Kind==0, rồi quan sát trước/sau một hành động
khi đã xác nhận cô lập controller. Không dùng tiến độ mặc định 0/1 của probe
làm bộ đếm giết quái. Mọi bản ghi nghiên cứu giữ `execution_ready:false`.

## Các phân biệt ảnh hưởng triển khai

- Task 600 lưu yêu cầu Triệu Diên Niên gửi ba thư cho Dã Tẩu. Quan hệ hợp/tách
  ba nhánh Khấu Chuẩn, Phạm Trọng Yêm, Vương Nghiệp Vĩ chưa được chứng minh.
- Task 761 yêu cầu mua 10 Phá Ma Chú để trả Trương Đình. Đây là bằng chứng
  vật phẩm trả nhiệm vụ; chưa chứng minh cơ chế tiêu hao khi đánh Hủ Thi Sư Môn.
- `ActionPoint talk` chứa cả nhãn quái. Không dùng nhãn này suy ra Kind NPC.
- KTask trong bảng UI là phép so sánh bằng để chọn dòng hướng dẫn.
  Không dùng nó như ngưỡng hoàn thành.
- Tập Nguyên/Tạp Nguyên, Vương Cấn/Vương Cẩn và một dòng Chiết Xung Bút có
  xung đột hoặc lỗi văn bản. Không tự cho phép tên gần đúng trong gameplay.
- Map/điểm đến resource chỉ là ứng viên vị trí. Chưa xác minh mở map, khả năng
  tiếp cận, giá Xa Phu từng tuyến, tồn kho NPC hoặc chi phí vật phẩm.

## Kiểm tra thực hiện

`VERIFICATION_REPORT.json` tổng hợp biên nhận thật và hash artifact.
Log nguyên bản nằm local tại `qa/verify-main-quest-lv1-76-20261212/`.

| Kiểm tra | Kết quả |
| --- | --- |
| JSON schema, ID, citation, node/edge, chu trình và SQLite | PASS cấu trúc |
| Logic AND/OR ba giá trị và UNKNOWN | 4 test PASS |
| Cargo clippy offline, tất cả target, warnings=error | Exit 0 |
| Cargo test offline workspace | 290 passed, 0 failed |
| Desktop test | 35 passed, 0 failed |
| Desktop build | Exit 0 |
| Build binary atfarm offline | Exit 0 sau khi đóng riêng ATFarm để bỏ khóa exe |
| XLSX | Ba sheet; kiểm tra số hàng, khóa tiêu đề và bộ lọc bằng XML ZIP |
| HTML localhost | Sáu tab, tìm/lọc, phân trang, thu gọn, zoom, pan và đường bước trước |
| Responsive | Overview/graph đã kiểm tra tại 390×844 |
| Mở rộng đồ thị | Đã sửa và kiểm tra overlay toàn vùng trang, thoát bằng nút/Escape |
| Gameplay Lv10–76 | NOT PERFORMED |

Lần thử fullscreen native đầu thất bại được giữ trong biên nhận ban đầu;
ảnh kiểm tra bổ sung cho thấy vùng đen khi đổi viewport. Bản cuối dùng CSS
overlay, đã kiểm tra trực quan lại, không tuyên bố fullscreen hệ điều hành.
Console không ghi nhận lỗi ở lượt kiểm tra cuối.

`Cargo.lock` giữ SHA-256:
`c8a3884005f55963ff7e5361fe91295901977c41d6db301d12904bf4d51a24de`.
Binary chuẩn `target/debug/atfarm.exe` có SHA-256:
`d93d8b6497a35996b266ba299e6e5311be1b8eb0a55747bbbaa8b2d653aeec67`.

Không đóng/restart LDPlayer hoặc game. Không lấy tiến độ Oracle làm PASS.
Cô lập controller chưa được chứng nhận cho một lượt gameplay; toàn bộ probe
của milestone này không phát hành động game.

## Điều kiện còn thiếu trước nghiệm thu toàn tuyến

Chưa xác định điểm kết thúc thực tế tại level 76, cấp mở khóa chính xác,
tiền đề server AND/OR, ràng buộc mở Giang Tân/Phong Đô, phần thưởng, giá/ID
vật phẩm và liên kết Task_ID với từng bước UI. Các Task_ID còn cô lập trong
đồ thị phụ thuộc server; phần sơ đồ hiện có không giải quyết khoảng trống đó.

Danh sách chi tiết trong `UNRESOLVED_QUESTS.md` và `COVERAGE_REPORT.json`.
Đủ tệp xuất và PASS cấu trúc không đồng nghĩa workflow Lv10–76 đã hoàn thiện.
Chưa có cơ sở bật Auto Chính Tuyến hàng loạt hoặc công bố giảm CPU/RAM.

## Cập nhật live checkpoint ngày 12/12/2026

Milestone tiếp theo đã triển khai quan sát nhiều mục tiêu và ghi checkpoint
trong host thực tế. Hai lượt sau bản sửa dừng trước hành động đều đạt
`PASS_LIVE_OBSERVATION_CHECKPOINT`: Lv19, map350, Task741, Thiêu tửu34/10,
kill Lưu ManhUNKNOWN/20. Không hoàn thành hoặc nhận thưởng quest trong
các lượt này. Lượt đầu FAIL do chuẩn bị skill wheel được giữ nguyên.

Chi tiết thay đổi, 5 cổng kiểm thử mới, audit bằng chứng lịch sử, hash binary,
giới hạn resume và blocker ở [LIVE_EXECUTION_REPORT.md](LIVE_EXECUTION_REPORT.md).
Các số liệu và hash ở phần trước thuộc milestone nghiên cứu trước đó.

## Trả Task 741 và tiếp tục Task 742

Sau lượt checkpoint nêu trên, đã trả Task 741 tại Xa Thái Quân trên map
219. Ba snapshot sau hội thoại xác nhận 741 → 742, EXP 1446 → 1834 và
Thiêu tửu 34 → 24; level vẫn 19. Bộ đếm Lưu Manh trước khi trả vẫn UNKNOWN.
Đây là QA có thao tác thủ công và một câu trả lời menu qua production
native bridge, không phải nghiệm thu ATFarm tự hoàn thành nhiệm vụ.

Task 742 yêu cầu 10 Côn đồ, không phải mục tiêu thu thập 5 khẩu cung trong
bước hướng dẫn khác. Nhân vật đã đến map 205 Đông Biện Kinh. Host đã lưu
checkpoint #5, Côn đồ UNKNOWN/10; chưa xác minh sát thương hoặc hoàn tất 742.

Đã lưu cạnh quan sát live riêng trong JSON/SQLite, chuỗi hội thoại, provenance,
workflow version và cập nhật viewer sáu tab. Cạnh 741 → 742 hiện nét liền
xanh; 499 cạnh UI giữ nét đứt và không trở thành prerequisite server.
Snapshot cũ của nhân vật đã đánh dấu lịch sử.

Năm cổng mới đều exit 0: Rust 300 test, frontend 36 test, Clippy và hai build.
Kiểm tra dữ liệu/schema/SQLite PASS cấu trúc; nghiệm thu toàn tuyến vẫn PARTIAL.
Log, hash binary, ảnh trình duyệt và các lượt thử chưa đạt được phân biệt
trong [LIVE_EXECUTION_REPORT.md](LIVE_EXECUTION_REPORT.md).
