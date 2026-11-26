# Game State Provider Contract Specification v1.1

> **Dự án:** ATFarm — Blueprint v1.1  
> **Tuân thủ quy chuẩn:** AGENTS.md (Single Source of Truth, Fail-Closed, Không can thiệp bộ nhớ).  
> **Mục tiêu:** Định nghĩa hợp đồng cung cấp trạng thái game độc lập hoàn toàn với phương pháp thu thập dữ liệu, hỗ trợ chi tiết hóa ở cấp độ từng trường (field-level granularity), phân bổ TTL độc lập cho từng trường và hỗ trợ Mock Provider phục vụ benchmark quy mô lớn.

---

## 1. Nguyên tắc Thiết kế Cốt lõi (Contract v1.1 Invariants)

1. **Độc lập khỏi Phương pháp Thu thập (Acquisition Agnostic):**
   - Game State Provider là giao diện trừu tượng (`trait GameStateProvider`).
   - Nguồn dữ liệu có thể đến từ:
     - `Screen`: Quan sát thị giác (RapidOCR / Template Matching / Color Histogram).
     - `Accessibility`: Accessibility service nếu được cấp quyền.
     - `AuthorizedApi`: API/SDK chính thức nếu được nhà phát hành cung cấp.
     - `Telemetry`: Log luồng sự kiện được phép.
     - `Mock`: Mock provider phục vụ kiểm thử đơn vị, kiểm thử tích hợp và benchmark đa tác tử.
2. **Chi tiết hóa ở Cấp độ Từng Trường (Field-Level Granularity):**
   - **Không sử dụng một TTL chung** để làm mới hay đánh dấu hết hạn toàn bộ snapshot.
   - Mỗi trường dữ liệu là một thực thể độc lập có metadata riêng:
     - `value`: Giá trị quan sát (`Option<T>`).
     - `source`: Nguồn gốc quan sát (`ObservationSource`).
     - `observed_at`: Thời điểm quan sát thực tế (ISO-8601 UTC).
     - `confidence`: Điểm tin cậy quan sát (`0.0 .. 1.0`).
     - `ttl_seconds`: Thời gian sống độc lập cho trường đó.
     - `validity`: Trạng thái hiệu lực (`Valid`, `Expired`, `Unknown`, `Suspect`).
     - `generation`: Thế hệ phiên làm việc của thiết bị.
     - `evidence_id`: Định danh bằng chứng lưu trữ trong store.
3. **Phân bổ TTL Độc lập Từng Trường:**
   - Các trường biến thiên nhanh (HP, Mana): TTL ngắn (**5 giây**).
   - Các trường biến thiên trung bình (EXP, Gold, Silver, Active Quest): TTL trung bình (**30 giây**).
   - Các trường biến thiên chậm (Bản đồ): TTL **60 giây**.
   - Các trường bán tĩnh (Level, Max HP, Max Mana, Inventory): TTL dài (**120 - 300 giây**).
   - Các trường tĩnh (Character Name): TTL **3600 giây**.
4. **An toàn & Phòng vệ (Safety Invariants):**
   - Tuyệt đối không can thiệp bộ nhớ tiến trình (`ptrace`, `PEB`, memory dumping).
   - Tuyệt đối không giải mã / vượt CAPTCHA (`assets/captcha.html`). Khi phát hiện, lập tức trả về `FieldValidity::Suspect` và chuyển trạng thái thiết bị sang `Blocked`.

---

## 2. Đặc tả Cấu trúc Dữ liệu Rust

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldValidity {
    Valid,
    Expired,
    Unknown,
    Suspect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateField<T> {
    pub value: Option<T>,
    pub source: ObservationSource,
    pub observed_at: String,
    pub confidence: Option<f64>,
    pub ttl_seconds: u64,
    pub validity: FieldValidity,
    pub generation: u64,
    pub evidence_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InventorySummary {
    pub modal_open: bool,
    pub used_slots: Option<u32>,
    pub free_slots: Option<u32>,
    pub is_full: Option<bool>,
    pub equipped_gear_count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStateSnapshotV1_1 {
    pub device_id: String,
    pub generation: u64,
    pub level: StateField<u32>,
    pub exp: StateField<String>,
    pub gold: StateField<String>,
    pub silver: StateField<String>,
    pub hp: StateField<u32>,
    pub max_hp: StateField<u32>,
    pub mana: StateField<u32>,
    pub max_mana: StateField<u32>,
    pub character_name: StateField<String>,
    pub map_name: StateField<String>,
    pub active_quest: StateField<String>,
    pub inventory_summary: StateField<InventorySummary>,
}
```

---

## 3. Bảng Cấu hình TTL & Ngưỡng Tin cậy Từng Trường

| Trường Dữ liệu | Kiểu Dữ liệu | TTL Mặc định | Ngưỡng Confidence Tối thiểu | Hành vi khi Quá hạn |
| :--- | :---: | :---: | :---: | :--- |
| `level` | `u32` | 300s | 0.90 | Đổi thành `Expired`, hiển thị `—` |
| `exp` | `String` | 30s | 0.85 | Đổi thành `Expired`, hiển thị `—` |
| `gold` | `String` | 30s | 0.85 | Đổi thành `Expired`, loại khỏi Online Gold Aggregate |
| `silver` | `String` | 30s | 0.85 | Đổi thành `Expired`, hiển thị `—` |
| `hp` | `u32` | 5s | 0.80 | Đổi thành `Expired`, tạm dừng hành vi chiến đấu |
| `max_hp` | `u32` | 300s | 0.90 | Đổi thành `Expired`, hiển thị `—` |
| `mana` | `u32` | 5s | 0.80 | Đổi thành `Expired`, tạm dừng dùng chiêu |
| `max_mana` | `u32` | 300s | 0.90 | Đổi thành `Expired`, hiển thị `—` |
| `character_name` | `String` | 3600s | 0.95 | Đổi thành `Expired`, hiển thị `—` |
| `map_name` | `String` | 60s | 0.90 | Đổi thành `Expired`, dừng tự động tìm đường |
| `active_quest` | `String` | 30s | 0.85 | Đổi thành `Expired`, dừng chuỗi nhiệm vụ |
| `inventory_summary` | `InventorySummary`| 120s | 0.85 | Đổi thành `Expired`, coi như túi đồ Unknown |

---

## 4. Giao diện Nhà cung cấp Trạng thái (`GameStateProvider` Trait)

```rust
pub trait GameStateProvider: Send + Sync {
    /// Truy vấn snapshot trạng thái hiện hành của thiết bị
    fn query_state(&self, device_id: &str, generation: u64) -> Result<GameStateSnapshotV1_1, ServiceError>;
    
    /// Cập nhật quan sát mới từ kênh telemetry/vision
    fn push_observation(&self, device_id: &str, field_name: &str, observation: StateField<serde_json::Value>) -> Result<(), ServiceError>;
}
```

### 4.1 Mock Provider (Testing & Benchmark)
`MockGameStateProvider` sinh trạng thái hợp lệ trong bộ nhớ với độ trễ $0.1\text{ ms}$, cho phép chạy benchmark mô phỏng 10, 50, 100, 500, và 1.000 tác tử thiết bị mà không tốn tài nguyên GPU/ADB.

### 4.2 Live Provider (Galaxy S7 Production)
`LiveGameStateProvider` tích hợp kênh chụp ảnh ADB (`adb exec-out screencap -p`), trích xuất ROI và gọi worker RapidOCR khi cần thiết, đảm bảo tần số OCR được khống chế ở mức an toàn ($1\text{ Hz}$ khi chuyển cảnh).
