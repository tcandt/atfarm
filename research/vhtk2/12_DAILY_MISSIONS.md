# 12 — Daily Missions: Recurring Tasks & Release Scope

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Khảo sát toàn bộ danh mục nhiệm vụ định kỳ hàng ngày, cơ chế làm mới (reset) và phạm vi phân bổ giai đoạn phát hành (Release Scope).  
> **Phân loại kết quả:** `[STATIC_ONLY]` (Xác lập theo bảng danh mục `missions/vhtk2/registry.json`).

---

## 1. Danh mục Nhiệm vụ Định kỳ Hàng ngày (Daily Mission Matrix)

Trò chơi Võ Hiệp Truyền Kỳ II Mobile sở hữu chuỗi hoạt động định kỳ phong phú nhằm duy trì hoạt động của người chơi:

| STT | Tên nhiệm vụ | Cấp độ yêu cầu | Số lượt / ngày | Cơ chế Reset | Phạm vi ATFarm | Mức độ ưu tiên |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: |
| 1 | **Chuỗi Nhiệm Vụ Dã Tẩu** | Level $\ge 10$ | 10 - 40 lượt/ngày | 00:00 hàng ngày | **MVP (Released)** | Ưu tiên 1 |
| 2 | **Nhiệm Vụ Sư Môn** | Level $\ge 10$ | 10 lượt/ngày | 00:00 hàng ngày | LATER (Unsupported) | Ưu tiên 3 |
| 3 | **Trồng Hạt Giống** | Level $\ge 15$ | 8 lượt/ngày | 00:00 hàng ngày | LATER (Unsupported) | Ưu tiên 5 |
| 4 | **Trồng Cây Bát Nhã nhỏ** | Level $\ge 20$ | 5 lượt/ngày | 00:00 hàng ngày | LATER (Unsupported) | Ưu tiên 6 |
| 5 | **Bát Nhã Chứng Thư** | Level $\ge 25$ | 3 lượt/ngày | 00:00 hàng ngày | LATER (Unsupported) | Ưu tiên 7 |
| 6 | **Cây Bát Nhã lớn** | Level $\ge 30$ | 1 lượt/ngày | 00:00 hàng ngày | LATER (Unsupported) | Ưu tiên 8 |
| 7 | **Yến Tiệc Thỏ Nướng** | Level $\ge 10$ | Theo khung giờ | 12:00 & 18:00 | LATER (Unsupported) | Ưu tiên 11 |
| 8 | **Thiên Môn Trận** | Level $\ge 40$ | 2 lượt/ngày | Theo khung giờ | LATER (Unsupported) | Ưu tiên 4 |

---

## 2. Quy tắc Phân kỳ Phát hành của ATFarm (Release Boundaries)

Căn cứ vào `missions/vhtk2/registry.json` và quy chuẩn thiết kế an toàn:

### 2.1 Giai đoạn MVP (Hiện tại)
Chỉ tập trung vào 2 nhiệm vụ cốt lõi:
1. `tutorial` (`[NV] Tân Thủ`): Đưa nhân vật từ Cấp 1 lên Cấp 10.
2. `da_tau` (`[NV] Dã Tẩu`): Tự động thực hiện các vòng nhiệm vụ Dã Tẩu cơ bản (tìm vật phẩm cửa hàng, mua dược phẩm, giao thư).

### 2.2 Giai đoạn LATER (Sau khi nghiệm thu MVP)
Các nhiệm vụ Sư môn, Hạt giống, Bát Nhã, Thỏ nướng sẽ được kích hoạt tuần tự sau khi đã kiểm chứng độ ổn định và xây dựng đủ bộ dữ liệu tọa độ bãi quái.

### 2.3 Các chức năng BỊ CẤM / NGOÀI PHẠM VI (`OUT_OF_MVP_SENSITIVE`)
- `trade_send` (`[TĐ] Giao Dịch - Gửi`): Cấm tự động trong MVP.
- `trade_receive` (`[TĐ] Giao Dịch - Nhận`): Cấm tự động trong MVP.
- **Lý do:** Giao dịch tài sản ảo giữa các tài khoản tiềm ẩn rủi ro vi phạm điều khoản dịch vụ và nguy cơ thất thoát vàng nếu xảy ra lỗi logic. Toàn bộ hành vi giao dịch trong giai đoạn này phải do người vận hành tự tay thực hiện.
