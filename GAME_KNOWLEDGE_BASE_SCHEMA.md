# ATFarm Game Knowledge Base Schema Specification (v1.0)

> **Dự án:** ATFarm — Blueprint v1.1  
> **Tuân thủ quy chuẩn:** AGENTS.md (Single Source of Truth, Fail-Closed & Trung thực dữ liệu).  
> **Phạm vi:** Định nghĩa chuẩn cấu trúc dữ liệu cho toàn bộ danh mục tri thức game (NPC, Quest, Map, Item, Skill, UI).

---

## 1. Nguyên tắc Cốt lõi (Core Invariants)

1. **Phân định rõ Ranh giới ID (Disambiguation of IDs):**
   - `atfarm_id`: Định danh nội bộ của ATFarm (chuỗi ký tự chuẩn hóa `snake_case`), duy nhất trong từng danh mục.
   - `game_id`: Mã định danh số nguyên hoặc ID gốc của engine Kingsoft/Cocos.
   - **Bắt buộc:** `game_id` **phải là `null`** nếu chưa được chứng thực qua packet/giao thức mạng hoặc API hợp lệ. **Tuyệt đối không tự sinh số nguyên giả định hoặc suy đoán.**
2. **Nguồn gốc Bằng chứng Bắt buộc (Provenance & Evidence Tracking):**
   - Mọi bản ghi tri thức bắt buộc phải có `source_artifact`, `source_version` và `evidence_reference`.
3. **Phân loại Trạng thái Xác thực (`verification_status`):**
   - `VERIFIED`: Đã chứng thực qua chữ ký mật mã, phản hồi máy chủ hoặc checksum nhị phân chính thức.
   - `OBSERVED`: Đã quan sát trực tiếp trên màn hình thiết bị Galaxy S7 (`960x540`) qua OCR / template matching.
   - `STATIC_ONLY`: Thu thập từ chuỗi văn bản hoặc biểu tượng trong Base APK (`libMyGame.so`, `data.zip`).
   - `BLOCKED`: Nằm trong gói tài nguyên mã hóa hoặc bị giới hạn bởi quyền truy cập / bảo vệ DRM.
   - `UNKNOWN`: Chưa xác minh được.

---

## 2. JSON Schema Chuẩn cho các Danh mục

### 2.1 Cấu trúc Cơ sở (Base Record Schema)

```json
{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "type": "object",
  "required": [
    "atfarm_id",
    "name",
    "source_artifact",
    "source_version",
    "evidence_reference",
    "verification_status",
    "last_verified_timestamp"
  ],
  "properties": {
    "atfarm_id": { "type": "string", "pattern": "^[a-z0-9_]+$" },
    "game_id": { "type": ["integer", "string", "null"] },
    "name": { "type": "string" },
    "category": { "type": "string" },
    "source_artifact": { "type": "string" },
    "source_version": { "type": "string" },
    "evidence_reference": { "type": "string" },
    "verification_status": { 
      "type": "string",
      "enum": ["VERIFIED", "OBSERVED", "STATIC_ONLY", "BLOCKED", "UNKNOWN"]
    },
    "last_verified_timestamp": { "type": "string", "format": "date-time" },
    "properties": { "type": "object" }
  }
}
```

---

## 3. Quy chuẩn Chi tiết theo Danh mục

### 3.1 NPC Catalog (`NPC_CATALOG.json`)
- `atfarm_id`: Định danh `npc_<ten_khong_dau>` (ví dụ: `npc_da_tau`, `npc_hoang_dai_than`).
- `game_id`: `null` (do không can thiệp bộ nhớ hoặc giải mã `update_s.pak`).
- `name`: Tên NPC hiển thị trên UI bản đồ / hộp thoại.
- `map_atfarm_id`: ID bản đồ thường trực (ví dụ: `map_chengdu`).
- `estimated_coordinates`: Tọa độ tile ước tính `(X, Y)`.
- `observed_options`: Danh sách các nút lựa chọn hội thoại ghi nhận được.
- `interaction_type`: `quest_giver`, `shop_weapons`, `shop_potions`, `teleporter`, `storage`, `guide`.

### 3.2 Quest Catalog (`QUEST_CATALOG.json`)
- `atfarm_id`: Định danh `quest_<nhom>_<ten>` (ví dụ: `quest_tutorial_bai_kien_da_tau`, `quest_da_tau_daily`).
- `game_id`: `null` (chờ xác thực packet nếu có).
- `name`: Tên nhiệm vụ xuất hiện trên Quest Tracker.
- `quest_group`: `tutorial`, `da_tau`, `sect`, `daily`.
- `target_npc_atfarm_id`: NPC giao / nhận nhiệm vụ.
- `auto_navigation_keyword`: Cụm từ nhận diện trên HUD để kích hoạt tự tìm đường (ví dụ: `*Bái kiến Dã Tẩu`).
- `lifecycle_states`: `UNACCEPTED`, `ACCEPTED`, `IN_PROGRESS`, `COMPLETED_PENDING_REWARD`, `TERMINAL_FINISHED`.

### 3.3 Map Catalog (`MAP_CATALOG.json`)
- `atfarm_id`: Định danh `map_<ten>` (ví dụ: `map_chengdu`, `map_bien_kinh`, `map_tuong_duong`).
- `game_id`: `null` (hoặc số hiệu SubWorld nếu trích xuất được từ cấu hình).
- `name`: Tên bản đồ (tiếng Việt có dấu).
- `map_type`: `city`, `village`, `sect`, `training_field`, `dungeon`.
- `hud_coordinate_range`: Dải tọa độ tile quan sát được.
- `gateways`: Danh sách các cổng chuyển tiếp kết nối.
- `pak_package`: Gói dữ liệu chứa địa hình (mặc định: `maps_c.pak` - `BLOCKED`).

### 3.4 Item Catalog (`ITEM_CATALOG.json`)
- `atfarm_id`: Định danh `item_<ten>` (ví dụ: `item_hoi_huyet_dan`, `item_tho_dia_phu`).
- `game_id`: `null`.
- `name`: Tên vật phẩm.
- `item_type`: `consumable`, `equipment`, `quest_item`, `material`.
- `stackable`: `true` / `false` / `null`.
- `observed_shop`: Tên NPC thương nhân bày bán (ví dụ: `npc_chu_duoc_diem`).
- `durability_supported`: `true` đối với trang bị, `false` với tiêu hao phẩm.

---

## 4. Bảng Tra cứu ID Game vs ATFarm

| Thực thể | `atfarm_id` | `game_id` | Cơ sở bằng chứng | Ghi chú |
| :--- | :--- | :---: | :--- | :--- |
| Dã Tẩu | `npc_da_tau` | `null` | Galaxy S7 HUD Menu `Tìm NPC` | Không suy đoán ID số nguyên |
| Hoàng Đại Thần | `npc_hoang_dai_than` | `null` | Galaxy S7 HUD Menu `Tìm NPC` | NPC dẫn đường tân thủ |
| Xa phu | `npc_xa_phu` | `null` | Galaxy S7 HUD Menu `Tìm NPC` | Dịch chuyển bản đồ |
| Bái kiến Dã Tẩu | `quest_tutorial_bai_kien_da_tau` | `null` | Galaxy S7 Quest Tracker HUD | Bắt đầu bằng dấu `*` |
| Thành Đô | `map_chengdu` | `null` | Galaxy S7 MiniMap HUD `(204/221)` | Trung tâm tân thủ |
| Hồi Huyết Đơn | `item_hoi_huyet_dan` | `null` | Dược điếm Thành Đô | Dược phẩm hồi máu |
