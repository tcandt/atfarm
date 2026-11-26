# AGENTS.md — Quy tắc kỹ thuật bắt buộc cho ATFarm

1. **Nguồn trạng thái duy nhất (Single Source of Truth):**
   - Toàn bộ business logic, trạng thái thiết bị (`DeviceStatus`), trạng thái phiên chạy (`RunStatus`), kiểm tra quyền (`allowlist`) và tổng vàng (`online gold aggregate`) thuộc về Rust service.
   - UI React/TypeScript chỉ phản ánh snapshot/events từ Rust và gửi intent (`device_enable_set`, `task_enable_set`, `task_order_set`, `task_config_save`).
2. **Checkbox Auto Run Contract (Section 08.2.1):**
   - `armed` chỉ tồn tại trong bộ nhớ của process hiện tại; khi khởi động hoặc sau crash luôn là `false`.
   - Không có nút Start/Pause/Stop công khai trên UI hay IPC.
   - Chỉ khi `device.armed == true` VÀ `task.enabled == true` VÀ `task.availability == "released"` VÀ thiết bị trong allowlist (`192.168.1.168:5555`), online, đúng generation, đúng foreground (`com.blackhole.jx2mobile`) thì hệ thống mới chuyển sang `Preflight -> Running`.
3. **Fail-Closed & Trung thực dữ liệu:**
   - Khi chưa đọc được Level/Vàng/HP/EXP hoặc ảnh quá hạn TTL (30 giây) / khác generation, bắt buộc trả về `Unknown` (hiển thị `—`), tuyệt đối không hiển thị `0` giả hoặc tự đánh dấu PASS.
   - Không đính kèm APK, tài nguyên game, khóa bí mật hoặc dữ liệu cá nhân vào Git.
   - Không can thiệp bộ nhớ, không hook/patch APK, không giải/vượt CAPTCHA (`assets/captcha.html`). Nếu gặp hộp thoại không nhận diện được hoặc yêu cầu xác nhận người dùng, chuyển ngay sang `Blocked` và chờ người vận hành.
