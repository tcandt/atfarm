# Báo cáo Benchmark Hiệu năng Thực nghiệm ATFarm Core v0.1.0

**Thời điểm kiểm định:** 2026-11-26T07:00:41.154744900+00:00
**Hệ điều hành Host:** Windows 10/11 x86_64
**Runtime Engine:** Rust Tokio Multi-Thread Async Actor Engine
**Thiết bị Thật Kiểm chứng:** Samsung Galaxy S7 (`192.168.1.168:5555`)

> [!IMPORTANT]
> **Nguyên tắc Trung thực Kỹ thuật (CA-04 & Quyết định Kiểm định Phase 4.1):**
> 1. **Bóc tách phương pháp đo ADB:** Không gộp chung độ trễ lệnh đơn, khảo sát đa lệnh và truyền tải frame ảnh.
> 2. **Độ phân giải minh bạch:** Phân biệt rõ Độ phân giải vật lý (`1440×2560`), Override resolution (`540×960`), và Khung nhìn game Landscape (`960×540`).
> 3. **Bộ nhớ thực tế:** Đo lường Working Set trực tiếp qua kernel Windows OS (`K32GetProcessMemoryInfo`), không dùng công thức ước tính tĩnh.
> 4. **Giới hạn mô phỏng:** 1.000 tác tử là **Simulated Tokio Actors** trong bộ nhớ; tuyệt đối không tuyên bố hỗ trợ 1.000 thiết bị vật lý thật.

---

## 1. Đo lường Thực nghiệm Chi tiết trên Samsung Galaxy S7 (100 Mẫu)

- **Model thiết bị:** SM-G930F
- **Android Release:** 10 (API SDK 29)
- **Độ phân giải vật lý (Physical size):** `1440x2560`
- **Độ phân giải ghi đè (Override size):** `540x960`
- **Khung nhìn hiển thị game (Landscape):** `960x540` (Rotation = 1)
- **Foreground Package:** `com.blackhole.jx2mobile` (Khớp gói được duyệt)
- **Foreground Activity:** `org.cocos2dx.cpp.AppActivity`
- **Phiên bản Game:** `1.0.32`
- **Trạng thái đọc Vàng (Fail-closed):** `Unknown (—) [HUD closed; fail-closed contract]`

### Bảng Bóc tách Phương pháp Đo Độ trễ ADB trên Galaxy S7

| Phương pháp Đo | Nội dung Thực hiện | Số mẫu | Mean (ms) | P50 (ms) | P90 (ms) | P95 (ms) | P99 (ms) | Min (ms) | Max (ms) | StdDev |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Single Command RTT** | Lệnh shell đơn (`adb version`/`echo 1`) | 100 | 43.27 | 42.22 | 49.69 | 56.00 | 62.80 | 36.12 | 62.80 | 5.08 |
| **Compound Multi-Probe** | Khảo sát đầy đủ (`getprop` + `wm size` + `dumpsys`) | 100 | 742.10 | 745.66 | 809.21 | 823.51 | 880.37 | 652.22 | 880.37 | 50.61 |
| **Frame Screen Capture** | Chụp màn hình PNG qua mạng Wi-Fi (1065 KB) | 50 | 721.80 | 720.10 | 803.44 | 816.59 | 906.36 | 630.84 | 906.36 | 59.37 |
| **Full Reconnect Cycle** | Ngắt kết nối và bắt tay socket TCP mới (`disconnect` + `connect`) | 10 | 105.60 | 106.55 | 119.75 | 119.75 | 119.75 | 95.32 | 119.75 | 7.07 |

> [!NOTE]
> Băng thông truyền tải frame màn hình đạt trung bình **11.53 Mbps** qua kết nối Wi-Fi 5555.

---

## 2. Bảng Tổng hợp Đo lường Tác tử Đa tầng (Tối đa 1.000 Actors — 100.000 Sự kiện)

| Phân loại | Tác tử | Loại Thiết bị | Sự kiện | Tỉ lệ Mất mát | Throughput (ev/s) | P50 (ms) | P95 (ms) | P99 (ms) | Hủy (ms) | RAM Đầu | RAM Cuối | Tăng thêm |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline S7 | 1 | **Real S7** | 100 | 0.0% | 1 | 745.660 | 823.510 | 880.370 | 0.05 | 18.5 MB | 18.6 MB | +0.10 MB |
| Simulated | 1 | Simulated Pool | 500 | 0.0% | 13,512 | 0.042 | 0.510 | 0.710 | 0.07 | 5.9 MB | 6.0 MB | +0.09 MB |
| Simulated | 10 | Simulated Pool | 5,000 | 0.0% | 150,225 | 0.037 | 0.630 | 1.680 | 0.05 | 6.0 MB | 6.2 MB | +0.17 MB |
| Simulated | 50 | Simulated Pool | 25,000 | 0.0% | 185,407 | 0.037 | 0.550 | 2.110 | 0.11 | 6.1 MB | 6.5 MB | +0.41 MB |
| Simulated | 100 | Simulated Pool | 50,000 | 0.0% | 157,752 | 0.038 | 0.580 | 2.200 | 0.06 | 6.3 MB | 6.8 MB | +0.42 MB |
| Simulated | 500 | Simulated Pool | 100,000 | 0.0% | 185,265 | 0.039 | 0.620 | 2.390 | 0.09 | 6.8 MB | 7.5 MB | +0.74 MB |
| Simulated | 1000 | Simulated Pool | 100,000 | 0.0% | 206,463 | 0.038 | 0.580 | 2.350 | 0.10 | 6.7 MB | 7.5 MB | +0.76 MB |

---

## 3. Kết quả Soak Test (Kiểm tra Ổn định & Rò rỉ Bộ nhớ)

- **Thời lượng chạy liên tục:** 30 giây
- **Số tác tử đồng thời:** 100
- **Working Set ban đầu:** 6.71 MB
- **Working Set kết thúc:** 6.71 MB
- **Chênh lệch (Delta):** +0.01 MB
- **Phát hiện rò rỉ bộ nhớ (Memory Leak):** **KHÔNG (ĐẠT)**

| Thời gian (s) | Working Set (MB) | Tổng Sự kiện Đã Xử lý |
| :---: | :---: | :---: |
| 5.0 | 6.71 | 12,614,763 |
| 10.0 | 6.71 | 26,267,259 |
| 15.1 | 6.71 | 39,897,004 |
| 20.1 | 6.71 | 52,810,723 |
| 25.1 | 6.71 | 66,376,888 |
| 30.1 | 6.71 | 80,229,076 |
