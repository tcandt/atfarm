# Các vấn đề chưa xác minh

Ngày rà soát: 12/12/2026. Trạng thái toàn bộ phạm vi: **PARTIAL**.

## Chặn triển khai hàng loạt

1. Chưa có cấp mở khóa xác minh cho 1.117 Task_ID. Các mốc 4/6/8/10 trong
   một số dòng UI không được truyền thành cấp mở cho cả chuỗi.
2. Chưa có ánh xạ được chứng minh giữa Task_ID đang chạy và từng bước UI.
   30 ID legacy không tồn tại trong bảng Task_ID hiện tại đã được cách ly
   trong `LEGACY_IMPORT_CONFLICTS.json`; chưa sửa runner ở milestone nghiên cứu.
3. 499 cạnh hiện có là thứ tự hiển thị UI. Chưa có bằng chứng server đủ để
   duyệt cạnh phụ thuộc giữa các chuỗi, gate AND/OR hoặc lựa chọn bỏ qua.
4. Chưa xác định điểm kết thúc chính tuyến thực tế tại Level 76. Mốc 7x
   trong ảnh JX2 PC không phải bằng chứng cho client Mobile 10384.
5. Chưa đọc được phần thưởng và điều kiện nhận từ bảng server. Cột trống
   trong client không có nghĩa không yêu cầu cấp, vật phẩm hay nhiệm vụ trước.

## Nhân vật Võ Đang đang quan sát

Snapshot chỉ đọc ghi Level 19, map 350, nhiệm vụ 741, 756 và 1714.
Nhiệm vụ 1714 thuộc nhóm hằng ngày. Chưa thực hiện gameplay trong milestone này.
Hệ phái Tục Gia là phạm vi người vận hành chọn; probe chưa xuất danh tính hệ.

- Task 741: nội dung yêu cầu 20 Lưu Manh và 10 Thiêu tửu. Cần đọc riêng
  KillerCondition và tồn kho, xác minh tiến độ trước/sau, rồi đóng binding mục
  tiêu Kind==0, dwID và vùng xuất hiện đúng nhiệm vụ. Các điểm xuất hiện tĩnh
  là ứng viên, chưa phải quyền đi/đánh.
- Task 756: đến Lý Phong Thu, thuộc nhóm kỹ năng sống. Chưa chứng minh nó là
  tiền đề AND bắt buộc của chính tuyến. Không tự ưu tiên nó hơn nhiệm vụ 741.
- Task 600 có nội dung mang 3 bức thư cho Dã Tẩu. Chưa chứng minh đường chuyển
  từ bước đó tới ba nhánh đầu, hoặc thứ tự gia nhập hệ phái và giao thư.

## Giang Tân và Phong Đô

- Chưa xác minh predicate mở map, KTask và giá trị liên quan.
- Task 761 và UI1000016 bước 3 yêu cầu 10 Phá Ma Chú để giao cho Trương Đình.
  Không suy rằng Sư Môn Hủ Thi tiêu thụ 10 Phá Ma Chú khi chiến đấu.
- UI1000173 nói tới Tỏa Yêu Chung và oan hồn Hủ Thi/Hành Thi. Đây là nhóm
  mục tiêu khác, chưa gộp vào vai trò của Phá Ma Chú.
- Giá, Item ID, stock NPC và biên nhận mua chưa được xác minh runtime.
- Tập Nguyên/Tạp Nguyên, Vương Cấn/Vương Cẩn và dòng Chiết Xung Bút bị lỗi
  mã hóa được giữ trong `SOURCE_CONFLICTS.json`. Không áp alias gần đúng.
- Cẩm nang Phong Đô ghi chương kế tiếp tạm chưa mở. Điều này không chứng minh
  chính tuyến toàn game kết thúc ở đây hoặc ở Level 76.

## Di chuyển

Xa Phu 3 bạc là đầu mối cần đo theo từng tuyến. Chưa xác minh số tiền trừ,
loại tiền được chấp nhận hoặc quyền thay bạc bằng vàng. Tọa độ map/MPS trong
resource không chứng minh có thể tiếp cận NPC, vào hang hay đi qua cổng.
Chưa đo benchmark CPU/RAM, click hoặc thời gian của chính tuyến trong lần này.

## Nguồn chưa đầy đủ

Đã đọc nội dung chính thức Phong Đô và Công Tôn Thư; đường dẫn dự kiến Phượng
Tường chuyển về trang chủ. Dữ liệu chi tiết PC Trung Quốc/Đài Loan chưa thu
được. Nguồn Immortal khác phiên bản và gặp lỗi chứng chỉ khi truy xuất;
không bỏ qua kiểm tra TLS. Ảnh nhắc video không có URL video ổn định.

Resource settings giải mã được 390/391 record; một record codec 0x10 chưa
được giải. Các bảng nhiệm vụ được sử dụng đã giải thành công, nhưng chưa thể
tuyên bố đã kiểm tra toàn bộ nội dung của mọi archive.

Danh sách từng Quest ID thiếu cấp mở có trong
`QUEST_LEVEL_INDEX.json.unknown_level_task_keys`; danh sách từng bước và nhóm
chưa có tiền đề có trong `QUEST_STEPS.json`, `QUEST_BRANCHES.json`.
