# Đặc tả Giao diện Compact V5 (UI/UX Specification)

1. **Kích thước cửa sổ:** Mặc định `660×720` DIP, tối thiểu `520×580` DIP; tự động kẹp (clamp) vào vùng hiển thị của màn hình hiện tại (`ATF-01-01`, `ATF-01-02`).
2. **Fluent Header 1 tầng (`38` DIP):** Logo chữ `A` (`23×23` DIP), tên `ATFarm` (`14px` semibold), vạch ngăn `│`, tên game `Võ Hiệp Truyền Kỳ II Mobile` cùng một dòng, các nút điều khiển cửa sổ `─ □ ×` (`ATF-V5-01`).
3. **Bảng thiết bị 1 dòng (`28–30` DIP/dòng):**
   - Cột: `Checkbox | Thiết bị / ADB | Kết nối | Lv. | Vàng | Việc | ⋯` (`ATF-V5-02`).
   - Nhấp vào dòng chỉ chọn thiết bị để xem thông tin chi tiết (`focus`), không bật/tắt chạy (`ATF-V5-04`).
   - Cột `Vàng` căn phải (`96` DIP), dùng `BigInt` / `u128` định dạng `vi-VN`, hiển thị `—` khi `Unknown`, hiển thị mờ khi `Stale` (Offline hoặc quá TTL 30 giây) và loại khỏi `Tổng vàng online` (`ATF-V5-05`..`ATF-V5-09`).
4. **Splitter kéo dọc:** Ngăn cách vùng Thiết bị (mặc định `220` DIP, giới hạn `120..360` DIP) và vùng Nhiệm vụ; hai vùng cuộn độc lập (`ATF-V5-03`).
5. **Không có nút Start/Pause/Stop:** Chỉ tích checkbox Thiết bị + Nhiệm vụ để kích hoạt Auto Run (`ATF-V5-11`, `ATF-V5-12`).
