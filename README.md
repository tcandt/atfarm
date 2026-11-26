# ATFarm — Võ Hiệp Truyền Kỳ II Mobile (Compact V5)

**Phiên bản:** v0.1.0 (Master Blueprint v1.1 — Compact V5)  
**Kiến trúc:** Rust (Tokio + SQLite WAL + Tauri 2.x) + React/TypeScript Compact V5 + Python Vision Worker (Local IPC)

## Tổng quan
- **Compact V5 UI (660×720 DIP, min 520×580 DIP):**
  - Header Fluent 38 DIP một tầng, không sidebar, không dashboard nhiều cột.
  - Bảng thiết bị 1 dòng/thiết bị (`Checkbox | Thiết bị / ADB | Kết nối | Lv. | Vàng | Việc | ⋯`), vùng thiết bị và vùng nhiệm vụ ngăn cách bởi splitter kéo dọc, cuộn độc lập.
  - **Checkbox Auto Run duy nhất:** Không có nút Bắt đầu / Tạm dừng / Dừng. Tích checkbox thiết bị (`armed` theo phiên chạy) và checkbox nhiệm vụ (`enabledPreference` lưu bền vững) sẽ tự kích hoạt Preflight → Running khi đủ điều kiện; bỏ tích hủy tương ứng.
  - **Provenance cho Vàng & Level:** Hiển thị `—` (`Unknown`) khi chưa xác minh; số vàng truyền dạng chuỗi thập phân chuẩn (`canonical decimal string`), tính tổng chính xác không mất độ chính xác số nguyên, loại trừ giá trị cũ/offline khỏi Tổng vàng online.
  - **3 Tab:** `Điều khiển`, `Tiện ích`, `Thông tin`. Cấu hình nhiệm vụ mở trực tiếp trong thân tab (nút `⚙`, đóng bằng `×`).

## Cấu trúc thư mục
- `apps/desktop/` — Giao diện React + TypeScript Compact V5 và `src-tauri/` (Tauri 2.x host).
- `crates/contracts/` — Domain contracts, kiểu dữ liệu IPC, Observation, TaskManifest, TaskRun, EventEnvelope, Error schema.
- `crates/store/` — SQLite WAL persistence, transactional migrations, checkpoints, observations, gold history, evidence index.
- `crates/device-adb/` — ADB transport (`-s <serial>`), endpoint normalization, enumeration, bounded retry, identity revalidation, fake transport.
- `crates/capture/` — PNG screencap decoding, frame freshness, orientation metadata, backpressure queue, digest-addressed storage quota.
- `crates/vision-client/` — Rust client giao tiếp local IPC (stdin/stdout JSON-RPC có correlation ID) với Python vision worker.
- `crates/observations/` — Bộ phân tích Level, Gold (canonical decimal + BigInt/u128), EXP, HP, Character Identity, screen classification, expiration TTL.
- `crates/task-registry/` — Nạp và kiểm tra TaskManifest, config schema, sect/path catalog, revision hash integrity, topological dependencies.
- `crates/task-engine/` — State machine (`Idle -> Preflight -> Running -> Completed/Blocked/Paused/Stopping/Cancelled/Failed`), bounded retry, deadline, dual completion predicate (`Level >= 10` VÀ `Dã Tẩu completed`).
- `crates/runtime/` — Device supervisor, Run supervisor, Checkbox Auto Run normative contract (Section 08.2.1), per-device actor, global vision semaphore.
- `crates/diagnostics/` — Structured events, sensitive token redaction, sequence gap detection, retention cleanup, support bundle export.
- `workers/vision/` — Python vision/OCR worker dài hạn (RapidOCR + template/crop analysis).
- `missions/vhtk2/` — Registry và nhiệm vụ `tutorial` (`[NV] Tân Thủ` / Dã Tẩu).
- `research/` — Kết quả khảo sát APK tĩnh (`intake/`, `static/`, `reviewed/`) và capability probe của Galaxy S7 (`SM-G930F`).
- `schemas/`, `fixtures/`, `docs/`, `tools/` — JSON Schemas, deterministic test fixtures, ADR/Acceptance docs, công cụ kiểm tra môi trường và benchmark.
