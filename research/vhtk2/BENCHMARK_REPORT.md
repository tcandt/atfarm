# Báo cáo Benchmark Hiệu năng Thực nghiệm ATFarm Core v0.1.0

**Thời điểm kiểm định:** 2026-11-26T08:55:01.609337200+00:00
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
| **Single Command RTT** | Lệnh shell đơn (`adb version`/`echo 1`) | 100 | 38.35 | 36.26 | 47.32 | 55.33 | 81.55 | 33.02 | 81.55 | 7.01 |
| **Compound Multi-Probe** | Khảo sát đầy đủ (`getprop` + `wm size` + `dumpsys`) | 100 | 681.66 | 682.54 | 744.76 | 754.55 | 830.86 | 565.66 | 830.86 | 46.72 |
| **Frame Screen Capture** | Chụp màn hình PNG qua mạng Wi-Fi (1429 KB) | 50 | 879.98 | 892.31 | 934.93 | 947.64 | 990.36 | 751.85 | 990.36 | 49.42 |
| **Full Reconnect Cycle** | Ngắt kết nối và bắt tay socket TCP mới (`disconnect` + `connect`) | 10 | 89.28 | 88.47 | 101.51 | 101.51 | 101.51 | 81.03 | 101.51 | 6.53 |

> [!NOTE]
> Băng thông truyền tải frame màn hình đạt trung bình **12.69 Mbps** qua kết nối Wi-Fi 5555.

---

## 2. Bảng Tổng hợp Đo lường Tác tử Đa tầng (Tối đa 1.000 Actors — 100.000 Sự kiện)

| Phân loại | Tác tử | Loại Thiết bị | Sự kiện | Tỉ lệ Mất mát | Throughput (ev/s) | P50 (ms) | P95 (ms) | P99 (ms) | Hủy (ms) | RAM Đầu | RAM Cuối | Tăng thêm |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| Baseline S7 | 1 | **Real S7** | 100 | 0.0% | 1 | 682.540 | 754.550 | 830.860 | 0.05 | 18.5 MB | 18.6 MB | +0.10 MB |
| Simulated | 1 | Simulated Pool | 500 | 0.0% | 38,817 | 0.013 | 0.160 | 0.210 | 0.04 | 6.7 MB | 6.8 MB | +0.10 MB |
| Simulated | 10 | Simulated Pool | 5,000 | 0.0% | 243,109 | 0.025 | 0.310 | 0.660 | 0.04 | 6.8 MB | 6.9 MB | +0.08 MB |
| Simulated | 50 | Simulated Pool | 25,000 | 0.0% | 249,261 | 0.028 | 0.370 | 1.350 | 0.06 | 6.2 MB | 6.6 MB | +0.41 MB |
| Simulated | 100 | Simulated Pool | 50,000 | 0.0% | 197,930 | 0.033 | 0.490 | 1.980 | 0.09 | 6.4 MB | 6.9 MB | +0.49 MB |
| Simulated | 500 | Simulated Pool | 100,000 | 0.0% | 221,642 | 0.036 | 0.470 | 1.670 | 0.07 | 6.5 MB | 7.7 MB | +1.20 MB |
| Simulated | 1000 | Simulated Pool | 100,000 | 0.0% | 214,850 | 0.038 | 0.500 | 1.890 | 0.07 | 6.9 MB | 7.6 MB | +0.66 MB |

---

## 3. Kết quả Soak Test (Kiểm tra Ổn định & Rò rỉ Bộ nhớ)

- **Thời lượng chạy liên tục:** 60 giây
- **Số tác tử đồng thời:** 1000
- **Working Set ban đầu:** 6.80 MB | **Private Bytes:** 2.62 MB
- **Working Set kết thúc:** 6.83 MB | **Private Bytes:** 2.55 MB
- **Chênh lệch (Delta WS):** +0.04 MB | **Delta PB:** +0.00 MB
- **Độ trễ SQLite Store (WAL mode):** Ghi = 2.33 ms | Đọc = 0.02 ms
- **Phát hiện rò rỉ bộ nhớ (Memory Leak):** **KHÔNG (ĐẠT)**

| Thời gian (s) | Working Set (MB) | Private Bytes (MB) | Tổng Sự kiện Đã Xử lý |
| :---: | :---: | :---: | :---: |
| 5.0 | 7.14 | 2.96 | 17,576,588 |
| 10.0 | 7.14 | 2.96 | 35,628,663 |
| 15.0 | 7.14 | 2.96 | 53,492,713 |
| 20.1 | 7.14 | 2.96 | 71,533,480 |
| 25.1 | 7.14 | 2.96 | 89,539,984 |
| 30.1 | 7.14 | 2.96 | 107,714,622 |
| 35.1 | 7.14 | 2.96 | 125,998,098 |
| 40.1 | 7.14 | 2.96 | 144,099,833 |
| 45.1 | 7.14 | 2.96 | 162,431,685 |
| 50.1 | 7.14 | 2.96 | 180,843,259 |
| 55.1 | 7.14 | 2.96 | 199,077,867 |
| 60.1 | 7.14 | 2.96 | 216,616,559 |
