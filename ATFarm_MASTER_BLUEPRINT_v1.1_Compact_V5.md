# ATFarm — MASTER BLUEPRINT v1.1 — Compact V5

**Ngày:** 26/11/2026 (UTC+7)  
**Trạng thái:** Đặc tả cập nhật theo các yêu cầu UI V3–V5 và Auto Run; chưa triển khai hoặc nghiệm thu hardware.
**Revision:** v1.1 thay thế v1.0; UI Compact V5. Không phải phiên bản executable.  
**Sản phẩm:** ATFarm.exe — Võ Hiệp Truyền Kỳ II Mobile.  
**Độc lập:** repo mới, dữ liệu mới, không phụ thuộc dự án cũ.  
**Mục tiêu:** một thiết bị thật, nhiệm vụ Tân thủ/Dã Tẩu và Level 10; mở rộng dần.  

## 00. Quy tắc đọc tài liệu
- MUST: bắt buộc; SHOULD: đề xuất; LATER: ngoài MVP; TBD: chưa khảo sát.
- Các thông số hiệu năng là ngưỡng đề xuất, không phải kết quả benchmark.
- Các test dưới đây là thiết kế test; tất cả mặc định NOT_RUN.
- Không coi tên nhiệm vụ trong ảnh là bằng chứng về hành vi nội bộ game.
- Không chấm PASS từ ảnh UI giả lập, fixture hoặc log tự tạo cho hardware gate.
- Mọi tương tác trên game thực tế phải thuộc phạm vi được chủ thể có quyền cho phép và phù hợp điều khoản game; nếu chưa rõ, chỉ quan sát và kiểm thử offline/sandbox.
- Không patch APK, bypass anti-cheat, đọc memory game trái phép, can thiệp packet, giả mạo tài nguyên, ghi dữ liệu nội bộ hay trích xuất bí mật.
- Không mở ADB ra Internet, không tự chấp nhận RSA, không tự bật debug trên thiết bị chưa được ủy quyền.

## 01. Nguồn và giới hạn khảo sát
### 01.1 Thông tin từ yêu cầu
- Thiết bị: Samsung Galaxy S7; endpoint được cung cấp: 192.168.1.168:5555.
- APK được nêu: vhtk2.v.1.0.32-release.apk.
- Game được người dùng báo đang mở; chưa xác nhận trực tiếp.
- Mục tiêu Tân thủ: vượt Dã Tẩu, tiến đến Level 10; tên bước và thứ tự chi tiết chưa biết.
- Mỗi nhiệm vụ có một nhánh độc lập; mặc định thực thi tuần tự trên một thiết bị.
- Giai đoạn sau dùng bất đồng bộ, không phải clone tool thành nhiều cửa sổ để chạy nhiều máy.
### 01.2 Hai ảnh tham chiếu
- IMG_6934.jpeg, 591×1260 pixel: danh sách thiết bị ở đầu, các tab Điều khiển/Tiện ích/Thông tin, danh sách checkbox + trạng thái + bánh răng, log cuối, footer.
- IMG_6935.jpeg, 596×1183 pixel: panel cấu hình nhiệm vụ Tân thủ thay danh sách, có nút X quay lại; các lựa chọn môn phái/hệ và các checkbox.
- Ảnh là raster có thể đã resize; kích thước cửa sổ logic không suy ra chính xác từ ảnh.
- Các trạng thái OFFLINE trong ảnh thuộc công cụ tham chiếu, không phải trạng thái ATFarm hay S7.
- Không tái sử dụng logo, thương hiệu, mã nguồn, license hoặc tài nguyên của tool tham chiếu.
### 01.3 Nguồn công cụ đã đọc qua GitHub
- https://github.com/ptn1411/skill/blob/main/README.md — blob 9d72b24b643fc0addf38665da45ec106281464df.
- https://github.com/ptn1411/skill/blob/main/android-apk-pentester/SKILL.md — blob 6fef9567f05af06f8483425dfe3bcad003bdca39.
- https://github.com/morluto/rea/blob/main/README.md — blob d6f1a30cb05a07fbfd1d923f44f7ca569e000b1b.
- https://github.com/morluto/rea/blob/main/docs/reference/supported-targets.md — đọc danh mục provider, điều kiện JADX/JDK, APK resources, ADB, native analysis.
- skill hỗ trợ inventory APK tĩnh; REA hỗ trợ phân tích Android với provider phù hợp. Không suy ra rằng hai công cụ đọc được vàng/level realtime của game.
- Chỉ sử dụng lane static/resource được phép. Không sử dụng các lane hook, intercept, giả lập thiết bị hoặc root để thay đổi cơ chế game.
### 01.4 Nguồn phiên bản (kiểm tra lại khi khóa toolchain)
- https://blog.rust-lang.org/ — phiên bản nêu trong v1.0, chưa tái xác minh ở revision này.
- https://www.typescriptlang.org/download/ — kiểm tra stable hiện hành khi khóa toolchain.
- https://www.python.org/downloads/ — phiên bản nêu trong v1.0, chưa tái xác minh ở revision này.
- https://v2.tauri.app/concept/architecture/ — Tauri 2.x, Rust host + webview.
- https://v2.tauri.app/develop/sidecar/ — phân phối worker tùy nền tảng.
- https://developer.android.com/tools/adb — ADB và wireless debugging.
- https://developer.android.com/tools/releases/platform-tools — Platform Tools release notes.
### 01.5 Blocker hiện tại
- Có các ảnh tham chiếu và Blueprint v1.0; chưa có APK gốc trong các tệp truy cập được.
- Không truy cập được thư mục dự án trên Windows, cửa sổ app đang mở hay LAN của S7 trong phiên này.
- Chưa biết Android API, ABI, resolution runtime, package name, trạng thái ADB hay điều khoản game.
- Chưa có video/traces tiến trình Dã Tẩu thực tế. Không đặt tên NPC, tọa độ, ID, reward, thứ tự bước giả.
- Không có bằng chứng xác nhận khả năng lấy thông tin game qua API chính thức. Mặc định dùng quan sát UI được phép.

## 02. Product definition
- Mở ATFarm thấy ngay bảng thiết bị một dòng/thiết bị, Level, vàng, nhiệm vụ và trạng thái; checkbox là cơ chế điều khiển Auto Run duy nhất.
- Không sidebar, không dashboard nhiều cột, không workflow editor kéo thả trong bản vận hành.
- 3 tab: Điều khiển, Tiện ích, Thông tin. Cài đặt qua gear/footer; cài đặt nhiệm vụ thay nội dung tab.
- Chỉ một cửa sổ chính; preview mở riêng theo yêu cầu, không chạy video liên tục mặc định.
- Mỗi task có manifest, config schema, state machine, selectors, fixtures, test và changelog riêng.
- UI không sở hữu business logic. Rust là nguồn trạng thái duy nhất; Python chỉ xử lý ảnh hoặc nghiên cứu offline.
- Khi chưa xác minh trạng thái thì hiển thị Unknown/Chưa đọc; không hiển thị 0 vàng hoặc level 0 giả.
- Chạy thật mặc định OFF khi mở ứng dụng; tích thiết bị và nhiệm vụ đủ điều kiện sẽ tự chạy, không có thao tác Start bổ sung. Phạm vi và quyền sử dụng là điều kiện onboarding, không phải xác nhận lặp lại mỗi lần tích.
- Giai đoạn đầu không cloud, không proxy, không multi-account, không store/plugin marketplace.

## 03. UI/UX compact specification
### 03.1 Kích thước và layout V5
- Windows logical pixels (DIP): mặc định 660×720, min đề xuất 520×580, tối đa theo work area; lưu kích thước/vị trí/splitter.
- Header 38 DIP; logo chữ A 23×23; tên ATFarm 14px semibold; tên game nằm ngang sau divider; phiên bản chuyển xuống footer.
- Không sidebar, không banner, không header hai tầng, gradient hoặc bóng đổ nặng.
- Header draggable vùng trống, double-click maximize/restore; minimize/maximize/close đúng semantics Windows; không kéo từ button.
- Font Segoe UI/system; text 13px, caption 11–12px, số tabular; padding 6–8px.
- Light: title #FFFFFF, canvas #F7F8FA, surface #FFFFFF, table header #EAEFF4, text #172033, border #DCE2EA, primary #2563EB, gold #946200.
- Dark: title #202630, canvas #151A22, surface #1B2029, table header #29313C, text #E8EDF5, gold #E8BB68; theme Light/Dark theo user hoặc system.
- Device toolbar 30 DIP; table header 28; device row 28–30 DIP; task row 28–32; tabs 34; status bar 28; logs mặc định 72–100 và có thể thu gọn.
- Vùng thiết bị mặc định khoảng 220 DIP gồm header bảng, hiển thị khoảng 6 dòng; splitter kéo dọc giữa vùng thiết bị và nhiệm vụ; mỗi vùng cuộn riêng.
- Resize rộng hơn ưu tiên cột thiết bị; không giãn hàng theo chiều cao. Khi hẹp, ellipsis tên/ADB, tooltip đầy đủ; giữ checkbox, Level, Vàng, trạng thái và menu.
- Hỗ trợ DPI 100/125/150/200%, keyboard focus rõ; icon status kèm text; không dùng màu là tín hiệu duy nhất.
- Checkbox vuông 14–16 DIP, hit area đủ dùng; focus row chỉ chọn đối tượng xem thông tin, không kích hoạt chạy.
- Không có nút Bắt đầu / Tạm dừng / Dừng, kể cả footer; bỏ tích thiết bị hoặc nhiệm vụ là hành vi hủy tương ứng.
### 03.2 Wireframe Điều khiển (minh họa, không phải runtime)
```text
┌──────────────────────────────────────────────────────────────────┐
│ [A] ATFarm │ Võ Hiệp Truyền Kỳ II Mobile                  ─ □ × │
├──────────────────────────────────────────────────────────────────┤
│ Thiết bị (1)                       Chưa kiểm tra: 1    ⌕ ↻ +    │
│ ☐  Thiết bị / ADB                 Kết nối    Lv.    Vàng    Việc │
│ ☐  Galaxy S7 192.168.1.168:5555    Chờ KT      —       —      Tắt ⋯│
│                                                                  │
│ 0/1 đã chọn                     Tổng vàng online: —              │
├─────────────────────── kéo giãn vùng ────────────────────────────┤
│     Điều khiển             Tiện ích              Thông tin       │
│ [Tìm nhiệm vụ...]                                1 đã chọn       │
│ ☐  Nhiệm vụ                          Trạng thái      Ưu tiên  ⚙  │
│ ☑  [NV] Tân thủ                      Chưa chạy           01   ⚙  │
│ ☐  [NV] Gift Code                    Chưa hỗ trợ         02   ⚙  │
│ ☐  [NV] Sư Môn                       Chưa hỗ trợ         03   ⚙  │
│ ...                                                              │
├──────────────────────────────────────────────────────────────────┤
│ Nhật ký hoạt động                                            ⌃  │
│ [System] Chưa xác minh ADB.                                       │
├──────────────────────────────────────────────────────────────────┤
│ Auto Run · 0 đã chọn                            v0.1.0   ◷  ⚙   │
└──────────────────────────────────────────────────────────────────┘
```
- Mỗi thiết bị đúng một dòng: checkbox | tên + endpoint | kết nối | Lv. | Vàng | hoạt động | menu ba chấm.
- Cột vàng 90–100 DIP, căn phải, số nguyên định dạng vi-VN; level căn giữa; không xuống dòng.
- Toolbar đếm Online/Offline/Chưa kiểm tra và trạng thái khác; số đếm cộng đúng tổng. Checkbox header chỉ áp dụng thiết bị đủ điều kiện được phép; mixed state khi chọn một phần.
- Vàng verified/current hiển thị màu vàng đồng; Unknown/uncertain hiển thị —; offline có giá trị verified trước đó thì hiển thị mờ với tooltip thời điểm và nhãn cũ.
- Tổng vàng Online chỉ cộng dữ liệu verified còn tươi từ đúng loại tiền, mỗi nhân vật một lần nếu định danh được; thiếu dữ liệu hiển thị coverage, không coi là 0; không có giá trị hợp lệ thì —.
- Sắp xếp Lv./Vàng asc/desc bằng header; Unknown cuối; không đổi ưu tiên task hay target khi sort.
- Menu thiết bị: xem màn hình, kết nối lại, đổi alias, cấu hình riêng, lịch sử, chụp ảnh, ngắt kết nối, xóa; action chưa hỗ trợ disable có lý do.
- Search lọc danh sách, không thay đổi checkbox hay phạm vi chạy; selection vẫn được giữ theo stable ID.
- Tab Điều khiển dùng danh sách task theo thứ tự ưu tiên, tìm kiếm, checkbox vuông, status, gear; kéo thả hoặc di chuyển bằng bàn phím.
- Gear thay nội dung tab bằng cấu hình; không mở thêm sidebar; dấu X trở về danh sách. Focus thiết bị quyết định dữ liệu trạng thái đang xem, không đổi tập thiết bị bật chạy.
- Về sau dùng virtual list cho số lượng lớn, kiểm thử fixture 1/10/50/100/200; không coi đó là khả năng hardware hiện tại.
### 03.3 Wireframe cấu hình Tân thủ
```text
┌──────────────────────────────────────────────────────────────────┐
│ [A] ATFarm │ Võ Hiệp Truyền Kỳ II Mobile                  ─ □ × │
│ ☐ Galaxy S7 192.168.1.168:5555     Chờ KT     —      —     Tắt ⋯  │
│ Điều khiển                 Tiện ích                  Thông tin   │
├──────────────────────────────────────────────────────────────────┤
│ ‹ Danh sách                   Cài đặt Tân thủ                 × │
│ Mục tiêu: Dã Tẩu + Lv.10 (chưa khảo sát)                          │
│ ☐ Tự gia nhập môn phái                                          │
│   Môn phái [Thiếu Lâm ▼]           Hệ [Tục Gia ▼]                │
│ ☐ Bỏ qua nhiệm vụ chuyển thư                                    │
│ ☐ Mua Thiếu Tử ở Minh Nguyệt–Võ Đang                             │
│ ☐ Mặc trang bị tân thủ                                          │
│ ☐ Nhận quà cấp 10                                               │
│ Cấu hình chưa xác minh                            [Hủy] [Lưu]   │
├──────────────────────────────────────────────────────────────────┤
│ Nhật ký · trạng thái runtime                                     │
│ Auto Run                                       v0.1.0    ◷ ⚙    │
└──────────────────────────────────────────────────────────────────┘
```
- Nhãn tùy chọn từ ảnh cần đối chiếu chính tả, hành vi trong game; không coi là capability đã có.
- Các tùy chọn chưa triển khai disable với lý do. Config đang chạy dùng immutable revision; sửa áp dụng run kế tiếp.
- Lưu không phải lệnh chạy; chỉ checkbox thiết bị + task đủ điều kiện mới tạo desired state. Khi đang chạy, không áp dụng config nhạy cảm ngay.
### 03.4 Tab Tiện ích
- Nhóm Tiện ích chung theo ảnh bổ sung: sửa trang bị dưới 10%; đợi hồi sinh 3 phút trước về thành; hồi HP/mana 85%; kỹ năng đánh thường; trạng thái PK Hòa Bình; ngồi thiền đến 85% khi mana dưới 10%.
- Các số trên là cấu hình minh họa từ ảnh, không phải hành vi đã xác minh; mặc định các tiện ích chưa release đều disabled; không tự động mua, bán, gửi/rút vàng hay giao dịch trong MVP.
- Các nhóm mở rộng: trang bị và HP/Mana, gửi vàng, thủ khố, bán đồ, Ngũ độc tà chú; cần khảo sát và duyệt quyền riêng.
- Tiện ích dùng chung actor của thiết bị, không chạy song song gây xung đột thao tác; trong MVP ưu tiên chẩn đoán read-only.
- Toolbar/menu thiết bị: thêm IP, kết nối lại, chụp ảnh theo yêu cầu, preview tùy chọn; OCR test, export log đã lọc, evidence, offline diagnostics.
- Giá trị phần trăm nguyên 0–100, thời gian không âm và có giới hạn; invalid không persist; cấu hình chưa hỗ trợ hiển thị lý do.
### 03.5 Tab Thông tin
- Hiện thông tin đúng thiết bị focus; model, Android API, ABI, resolution, package/version sau khi có evidence.
- Nhân vật/level/vàng/EXP/HP/mana/túi đồ chỉ khi có dữ liệu quan sát hợp lệ; hiển thị source, observedAt và quality.
- Chi tiết vàng: lịch sử quan sát, timestamp, nguồn, độ tin cậy; delta chỉ từ hai quan sát so sánh được, không suy diễn là thu nhập/chi tiêu nếu không có bằng chứng.
- Task hiện tại, run ID rút gọn, thời gian, lỗi gần nhất, runtime version; không hiển thị credential/token.
### 03.6 Danh mục ảnh tham chiếu và dự kiến
| Nhãn thấy trong ảnh | ID nội bộ đề xuất | Release |
|---|---|---|
| [NV] Tân Thủ | tutorial | MVP |
| [NV] Gift Code | gift_code | LATER |
| [NV] Sư Môn | sect | LATER |
| [NV] Thiên Môn Trận | thien_mon_tran | LATER |
| [HĐ] Hạt giống | seed | LATER |
| [HĐ] Cây Bát Nhã nhỏ | bat_nha_small | LATER |
| [HĐ] Bát Nhã Chứng Thư | bat_nha_certificate | LATER |
| [HĐ] Cây Bát Nhã lớn | bat_nha_large | LATER |
| [TĐ] Theo sau | follow | LATER |
| [NV] Nhiệm vụ phụ | side_quest | LATER |
| [HĐ] Yến Tiệc Thỏ Nướng | rabbit_banquet | LATER |
| [TĐ] Giao Dịch(Gửi) | trade_send | ngoài MVP; cần review quyền và rủi ro |
| [TĐ] Giao Dịch(Nhận) | trade_receive | ngoài MVP; cần review quyền và rủi ro |
| Nhặt túi Bát Nhã | bat_nha_bag | LATER |
- Không tự phát hành module chỉ vì nhãn có trong danh mục.
- Không tự động chi tiền, chuyển vật phẩm hoặc giao dịch trong MVP; các hành động nhạy cảm cần xác nhận riêng hoặc loại bỏ.

## 04. Architecture
```text
TypeScript React / Tauri window
        | typed invoke + events
Rust app service / domain contracts
        |                     |
Device supervisor         Run supervisor
        |                     |
ADB transport          Task registry / state machine
        |                     |
Galaxy S7              Observation facade
                              |
                    Capture / OCR / Vision adapter
                              |
                    Python worker (local IPC)
        |                     |
        +----- SQLite / evidence store -----+
```
- Rust stable + Tokio: timeout, cancellation, ownership, per-device serialization, bounded queues.
- TypeScript stable + React stable tương thích: typed UI; nếu compiler mới gây incompatibility thì ghi ADR và pin stable tương thích.
- Python stable ưu tiên khảo sát; nếu wheel chưa sẵn, pin phiên bản stable tương thích, ghi evidence và lock.
- Không chạy Python process mới cho mỗi ảnh; worker sống lâu, chỉ khởi động khi cần, giới hạn request.
- Tauri dùng local IPC; không mở HTTP port công khai; frontend không được chạy shell tùy ý.
- SQLite WAL trên local disk; single writer queue; migration transactional; lưu reference thay vì blob ảnh lớn.
- Mọi invocation mang correlation_id. Operation liên quan thiết bị mang device_id và generation.
- Frame mang frame_id, monotonic capture time, rotation, source size, session generation; không ghi thời gian giả.
- SDK/adb là dependency ngoài; phân phối theo điều kiện giấy phép hoặc hướng dẫn người dùng cài.
### 04.1 Repository đề xuất
```text
ATFarm/
  README.md
  AGENTS.md
  rust-toolchain.toml
  Cargo.toml
  Cargo.lock
  package.json
  pnpm-lock.yaml
  apps/desktop/src/{shell,devices,tasks,utilities,info,settings,logs}/
  apps/desktop/src-tauri/{src,capabilities}/
  crates/contracts/
  crates/device-adb/
  crates/capture/
  crates/vision-client/
  crates/observations/
  crates/task-engine/
  crates/task-registry/
  crates/runtime/
  crates/store/
  crates/diagnostics/
  workers/vision/{pyproject.toml,src,tests}/
  missions/vhtk2/tutorial/{manifest.json,config.schema.json,branches,selectors,fixtures,tests}/
  missions/vhtk2/registry.json
  research/{intake,static,reviewed}/
  schemas/
  fixtures/{mock-device,frames,events}/
  docs/{adr,research,acceptance,ux}/
  tools/{verify-env,package,benchmark}/
  artifacts/    # gitignored
```
- Không tạo monorepo frontend riêng cho từng nhiệm vụ. Mỗi module logic độc lập nhưng dùng chung runtime.
- Git branch đề xuất: main, feat/device-registry, feat/compact-shell, feat/tutorial, release/v0.1; không tự tạo repo từ đây.
- Hướng dependency: UI → app service → domain traits; transport/store implement traits; domain không import UI.
- Mỗi module public API có unit test và fake adapter; integration hardware opt-in.

## 05. Domain contracts (đề xuất, không phải mã game)
```ts
export type DeviceStatus = 'unknown'|'connecting'|'online'|'offline'|'unauthorized'|'error';
export type RunStatus = 'idle'|'preflight'|'running'|'pausing'|'paused'|'blocked'|'stopping'|'completed'|'failed'|'cancelled';
export interface DeviceRecord {
  // persisted preference and current process-scoped arm are distinct
  enabledPreference: boolean; armed: boolean; intentRevision: number;
  id: string; endpoint: string; label: string; status: DeviceStatus;
  generation: number; firstSeenAt: string; lastSeenAt?: string;
  capabilities?: { apiLevel?: number; width?: number; height?: number; rotation?: number };
}
export interface Observation<T> {
  value: T | null; quality: 'verified'|'uncertain'|'unknown'|'stale';
  source: 'screen'|'accessibility'|'authorized_api'|'manual';
  frameId?: string; observedAt: string; confidence?: number;
  reason?: string; evidenceIds: string[];
}
export interface CharacterSnapshot {
  level: Observation<number>; gold: Observation<string>;
  hp: Observation<number>; name: Observation<string>;
}
export interface TaskManifest {
  id: string; version: string; title: string; enabled: boolean;
  availability: 'draft'|'tested'|'released'|'unsupported';
  dependencies: string[]; configSchemaVersion: number;
}
export interface TaskRun {
  id: string; deviceId: string; generation: number;
  taskId: string; revision: string; status: RunStatus;
  branchId?: string; checkpointId?: string; errorCode?: string;
}
export interface EventEnvelope {
  schemaVersion: number; seq: number; type: string;
  correlationId: string; deviceId?: string; runId?: string;
  timestamp: string; payload: unknown;
}
```
- IPC đề xuất: device_list, device_add, device_connect, device_disconnect, task_list, task_config_get, task_config_save, device_enable_set, task_enable_set, task_order_set, runtime_snapshot, observation_history, observe_character, capture_snapshot, log_export, settings_get, settings_save.
- Error schema: code, user_message, retryable, correlation_id, details_redacted.
- UI query snapshot on start, subscribe event, reconcile sequence gaps by snapshot refresh.
- No arbitrary shell command, file traversal, remote script execution or direct SQLite from frontend.

## 06. Device enrollment and ADB baseline
- Chỉ endpoint S7 được phép điều khiển trong MVP. Lưu thiết bị khác do adb server báo nếu operator cho phép; không tự điều khiển.
- Tự phát hiện thiết bị có sẵn qua `adb devices -l`, kết nối lại endpoint đã lưu, và mDNS cho thiết bị hỗ trợ; không mặc định scan subnet.
- Nhận diện mọi ADB TCP cũ chưa từng connect không được bảo đảm; cần thêm IP thủ công hoặc discovery được cho phép.
- Không xem TCP port mở là online; phải xác nhận `device` state và identity.
- Lưu `first_seen_at`, `last_seen_at`, `last_endpoint`, `last_status`, `alias`, `identity_fingerprint` tối thiểu.
- Trước mọi action kiểm tra generation của session, device_id và foreground game.
- Không dùng `adb kill-server` để sửa lỗi một thiết bị; không tự chạy `adb tcpip` trên thiết bị ngoài phạm vi.
- Lệnh khảo sát chỉ chạy trên máy có kết nối LAN, với operator cho phép:
```powershell
adb version
adb connect 192.168.1.168:5555
adb devices -l
adb -s 192.168.1.168:5555 shell getprop ro.product.model
adb -s 192.168.1.168:5555 shell getprop ro.build.version.sdk
adb -s 192.168.1.168:5555 shell getprop ro.product.cpu.abilist
adb -s 192.168.1.168:5555 shell wm size
adb -s 192.168.1.168:5555 shell wm density
```
- Các lệnh chưa chạy tại đây. Lấy foreground bằng phương thức ADB phù hợp Android version, lọc output tránh ghi thông tin riêng tư.
- Galaxy S7 có nhiều firmware/biến thể; không giả định Android version hoặc hardware encoder.
- Baseline screenshot: `adb exec-out screencap -p` trên đúng thiết bị, xác minh PNG; đây là lane quan sát, không yêu cầu video tốc độ cao.
- Nếu cần preview, đánh giá scrcpy riêng và chỉ bật theo yêu cầu; không coi FPS preview là tốc độ task engine.

## 07. Research plan — APK và trạng thái nhân vật
### 07.1 Intake
- Operator cung cấp file gốc hợp pháp và phạm vi phân tích được phép; lưu read-only ngoài Git.
- Ghi tên, size, SHA-256, thời điểm, tool version, nguồn, scope approval, folder kết quả.
- Đối chiếu package/version bằng manifest; không suy đoán từ filename.
- Lập danh sách manifest, permission, ABI, resource paths, DEX/native inventory; nếu engine chưa rõ, giữ Unknown.
- Kiểm tra integrity; không mở file native như executable; sandbox/quota khi giải nén.
### 07.2 Vai trò hai skill
- ptn1411/skill: đọc policy, android-apk-pentester/SKILL.md, dùng phần inventory tĩnh nếu được phép.
- REA: đọc supported-targets, Android analysis/resource docs, kiểm tra JADX/JDK/Apktool; native static provider chỉ khi có nhu cầu hợp pháp và được ủy quyền.
- Không bắt buộc dùng cả hai cho cùng một file; kết quả phải có provenance và tool version.
- Không cài tool từ unverified mirror, không chạy setup/hook tự động hoặc lấy secret.
- Chỉ catalog tài nguyên được phép sử dụng. Không đưa mã nguồn decompiled hay copyrighted game assets vào ATFarm release.
- Metadata/resource strings có thể hỗ trợ hiểu UI, không chứng minh giá trị vàng, EXP, HP hoặc level live.
### 07.3 Nguồn dữ liệu runtime
| Field | Nguồn ưu tiên | Nếu không đọc được |
|---|---|---|
| Level | số trên HUD/trang nhân vật, OCR đã kiểm định | Unknown |
| Vàng | UI hiển thị đúng loại tiền, parser locale | Unknown |
| EXP | UI hiển thị rõ giá trị hoặc % | Unknown |
| HP | số/ thanh hiển thị, nếu thanh chỉ ghi estimate | Unknown |
| Nhiệm vụ | text quest log + chỉ dấu trạng thái | Unknown |
| Tên nhân vật | vùng UI được phép, có redaction khi export | Unknown |
- API chính thức được ủy quyền có thể bổ sung sau. Không truy cập memory, file private, API nội bộ hoặc giao thức bảo vệ để lấy realtime.
- Không suy ra quest completed từ level một mình; cần điều kiện quest completion được kiểm chứng.
- Không dùng dữ liệu tĩnh trong APK làm số dư hiện thời.
### 07.4 Evidence outputs đề xuất
- research/intake/artifact.json
- research/static/manifest-summary.json
- research/static/resource-inventory.json
- research/reviewed/observation-catalog.json
- research/reviewed/limitations.md
- Mỗi record: field, source_location, version, hash, confidence_basis, permitted_use, unknown_reason.

## 08. Nhiệm vụ Tân thủ/Dã Tẩu
- Parent task: tutorial; internal branches: tutorial.preflight, tutorial.observe, tutorial.da_tau, tutorial.verify_level, tutorial.finish.
- Đây là decomposition đề xuất; không phải task ID hoặc sequence thực tế của game.
- Phase khảo sát: operator chơi thủ công một lượt hợp lệ, ghi before/after screen, text quest, trạng thái, thời điểm, hành động, outcome.
- Không tự click theo tọa độ hoặc thiết kế bước gameplay khi chưa khảo sát. Chạy live chỉ trong phạm vi game cho phép; nếu không, sử dụng fixture hoặc test environment.
- Mỗi branch mới phải có bản ghi discovery và review trước khi enable.
- Branch Dã Tẩu gồm các bước TBD theo ledger; không suy đoán NPC/map/tên nhiệm vụ phụ.
- Completion gate: level >=10 được quan sát hợp lệ VÀ Dã Tẩu hoàn thành theo evidence được xác nhận; optional gift/equip không mặc nhiên bắt buộc.
- Nếu nhân vật đã level 10 khi bắt đầu thì không tự đánh dấu nhiệm vụ hoàn thành; đối chiếu quest state, nếu không rõ thì Blocked.
- Mọi bước có deadline, outcome, recovery policy, condition trước/sau, evidence source.
- Dừng khi UI không nhận diện, thiết bị mất kết nối, game không foreground, có yêu cầu người dùng xác nhận, hoặc task hết deadline.
- Nếu thao tác có thể thay đổi tài nguyên hoặc kết quả chưa rõ thì không tự retry; phải đối chiếu state hoặc yêu cầu operator.
### 08.1 Ledger template
| Step ID ATFarm | Quest text | Before frame | Human action | After frame | Expected | Outcome | Reviewer |
|---|---|---|---|---|---|---|---|
| TBD | TBD | TBD | TBD | TBD | TBD | NOT_OBSERVED | TBD |
- Một dòng cho mỗi transition đã quan sát; đính kèm checksum ảnh, Android version, game version, resolution, run/session id.
- Tách positive, negative và ambiguous fixture theo từng session; không chia ngẫu nhiên ảnh gần giống nhau vào cả train/test.
### 08.2 Run state machine
```text
Idle → Preflight → Running → Completed
          |           |  ├→ Blocked → Revalidate → Running
          |           |  ├→ Pausing → Paused → Revalidate → Running
          |           |  └→ Stopping → Cancelled
          └→ Blocked / Failed         Running → Failed
```
- Completed/Failed/Cancelled terminal; không mutate terminal run; resume tạo transition có log hoặc run mới tùy policy.
- Interruption nội bộ chờ boundary an toàn; bỏ tích checkbox hủy queued operations và không phát action mới. Nếu action đã in-flight, ghi outcome unknown cho đến khi reconcile.
- Checkpoint lưu branch revision, pre/post proof, operation intent, state snapshot, sequence; không ghi hoàn thành trước evidence.
- Crash recovery không phát lại action pending một cách mù quáng.
### 08.2.1 Checkbox Auto Run — normative runtime contract
- `armed` chỉ tồn tại trong process hiện tại, khởi động app luôn false; persisted checkbox preference của nhiệm vụ và thứ tự được phục hồi.
- Device checkbox là armed; task checkbox là enabled preference trong cấu hình. Tích theo thứ tự nào cũng được; khi cả hai đúng, preflight tự kích hoạt, không cần Start.
- Eligibility = armed + task enabled/released + approved device + online identity/generation + foreground/version phù hợp + scope hợp lệ + không có blocker.
- Một actor per device, tối đa một nhiệm vụ live; mỗi vòng reconcile lấy snapshot intent mới nhất, ưu tiên thứ tự từ trên xuống, bỏ qua completed theo chính sách recurrence đã xác nhận.
- Bỏ tích device: revoke dispatch lease ngay tại service, cancel queued requests, chờ và reconcile in-flight; không tiếp tục task khác.
- Bỏ tích task: revoke lease của task đang chạy, giữ checkpoint/evidence, sau khi reconcile xong chọn task hợp lệ kế tiếp nếu device vẫn armed.
- Offline trong cùng process: giữ desired intent, invalidate generation, chờ reconnect; tự revalidate rồi mới tiếp tục, không replay hành động có kết quả chưa rõ.
- Restart/crash/close: disarm tất cả, giữ config và checkpoint; phải tích lại device mới cho phép preflight. Không tự bật lại thiết bị do discovery/import/row focus.
- Task chưa release không thể được bật qua UI hay IPC; game chưa được phép hoặc chưa đủ bằng chứng thì BLOCKED, kể cả khi đã tích.
- Completion của nhiệm vụ một lần không loop vì checkbox còn tích; recurrence chưa xác định thì không chạy lặp tự động.
- Status Idle/Waiting/Preflight/Running/Blocked/Stopping/Completed/Failed/Cancelled do Rust events quyết định, không suy ra từ UI checkbox.
- Pausing/Paused là trạng thái nội bộ phục vụ interruption/reconciliation, không có nút điều khiển riêng; lỗi cần operator review trước khi rearm.
- IPC command set boolean, không toggle mù; yêu cầu expected_revision + request_id, trả accepted intent revision; reject stale writes, idempotent duplicate.
- Mọi dispatch kiểm tra token + generation + revision trước khi vào transport; không dùng UI state làm authorization.
- Ưu tiên cancellation cao hơn capture/OCR; chờ cleanup không block UI thread. Không khẳng định dừng được tác động đã gửi tới thiết bị.
### 08.3 Option schema đề xuất
```json
{
  "schemaVersion": 1,
  "taskId": "tutorial",
  "goalLevel": 10,
  "joinSect": { "enabled": false, "sect": null, "path": null },
  "skipFinalLetter": false,
  "buyItemAtLocation": false,
  "equipStarterGear": false,
  "claimLevel10Gift": false
}
```
- Các nhãn option tham chiếu ảnh; hành vi từng option chưa xác minh. Default false; options chưa release không thể enable live.
- Môn phái/hệ phụ thuộc game catalog đã review; không giả định danh sách từ hai option hiển thị trong ảnh.
- Chi tiêu/giao dịch không tự động trong MVP.
- Validation trên Rust service và UI, reject unknown enum/schema, cấu hình có revision.

## 09. Storage and resilience
- Tables đề xuất: devices, device_sessions, task_catalog, task_configs, task_preferences, runs, checkpoints, observations, events, evidence, settings, schema_migrations.
- devices: id PK, endpoint UNIQUE theo normalization, alias, identity, first_seen_at, last_seen_at.
- sessions: generation, connected_at, ended_at, capability JSON; unique device + generation.
- task_configs: device_id, task_id, revision, schema_version, config_json; unique compound key.
- task_preferences: device_id hoặc profile_id, task_id, enabled, priority, intent_revision; armed không persist như quyền chạy.
- gold observations: canonical decimal string, currency_kind, character_key, quality, observed_at, generation, frame/evidence references; chỉ lưu số nguyên nếu format game đã xác nhận.
- runs: id, device_id, generation, task_id, task_revision, config_revision, state, start/end, failure_code.
- checkpoints: run_id, sequence, branch_id, revision, evidence references, pending_intent; unique run + sequence.
- observations: device/session/frame/field/value/type/source/quality/time; unknown represented as NULL, not numeric zero.
- events: append-only ordered per run; id, seq, time, code, safe payload.
- evidence: digest, mime, relative path, bytes, captured_at, retention_class.
- settings: key/version/value; no secrets in plain SQLite.
- All foreign keys on, WAL local; migration backup before irreversible changes; reject unknown newer DB.
- Default retention đề xuất: 7 ngày ảnh failure, 30 ngày log; user có thể xóa evidence; giữ summary không chứa dữ liệu riêng tư.
- Storage quota đề xuất 500 MB ảnh; stop capture when budget unavailable, do not corrupt DB.

## 10. Release gates / roadmap
| Gate | Scope | Mandatory evidence |
|---|---|---|
| G0 | scope + environment + research intake | versions, scope approval, APK hash if available, capability probe |
| G1 | compact UI + device registry | screenshots at DPI, restart persistence, correct target, ADB real probe |
| G2 | screen/observation | real fixtures, OCR quality report, unknown handling, no game modification |
| G3 | tutorial research | ledger verified, branch map, game/version check, authorization |
| G4 | tutorial runner | real authorized end-to-end Level 10 + Dã Tẩu proof; interruption tests |
| G5 | packaging | clean Windows install, no secrets, hashes, license notices, uninstall |
| G6 | later scale | fake transport concurrency and approved multi-device tests; not MVP |
- Do not mark any gate passed in this blueprint.
- G4 requires actual device and permitted account/environment; blocked otherwise, offline tests separately report PASS if executed.
- Metrics proposed: UI input response p95 <100 ms on baseline PC; online/offline status update <=5 s after detectable loss; no unbounded retry.
- Screenshot p95 target <=1 s on S7 LAN is provisional; measure 100 captures and report actual, not promise.
- OCR latency p95 target <=500 ms for cropped text on baseline PC, measure independently; do not conflate with screenshot transfer.
- Level reading acceptance proposal: >=99% exact on >=100 independent labeled readable samples; ambiguous fields unknown; report coverage and errors separately.
- Zero wrong-device actions in mock and authorized integration suite; log actual number of test operations.
- Stop dispatch acceptance: no new action after cancellation accepted, existing in-flight explicitly reconciled.
- UI 100/125/150/200% scaling, compact/default/min size, keyboard navigation, no clipped mandatory controls.
- Package target: <=100 MB excluding optional vision models and SDK, idle working set <=180 MB (proposed, benchmark actual).
- Multi-device later: per-device actor + global bounded vision semaphore; separate sessions; no global mutable device selection.

## 11. Engineering conventions
- Every feature: requirement ID → design → implementation PR → tests → evidence → reviewer decision.
- Unit tests must not require LAN; fake clock, fake ADB, deterministic fixtures.
- Integration tests use explicit hardware flag and allowlist; never run automatically in hosted CI.
- Use rustfmt, clippy, cargo test; TS compiler/typecheck, ESLint, component tests; Python lint/test and lock.
- Pin versions and hashes in lockfiles; record exact tool versions in build manifest.
- CI blocks lint, failing tests, schema incompatibility, secret scan, dependency/license review.
- Commit after each gate; commit message `feat(device): persist approved endpoint` or equivalent; no claim of commit created.
- No APK, raw dumps, credentials, game images with personal data, or private artifacts in Git.
- Portable release and installer optional; WebView2 prerequisite check; code signing if distributed.
- Version runtime, task manifest, config schema and evidence schema independently.
- Unknown states fail closed. No silent skip, hidden fallback to guessed data, fake completion or unbounded retry.

## 12. Implementation backlog and acceptance cases
The following catalog is a proposed engineering backlog. Each requirement has a normal test, a failure test and a recovery test. Cases are NOT_RUN; fixtures are specified, not yet collected. Release tags indicate when to implement; LATER does not imply actual game capability.

### M01 — Compact shell
- Gate: G1; package: `apps/desktop`; release: MVP.
- Scope: Compact shell. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-01-01 — Window size
- Requirement: 660×720 DIP opens within usable work area.
- Valid input/context: Launch on 1920×1080 at 100% scaling.
- Failure condition: Stored window rectangle off-screen.
- Required safe outcome: Clamp to current monitor without losing size preference.
- Recovery trigger: Reconnect second monitor and relaunch.
- Recovery contract: Window remains reachable.
- Evidence artifact: Window bounds and screenshots.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-01-01-T01 — normal path
- Status: NOT_RUN.
- Given: Launch on 1920×1080 at 100% scaling.
- When: execute the window size operation through its documented interface.
- Then: 660×720 DIP opens within usable work area.
- Collect: Window bounds and screenshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-01-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Stored window rectangle off-screen.
- When: submit the same operation with the adverse condition present.
- Then: Clamp to current monitor without losing size preference.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Window bounds and screenshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-01-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reconnect second monitor and relaunch.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Window remains reachable.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Window bounds and screenshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-01-02 — Minimum layout
- Requirement: Device list, tabs, task list and device/task checkboxes remain accessible.
- Valid input/context: Resize to 520×580 DIP.
- Failure condition: DPI 200% with long Vietnamese labels.
- Required safe outcome: Text truncates with tooltip; vertical content scrolls.
- Recovery trigger: Restore 100% DPI.
- Recovery contract: No clipped footer or stale geometry.
- Evidence artifact: DPI screenshots.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-01-02-T01 — normal path
- Status: NOT_RUN.
- Given: Resize to 520×580 DIP.
- When: execute the minimum layout operation through its documented interface.
- Then: Device list, tabs, task list and device/task checkboxes remain accessible.
- Collect: DPI screenshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-01-02-T02 — adverse path
- Status: NOT_RUN.
- Given: DPI 200% with long Vietnamese labels.
- When: submit the same operation with the adverse condition present.
- Then: Text truncates with tooltip; vertical content scrolls.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: DPI screenshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-01-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore 100% DPI.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: No clipped footer or stale geometry.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: DPI screenshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-01-03 — Title bar
- Requirement: Window moves, controls remain clickable.
- Valid input/context: Drag empty title region.
- Failure condition: Drag on checkbox or gear.
- Required safe outcome: Control receives click rather than moving window.
- Recovery trigger: Double-click title region if maximize enabled.
- Recovery contract: Native window state changes correctly.
- Evidence artifact: Interaction recording.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-01-03-T01 — normal path
- Status: NOT_RUN.
- Given: Drag empty title region.
- When: execute the title bar operation through its documented interface.
- Then: Window moves, controls remain clickable.
- Collect: Interaction recording; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-01-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Drag on checkbox or gear.
- When: submit the same operation with the adverse condition present.
- Then: Control receives click rather than moving window.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Interaction recording; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-01-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Double-click title region if maximize enabled.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Native window state changes correctly.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Interaction recording; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-01-04 — Tab state
- Requirement: Exactly one tab active and corresponding content visible.
- Valid input/context: Open Tiện ích then Thông tin.
- Failure condition: Rapid alternating tabs.
- Required safe outcome: No duplicate subscription or lost state.
- Recovery trigger: Return Điều khiển.
- Recovery contract: Task selection and scroll restored.
- Evidence artifact: Component test and event counters.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-01-04-T01 — normal path
- Status: NOT_RUN.
- Given: Open Tiện ích then Thông tin.
- When: execute the tab state operation through its documented interface.
- Then: Exactly one tab active and corresponding content visible.
- Collect: Component test and event counters; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-01-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Rapid alternating tabs.
- When: submit the same operation with the adverse condition present.
- Then: No duplicate subscription or lost state.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Component test and event counters; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-01-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Return Điều khiển.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Task selection and scroll restored.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Component test and event counters; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-01-05 — Theme tokens
- Requirement: Consistent text border status colors.
- Valid input/context: Render light theme.
- Failure condition: Unavailable custom font.
- Required safe outcome: Use system font without clipping.
- Recovery trigger: Switch back after OS theme change.
- Recovery contract: Layout and contrast retained.
- Evidence artifact: Token audit and screenshots.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-01-05-T01 — normal path
- Status: NOT_RUN.
- Given: Render light theme.
- When: execute the theme tokens operation through its documented interface.
- Then: Consistent text border status colors.
- Collect: Token audit and screenshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-01-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Unavailable custom font.
- When: submit the same operation with the adverse condition present.
- Then: Use system font without clipping.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Token audit and screenshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-01-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Switch back after OS theme change.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Layout and contrast retained.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Token audit and screenshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M02 — Device list UX
- Gate: G1; package: `apps/desktop`; release: MVP.
- Scope: Device list UX. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-02-01 — Single device row
- Requirement: Display alias endpoint and Chưa kiểm tra.
- Valid input/context: S7 record available with unknown state.
- Failure condition: No device record.
- Required safe outcome: Empty state provides Add IP.
- Recovery trigger: Add S7 approved endpoint.
- Recovery contract: New device row appears unarmed; no auto-run until explicitly checked.
- Evidence artifact: UI snapshots.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-02-01-T01 — normal path
- Status: NOT_RUN.
- Given: S7 record available with unknown state.
- When: execute the single device row operation through its documented interface.
- Then: Display alias endpoint and Chưa kiểm tra.
- Collect: UI snapshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-02-01-T02 — adverse path
- Status: NOT_RUN.
- Given: No device record.
- When: submit the same operation with the adverse condition present.
- Then: Empty state provides Add IP.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: UI snapshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-02-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Add S7 approved endpoint.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New device row appears unarmed; no auto-run until explicitly checked.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: UI snapshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-02-02 — Selection
- Requirement: Focus selects detail only; checkbox sets armed intent by stable device ID.
- Valid input/context: Focus approved S7 row, then explicitly toggle its checkbox.
- Failure condition: Click unsupported second device in MVP.
- Required safe outcome: No live run permitted.
- Recovery trigger: Recheck approved S7 after validation.
- Recovery contract: S7 remains sole live target.
- Evidence artifact: Selection trace.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-02-02-T01 — normal path
- Status: NOT_RUN.
- Given: Focus approved S7 row, then explicitly toggle its checkbox.
- When: execute the selection operation through its documented interface.
- Then: Focus selects detail only; checkbox sets armed intent by stable device ID.
- Collect: Selection trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-02-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Click unsupported second device in MVP.
- When: submit the same operation with the adverse condition present.
- Then: No live run permitted.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Selection trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-02-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Recheck approved S7 after validation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: S7 remains sole live target.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Selection trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-02-03 — Status rendering
- Requirement: Show Online text and icon.
- Valid input/context: Online event for active generation.
- Failure condition: Late event from old generation.
- Required safe outcome: Ignore stale update.
- Recovery trigger: Refresh current snapshot.
- Recovery contract: Display actual latest state.
- Evidence artifact: Event sequence test.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-02-03-T01 — normal path
- Status: NOT_RUN.
- Given: Online event for active generation.
- When: execute the status rendering operation through its documented interface.
- Then: Show Online text and icon.
- Collect: Event sequence test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-02-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Late event from old generation.
- When: submit the same operation with the adverse condition present.
- Then: Ignore stale update.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Event sequence test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-02-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Refresh current snapshot.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Display actual latest state.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Event sequence test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-02-04 — Device menu
- Requirement: Connect disconnect rename and detail actions state-aware.
- Valid input/context: Open row overflow.
- Failure condition: Device disconnects while menu open.
- Required safe outcome: Disabled unsafe actions.
- Recovery trigger: Reconnect and reopen menu.
- Recovery contract: Actions reflect current capabilities.
- Evidence artifact: Keyboard and mouse test.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-02-04-T01 — normal path
- Status: NOT_RUN.
- Given: Open row overflow.
- When: execute the device menu operation through its documented interface.
- Then: Connect disconnect rename and detail actions state-aware.
- Collect: Keyboard and mouse test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-02-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Device disconnects while menu open.
- When: submit the same operation with the adverse condition present.
- Then: Disabled unsafe actions.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Keyboard and mouse test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-02-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reconnect and reopen menu.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Actions reflect current capabilities.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Keyboard and mouse test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-02-05 — Empty and loading
- Requirement: Show loading skeleton then data.
- Valid input/context: Initial fetch delayed.
- Failure condition: Fetch fails.
- Required safe outcome: Show retry and safe cached records as stale.
- Recovery trigger: Successful retry.
- Recovery contract: Replace stale status with fresh data.
- Evidence artifact: State snapshots.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-02-05-T01 — normal path
- Status: NOT_RUN.
- Given: Initial fetch delayed.
- When: execute the empty and loading operation through its documented interface.
- Then: Show loading skeleton then data.
- Collect: State snapshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-02-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Fetch fails.
- When: submit the same operation with the adverse condition present.
- Then: Show retry and safe cached records as stale.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: State snapshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-02-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Successful retry.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Replace stale status with fresh data.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: State snapshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M03 — Task list UX
- Gate: G1; package: `apps/desktop`; release: MVP.
- Scope: Task list UX. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-03-01 — Task row
- Requirement: Checkbox title status and gear visible.
- Valid input/context: Tutorial manifest available.
- Failure condition: Title longer than width.
- Required safe outcome: Tooltip without overlap.
- Recovery trigger: Expand window.
- Recovery contract: Full label visible.
- Evidence artifact: Responsive screenshot.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-03-01-T01 — normal path
- Status: NOT_RUN.
- Given: Tutorial manifest available.
- When: execute the task row operation through its documented interface.
- Then: Checkbox title status and gear visible.
- Collect: Responsive screenshot; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-03-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Title longer than width.
- When: submit the same operation with the adverse condition present.
- Then: Tooltip without overlap.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Responsive screenshot; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-03-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Expand window.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Full label visible.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Responsive screenshot; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-03-02 — Task selection
- Requirement: Persist enabled preference and reconcile automatically if device is armed and preflight permits.
- Valid input/context: Toggle tutorial.
- Failure condition: Toggle unsupported future task.
- Required safe outcome: Disabled with reason.
- Recovery trigger: Install reviewed compatible task manifest later.
- Recovery contract: Task becomes selectable only when released.
- Evidence artifact: UI and registry trace.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-03-02-T01 — normal path
- Status: NOT_RUN.
- Given: Toggle tutorial.
- When: execute the task selection operation through its documented interface.
- Then: Persist enabled preference and reconcile automatically if device is armed and preflight permits.
- Collect: UI and registry trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-03-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Toggle unsupported future task.
- When: submit the same operation with the adverse condition present.
- Then: Disabled with reason.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: UI and registry trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-03-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install reviewed compatible task manifest later.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Task becomes selectable only when released.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: UI and registry trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-03-03 — Order edit
- Requirement: Preview order and save valid ordering.
- Valid input/context: Drag supported independent tasks.
- Failure condition: Move dependency after dependent task.
- Required safe outcome: Reject with dependency explanation.
- Recovery trigger: Restore valid order.
- Recovery contract: Persist accepted ordering.
- Evidence artifact: Order snapshot.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-03-03-T01 — normal path
- Status: NOT_RUN.
- Given: Drag supported independent tasks.
- When: execute the order edit operation through its documented interface.
- Then: Preview order and save valid ordering.
- Collect: Order snapshot; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-03-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Move dependency after dependent task.
- When: submit the same operation with the adverse condition present.
- Then: Reject with dependency explanation.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Order snapshot; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-03-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore valid order.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Persist accepted ordering.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Order snapshot; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-03-04 — Task status
- Requirement: Display branch status and progress if known.
- Valid input/context: Receive running event.
- Failure condition: Progress unknown.
- Required safe outcome: Show indeterminate text rather than percent.
- Recovery trigger: Receive verified checkpoint.
- Recovery contract: Update branch and evidence indicator.
- Evidence artifact: Event fixture.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-03-04-T01 — normal path
- Status: NOT_RUN.
- Given: Receive running event.
- When: execute the task status operation through its documented interface.
- Then: Display branch status and progress if known.
- Collect: Event fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-03-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Progress unknown.
- When: submit the same operation with the adverse condition present.
- Then: Show indeterminate text rather than percent.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Event fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-03-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Receive verified checkpoint.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Update branch and evidence indicator.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Event fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-03-05 — Task navigation
- Requirement: Replace tab body with config view.
- Valid input/context: Click tutorial gear.
- Failure condition: Navigate away with unsaved edit.
- Required safe outcome: Offer save discard or stay.
- Recovery trigger: Discard and return.
- Recovery contract: Original list restored.
- Evidence artifact: Navigation test.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-03-05-T01 — normal path
- Status: NOT_RUN.
- Given: Click tutorial gear.
- When: execute the task navigation operation through its documented interface.
- Then: Replace tab body with config view.
- Collect: Navigation test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-03-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Navigate away with unsaved edit.
- When: submit the same operation with the adverse condition present.
- Then: Offer save discard or stay.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Navigation test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-03-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Discard and return.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Original list restored.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Navigation test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M04 — Task config
- Gate: G1; package: `apps/desktop + task-registry`; release: MVP.
- Scope: Task config. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-04-01 — Defaults
- Requirement: All unverified options false; goal 10.
- Valid input/context: Load new tutorial config.
- Failure condition: Missing config file or row.
- Required safe outcome: Use validated defaults not arbitrary values.
- Recovery trigger: Save validated default.
- Recovery contract: Revision created.
- Evidence artifact: Config schema tests.
- Implementation owner: `apps/desktop + task-registry`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-04-01-T01 — normal path
- Status: NOT_RUN.
- Given: Load new tutorial config.
- When: execute the defaults operation through its documented interface.
- Then: All unverified options false; goal 10.
- Collect: Config schema tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-04-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing config file or row.
- When: submit the same operation with the adverse condition present.
- Then: Use validated defaults not arbitrary values.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Config schema tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-04-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Save validated default.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Revision created.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Config schema tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-04-02 — Sect dependency
- Requirement: Selecting sect filters valid paths.
- Valid input/context: Review-approved catalog with sect paths.
- Failure condition: Invalid sect/path combination.
- Required safe outcome: Reject on service and UI.
- Recovery trigger: Choose valid pair.
- Recovery contract: Persist new revision.
- Evidence artifact: Schema and UI tests.
- Implementation owner: `apps/desktop + task-registry`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-04-02-T01 — normal path
- Status: NOT_RUN.
- Given: Review-approved catalog with sect paths.
- When: execute the sect dependency operation through its documented interface.
- Then: Selecting sect filters valid paths.
- Collect: Schema and UI tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-04-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Invalid sect/path combination.
- When: submit the same operation with the adverse condition present.
- Then: Reject on service and UI.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Schema and UI tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-04-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Choose valid pair.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Persist new revision.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Schema and UI tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-04-03 — Unsupported options
- Requirement: Show labels with Chưa xác minh and disabled switches.
- Valid input/context: Open Tân thủ config before discovery.
- Failure condition: Invoke save enabling unsupported option.
- Required safe outcome: Reject with capability error.
- Recovery trigger: Approved option becomes available.
- Recovery contract: Enable only after explicit user choice.
- Evidence artifact: IPC test.
- Implementation owner: `apps/desktop + task-registry`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-04-03-T01 — normal path
- Status: NOT_RUN.
- Given: Open Tân thủ config before discovery.
- When: execute the unsupported options operation through its documented interface.
- Then: Show labels with Chưa xác minh and disabled switches.
- Collect: IPC test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-04-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Invoke save enabling unsupported option.
- When: submit the same operation with the adverse condition present.
- Then: Reject with capability error.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: IPC test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-04-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Approved option becomes available.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Enable only after explicit user choice.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: IPC test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-04-04 — Revision snapshot
- Requirement: Runtime references immutable revision 3.
- Valid input/context: Start run with revision 3.
- Failure condition: Edit config during run.
- Required safe outcome: Save revision 4 for next run only.
- Recovery trigger: Uncheck device, reconcile pending work, then explicitly recheck device.
- Recovery contract: Revision 4 used after preflight.
- Evidence artifact: Run config trace.
- Implementation owner: `apps/desktop + task-registry`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-04-04-T01 — normal path
- Status: NOT_RUN.
- Given: Start run with revision 3.
- When: execute the revision snapshot operation through its documented interface.
- Then: Runtime references immutable revision 3.
- Collect: Run config trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-04-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Edit config during run.
- When: submit the same operation with the adverse condition present.
- Then: Save revision 4 for next run only.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Run config trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-04-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Uncheck device, reconcile pending work, then explicitly recheck device.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Revision 4 used after preflight.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Run config trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-04-05 — Sensitive actions
- Requirement: Show unavailable in MVP.
- Valid input/context: Option involves purchase or transfer.
- Failure condition: Imported config requests automatic purchase.
- Required safe outcome: Reject no action.
- Recovery trigger: Remove option and revalidate.
- Recovery contract: Non-sensitive config accepted.
- Evidence artifact: Validation log.
- Implementation owner: `apps/desktop + task-registry`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-04-05-T01 — normal path
- Status: NOT_RUN.
- Given: Option involves purchase or transfer.
- When: execute the sensitive actions operation through its documented interface.
- Then: Show unavailable in MVP.
- Collect: Validation log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-04-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Imported config requests automatic purchase.
- When: submit the same operation with the adverse condition present.
- Then: Reject no action.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Validation log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-04-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Remove option and revalidate.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Non-sensitive config accepted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Validation log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M05 — Footer and log UX
- Gate: G1; package: `apps/desktop`; release: MVP.
- Scope: Footer and log UX. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-05-01 — Checkbox auto-run eligibility
- Requirement: Both checkboxes trigger automatic preflight and execution if eligible.
- Valid input/context: Approved S7 armed, tutorial enabled/released, online and preflight ready.
- Failure condition: Device unauthorized.
- Required safe outcome: No dispatch; show blocked eligibility reason.
- Recovery trigger: Authorize through normal device UI then refresh.
- Recovery contract: Eligibility recalculated automatically from current intent.
- Evidence artifact: Checkbox eligibility matrix and dispatch trace.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-05-01-T01 — normal path
- Status: NOT_RUN.
- Given: Approved S7 armed, tutorial enabled/released, online and preflight ready.
- When: execute checkbox auto-run eligibility reconciliation through its documented interface.
- Then: Both checkboxes trigger automatic preflight and execution if eligible.
- Collect: Button state matrix; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-05-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Device unauthorized.
- When: submit the same operation with the adverse condition present.
- Then: No dispatch; show blocked eligibility reason.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Button state matrix; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-05-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Authorize through normal device UI then refresh.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Eligibility recalculated automatically from current intent.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Button state matrix; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-05-02 — Task checkbox cancellation
- Requirement: Uncheck active task revokes its dispatch lease; stopping shown until reconciled.
- Valid input/context: Running session.
- Failure condition: Duplicate task-disable request.
- Required safe outcome: Idempotent response no duplicate commands.
- Recovery trigger: Reconcile pending outcome and pick next eligible task if device remains armed.
- Recovery contract: Runtime status reflects cancellation or next eligible task, not checkbox inference.
- Evidence artifact: Command/event trace.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-05-02-T01 — normal path
- Status: NOT_RUN.
- Given: Running session.
- When: execute task checkbox cancellation through its documented interface.
- Then: Uncheck active task revokes its dispatch lease; stopping shown until reconciled.
- Collect: Command/event trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-05-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Duplicate task-disable request.
- When: submit the same operation with the adverse condition present.
- Then: Idempotent response no duplicate commands.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Command/event trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-05-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reconcile pending outcome and pick next eligible task if device remains armed.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Runtime status reflects cancellation or next eligible task, not checkbox inference.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Command/event trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-05-03 — Device checkbox cancellation
- Requirement: Device checkbox always accessible; unchecking revokes all dispatch for device.
- Valid input/context: Running session.
- Failure condition: Vision worker unresponsive.
- Required safe outcome: Device checkbox cancellation still reaches runtime despite unresponsive vision worker.
- Recovery trigger: Worker cleanup completed.
- Recovery contract: Terminal or blocked reconciliation displayed.
- Evidence artifact: Stop timeline.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-05-03-T01 — normal path
- Status: NOT_RUN.
- Given: Running session.
- When: execute device checkbox cancellation through its documented interface.
- Then: Device checkbox always accessible; unchecking revokes all dispatch for device.
- Collect: Stop timeline; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-05-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Vision worker unresponsive.
- When: submit the same operation with the adverse condition present.
- Then: Device checkbox cancellation still reaches runtime despite unresponsive vision worker.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Stop timeline; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-05-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Worker cleanup completed.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Terminal or blocked reconciliation displayed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Stop timeline; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-05-04 — Log panel
- Requirement: Append bounded rows with local time.
- Valid input/context: Receive safe info/warning/error events.
- Failure condition: High volume of events.
- Required safe outcome: Batch render and indicate dropped UI previews; durable logs retained per policy.
- Recovery trigger: Open log details.
- Recovery contract: Paginated evidence available.
- Evidence artifact: Performance trace.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-05-04-T01 — normal path
- Status: NOT_RUN.
- Given: Receive safe info/warning/error events.
- When: execute the log panel operation through its documented interface.
- Then: Append bounded rows with local time.
- Collect: Performance trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-05-04-T02 — adverse path
- Status: NOT_RUN.
- Given: High volume of events.
- When: submit the same operation with the adverse condition present.
- Then: Batch render and indicate dropped UI previews; durable logs retained per policy.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Performance trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-05-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Open log details.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Paginated evidence available.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Performance trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-05-05 — Footer utilities
- Requirement: Settings opens single view/dialog.
- Valid input/context: Open settings from gear.
- Failure condition: Settings save fails.
- Required safe outcome: Keep previous valid setting and error.
- Recovery trigger: Retry valid save.
- Recovery contract: Display new setting without restarting if applicable.
- Evidence artifact: Screenshot and persistence test.
- Implementation owner: `apps/desktop`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-05-05-T01 — normal path
- Status: NOT_RUN.
- Given: Open settings from gear.
- When: execute the footer utilities operation through its documented interface.
- Then: Settings opens single view/dialog.
- Collect: Screenshot and persistence test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-05-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Settings save fails.
- When: submit the same operation with the adverse condition present.
- Then: Keep previous valid setting and error.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Screenshot and persistence test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-05-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Retry valid save.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Display new setting without restarting if applicable.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Screenshot and persistence test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M06 — Utilities and information
- Gate: G2; package: `apps/desktop`; release: MVP.
- Scope: Utilities and information. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-06-01 — Screenshot action
- Requirement: Capture image with timestamp.
- Valid input/context: Online approved device.
- Failure condition: Offline device.
- Required safe outcome: Disable action and show reconnect hint.
- Recovery trigger: Reconnect then capture.
- Recovery contract: New frame with current generation.
- Evidence artifact: Capture evidence.
- Implementation owner: `apps/desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-06-01-T01 — normal path
- Status: NOT_RUN.
- Given: Online approved device.
- When: execute the screenshot action operation through its documented interface.
- Then: Capture image with timestamp.
- Collect: Capture evidence; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-06-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Offline device.
- When: submit the same operation with the adverse condition present.
- Then: Disable action and show reconnect hint.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Capture evidence; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-06-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reconnect then capture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New frame with current generation.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Capture evidence; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-06-02 — Preview toggle
- Requirement: Separate viewer leaves compact main window.
- Valid input/context: Operator opens preview if capability ready.
- Failure condition: Preview backend unavailable.
- Required safe outcome: No impact on task engine.
- Recovery trigger: Install compatible preview backend.
- Recovery contract: Preview can reopen on request.
- Evidence artifact: Process and UI logs.
- Implementation owner: `apps/desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-06-02-T01 — normal path
- Status: NOT_RUN.
- Given: Operator opens preview if capability ready.
- When: execute the preview toggle operation through its documented interface.
- Then: Separate viewer leaves compact main window.
- Collect: Process and UI logs; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-06-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Preview backend unavailable.
- When: submit the same operation with the adverse condition present.
- Then: No impact on task engine.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Process and UI logs; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-06-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install compatible preview backend.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Preview can reopen on request.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Process and UI logs; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-06-03 — OCR utility
- Requirement: Display source crop raw/parsed results and quality.
- Valid input/context: Select authorized local frame.
- Failure condition: Unreadable text.
- Required safe outcome: Unknown with reason.
- Recovery trigger: Use labeled readable fixture.
- Recovery contract: Correct field result.
- Evidence artifact: OCR report.
- Implementation owner: `apps/desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-06-03-T01 — normal path
- Status: NOT_RUN.
- Given: Select authorized local frame.
- When: execute the ocr utility operation through its documented interface.
- Then: Display source crop raw/parsed results and quality.
- Collect: OCR report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-06-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Unreadable text.
- When: submit the same operation with the adverse condition present.
- Then: Unknown with reason.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: OCR report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-06-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use labeled readable fixture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct field result.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: OCR report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-06-04 — Device info
- Requirement: Show fields with observed time.
- Valid input/context: Probe real model API ABI.
- Failure condition: Probe timeout.
- Required safe outcome: Retain old fields marked stale.
- Recovery trigger: Probe after reconnect.
- Recovery contract: Fresh values replace stale values.
- Evidence artifact: Probe JSON.
- Implementation owner: `apps/desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-06-04-T01 — normal path
- Status: NOT_RUN.
- Given: Probe real model API ABI.
- When: execute the device info operation through its documented interface.
- Then: Show fields with observed time.
- Collect: Probe JSON; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-06-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Probe timeout.
- When: submit the same operation with the adverse condition present.
- Then: Retain old fields marked stale.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Probe JSON; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-06-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Probe after reconnect.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh values replace stale values.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Probe JSON; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-06-05 — Character card
- Requirement: Show values and source.
- Valid input/context: Fresh visible level and gold observation.
- Failure condition: Gold hidden or OCR ambiguous.
- Required safe outcome: Display — and Unknown not zero.
- Recovery trigger: Open authorized visible character UI manually.
- Recovery contract: Refresh verified fields.
- Evidence artifact: Frame and parsed result.
- Implementation owner: `apps/desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-06-05-T01 — normal path
- Status: NOT_RUN.
- Given: Fresh visible level and gold observation.
- When: execute the character card operation through its documented interface.
- Then: Show values and source.
- Collect: Frame and parsed result; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-06-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Gold hidden or OCR ambiguous.
- When: submit the same operation with the adverse condition present.
- Then: Display — and Unknown not zero.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Frame and parsed result; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-06-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Open authorized visible character UI manually.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Refresh verified fields.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Frame and parsed result; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M07 — Device enrollment
- Gate: G1; package: `device-adb`; release: MVP.
- Scope: Device enrollment. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-07-01 — Endpoint parse
- Requirement: Canonical endpoint validated.
- Valid input/context: Input 192.168.1.168:5555.
- Failure condition: Malformed IPv4 or port out of range.
- Required safe outcome: Reject before spawn.
- Recovery trigger: Correct endpoint.
- Recovery contract: One record created.
- Evidence artifact: Parser tests.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-07-01-T01 — normal path
- Status: NOT_RUN.
- Given: Input 192.168.1.168:5555.
- When: execute the endpoint parse operation through its documented interface.
- Then: Canonical endpoint validated.
- Collect: Parser tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-07-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Malformed IPv4 or port out of range.
- When: submit the same operation with the adverse condition present.
- Then: Reject before spawn.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Parser tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-07-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Correct endpoint.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: One record created.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Parser tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-07-02 — ADB enumeration
- Requirement: Match approved registry row.
- Valid input/context: adb devices -l lists known S7.
- Failure condition: Multiple unrelated entries.
- Required safe outcome: Do not start any other device.
- Recovery trigger: Operator selects approved target.
- Recovery contract: Only S7 eligible.
- Evidence artifact: Enumeration fixture.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-07-02-T01 — normal path
- Status: NOT_RUN.
- Given: adb devices -l lists known S7.
- When: execute the adb enumeration operation through its documented interface.
- Then: Match approved registry row.
- Collect: Enumeration fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-07-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Multiple unrelated entries.
- When: submit the same operation with the adverse condition present.
- Then: Do not start any other device.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Enumeration fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-07-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator selects approved target.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Only S7 eligible.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Enumeration fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-07-03 — Auto reconnect
- Requirement: Connect using bounded retry.
- Valid input/context: Known S7 reachable after app launch.
- Failure condition: Known endpoint unreachable.
- Required safe outcome: Offline with retry interval no flood.
- Recovery trigger: Endpoint returns.
- Recovery contract: Connect and verify identity.
- Evidence artifact: Connection trace.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-07-03-T01 — normal path
- Status: NOT_RUN.
- Given: Known S7 reachable after app launch.
- When: execute the auto reconnect operation through its documented interface.
- Then: Connect using bounded retry.
- Collect: Connection trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-07-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Known endpoint unreachable.
- When: submit the same operation with the adverse condition present.
- Then: Offline with retry interval no flood.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Connection trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-07-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Endpoint returns.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Connect and verify identity.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Connection trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-07-04 — Duplicate entry
- Requirement: Existing record reused.
- Valid input/context: Add same canonical endpoint twice.
- Failure condition: Alias conflict.
- Required safe outcome: Prompt rename or preserve distinct identity.
- Recovery trigger: Resolve alias.
- Recovery contract: No duplicated endpoint.
- Evidence artifact: SQLite constraint test.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-07-04-T01 — normal path
- Status: NOT_RUN.
- Given: Add same canonical endpoint twice.
- When: execute the duplicate entry operation through its documented interface.
- Then: Existing record reused.
- Collect: SQLite constraint test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-07-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Alias conflict.
- When: submit the same operation with the adverse condition present.
- Then: Prompt rename or preserve distinct identity.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: SQLite constraint test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-07-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Resolve alias.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: No duplicated endpoint.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: SQLite constraint test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-07-05 — Discovery scope
- Requirement: Offer registration per policy.
- Valid input/context: Existing authorized ADB device reported.
- Failure condition: Unregistered port on LAN.
- Required safe outcome: No arbitrary subnet scan or connect.
- Recovery trigger: Operator explicitly adds known endpoint.
- Recovery contract: Connect only that endpoint.
- Evidence artifact: Transport spy.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-07-05-T01 — normal path
- Status: NOT_RUN.
- Given: Existing authorized ADB device reported.
- When: execute the discovery scope operation through its documented interface.
- Then: Offer registration per policy.
- Collect: Transport spy; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-07-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Unregistered port on LAN.
- When: submit the same operation with the adverse condition present.
- Then: No arbitrary subnet scan or connect.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Transport spy; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-07-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator explicitly adds known endpoint.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Connect only that endpoint.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Transport spy; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M08 — ADB transport and identity
- Gate: G1; package: `device-adb`; release: MVP.
- Scope: ADB transport and identity. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-08-01 — Executable detection
- Requirement: Resolve and report version.
- Valid input/context: Valid platform-tools installed.
- Failure condition: adb binary absent.
- Required safe outcome: Actionable setup error.
- Recovery trigger: Install trusted platform-tools and retry.
- Recovery contract: Version detected.
- Evidence artifact: Environment report.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-08-01-T01 — normal path
- Status: NOT_RUN.
- Given: Valid platform-tools installed.
- When: execute the executable detection operation through its documented interface.
- Then: Resolve and report version.
- Collect: Environment report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-08-01-T02 — adverse path
- Status: NOT_RUN.
- Given: adb binary absent.
- When: submit the same operation with the adverse condition present.
- Then: Actionable setup error.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Environment report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-08-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install trusted platform-tools and retry.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Version detected.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Environment report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-08-02 — Scoped command
- Requirement: Arguments target exact serial.
- Valid input/context: Command to S7 serial.
- Failure condition: Serial missing.
- Required safe outcome: Reject command before execution.
- Recovery trigger: Select approved serial.
- Recovery contract: Correct invocation.
- Evidence artifact: Process argument test.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-08-02-T01 — normal path
- Status: NOT_RUN.
- Given: Command to S7 serial.
- When: execute the scoped command operation through its documented interface.
- Then: Arguments target exact serial.
- Collect: Process argument test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-08-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Serial missing.
- When: submit the same operation with the adverse condition present.
- Then: Reject command before execution.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Process argument test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-08-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Select approved serial.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct invocation.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Process argument test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-08-03 — ADB status parser
- Requirement: Map distinct states.
- Valid input/context: Output contains device/offline/unauthorized.
- Failure condition: Unexpected output or nonzero exit.
- Required safe outcome: Unknown/error not online.
- Recovery trigger: Normal response.
- Recovery contract: Refresh state.
- Evidence artifact: Parser fixture.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-08-03-T01 — normal path
- Status: NOT_RUN.
- Given: Output contains device/offline/unauthorized.
- When: execute the adb status parser operation through its documented interface.
- Then: Map distinct states.
- Collect: Parser fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-08-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Unexpected output or nonzero exit.
- When: submit the same operation with the adverse condition present.
- Then: Unknown/error not online.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Parser fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-08-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Normal response.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Refresh state.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Parser fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-08-04 — Identity revalidation
- Requirement: New session generation and verified identity.
- Valid input/context: Reconnect same approved device.
- Failure condition: Different device at saved IP.
- Required safe outcome: Block pending operator approval.
- Recovery trigger: Confirm correct device again.
- Recovery contract: New approved session.
- Evidence artifact: Identity evidence.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-08-04-T01 — normal path
- Status: NOT_RUN.
- Given: Reconnect same approved device.
- When: execute the identity revalidation operation through its documented interface.
- Then: New session generation and verified identity.
- Collect: Identity evidence; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-08-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Different device at saved IP.
- When: submit the same operation with the adverse condition present.
- Then: Block pending operator approval.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Identity evidence; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-08-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Confirm correct device again.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New approved session.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Identity evidence; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-08-05 — Timeout
- Requirement: Abort bounded subprocess safely.
- Valid input/context: ADB read hangs.
- Failure condition: Repeated timeout.
- Required safe outcome: Device degraded no tight loop.
- Recovery trigger: Transport responds.
- Recovery contract: Fresh probe restores state.
- Evidence artifact: Timeout and process cleanup log.
- Implementation owner: `device-adb`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-08-05-T01 — normal path
- Status: NOT_RUN.
- Given: ADB read hangs.
- When: execute the timeout operation through its documented interface.
- Then: Abort bounded subprocess safely.
- Collect: Timeout and process cleanup log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-08-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Repeated timeout.
- When: submit the same operation with the adverse condition present.
- Then: Device degraded no tight loop.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Timeout and process cleanup log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-08-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Transport responds.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh probe restores state.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Timeout and process cleanup log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M09 — Session supervisor
- Gate: G1; package: `runtime`; release: MVP.
- Scope: Session supervisor. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-09-01 — Session lease
- Requirement: Exclusive live action lease.
- Valid input/context: One run claims S7.
- Failure condition: Second run attempts same device.
- Required safe outcome: Reject or queue without action.
- Recovery trigger: First run releases lease.
- Recovery contract: Next approved run may start.
- Evidence artifact: Lease trace.
- Implementation owner: `runtime`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-09-01-T01 — normal path
- Status: NOT_RUN.
- Given: One run claims S7.
- When: execute the session lease operation through its documented interface.
- Then: Exclusive live action lease.
- Collect: Lease trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-09-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Second run attempts same device.
- When: submit the same operation with the adverse condition present.
- Then: Reject or queue without action.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Lease trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-09-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; First run releases lease.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Next approved run may start.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Lease trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-09-02 — Heartbeat
- Requirement: last_seen updated.
- Valid input/context: Online device returns normal status.
- Failure condition: Missed heartbeat threshold.
- Required safe outcome: Offline or degraded after defined grace.
- Recovery trigger: Successful probe and identity check.
- Recovery contract: Online current generation.
- Evidence artifact: Fake clock tests.
- Implementation owner: `runtime`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-09-02-T01 — normal path
- Status: NOT_RUN.
- Given: Online device returns normal status.
- When: execute the heartbeat operation through its documented interface.
- Then: last_seen updated.
- Collect: Fake clock tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-09-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Missed heartbeat threshold.
- When: submit the same operation with the adverse condition present.
- Then: Offline or degraded after defined grace.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Fake clock tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-09-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Successful probe and identity check.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Online current generation.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Fake clock tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-09-03 — Disconnect
- Requirement: Close owned transport session.
- Valid input/context: User disconnects idle S7.
- Failure condition: Disconnect while run active.
- Required safe outcome: Block or stop run first.
- Recovery trigger: Run cleanup completed.
- Recovery contract: Disconnect completes.
- Evidence artifact: Event trace.
- Implementation owner: `runtime`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-09-03-T01 — normal path
- Status: NOT_RUN.
- Given: User disconnects idle S7.
- When: execute the disconnect operation through its documented interface.
- Then: Close owned transport session.
- Collect: Event trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-09-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Disconnect while run active.
- When: submit the same operation with the adverse condition present.
- Then: Block or stop run first.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Event trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-09-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Run cleanup completed.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Disconnect completes.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Event trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-09-04 — Generation
- Requirement: Increase generation atomically.
- Valid input/context: Reconnect after Wi-Fi loss.
- Failure condition: Old response arrives late.
- Required safe outcome: Discard old response.
- Recovery trigger: New request on new session.
- Recovery contract: Result accepted.
- Evidence artifact: Race fixture.
- Implementation owner: `runtime`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-09-04-T01 — normal path
- Status: NOT_RUN.
- Given: Reconnect after Wi-Fi loss.
- When: execute the generation operation through its documented interface.
- Then: Increase generation atomically.
- Collect: Race fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-09-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Old response arrives late.
- When: submit the same operation with the adverse condition present.
- Then: Discard old response.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Race fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-09-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; New request on new session.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Result accepted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Race fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-09-05 — Shutdown
- Requirement: Cancel and join owned workers.
- Valid input/context: Close app with active read.
- Failure condition: Child ignores termination.
- Required safe outcome: Report cleanup failure; no new dispatch.
- Recovery trigger: Restart with reconciliation.
- Recovery contract: No orphan run marked running.
- Evidence artifact: Shutdown test.
- Implementation owner: `runtime`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-09-05-T01 — normal path
- Status: NOT_RUN.
- Given: Close app with active read.
- When: execute the shutdown operation through its documented interface.
- Then: Cancel and join owned workers.
- Collect: Shutdown test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-09-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Child ignores termination.
- When: submit the same operation with the adverse condition present.
- Then: Report cleanup failure; no new dispatch.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Shutdown test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-09-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restart with reconciliation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: No orphan run marked running.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Shutdown test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M10 — Capture and frame pipeline
- Gate: G2; package: `capture`; release: MVP.
- Scope: Capture and frame pipeline. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-10-01 — Capture response
- Requirement: Decode with dimensions and frame_id.
- Valid input/context: Valid PNG from allowed device.
- Failure condition: Truncated or invalid PNG.
- Required safe outcome: Reject frame.
- Recovery trigger: Next valid capture.
- Recovery contract: Fresh frame accepted.
- Evidence artifact: PNG fixtures.
- Implementation owner: `capture`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-10-01-T01 — normal path
- Status: NOT_RUN.
- Given: Valid PNG from allowed device.
- When: execute the capture response operation through its documented interface.
- Then: Decode with dimensions and frame_id.
- Collect: PNG fixtures; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-10-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Truncated or invalid PNG.
- When: submit the same operation with the adverse condition present.
- Then: Reject frame.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: PNG fixtures; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-10-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Next valid capture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh frame accepted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: PNG fixtures; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-10-02 — Frame freshness
- Requirement: Observation eligible.
- Valid input/context: Recent capture current generation.
- Failure condition: Stale frame after reconnect.
- Required safe outcome: Reject as stale.
- Recovery trigger: Capture new frame.
- Recovery contract: Current generation eligible.
- Evidence artifact: Monotonic timing trace.
- Implementation owner: `capture`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-10-02-T01 — normal path
- Status: NOT_RUN.
- Given: Recent capture current generation.
- When: execute the frame freshness operation through its documented interface.
- Then: Observation eligible.
- Collect: Monotonic timing trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-10-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Stale frame after reconnect.
- When: submit the same operation with the adverse condition present.
- Then: Reject as stale.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Monotonic timing trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-10-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Capture new frame.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Current generation eligible.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Monotonic timing trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-10-03 — Orientation
- Requirement: Correct transform recorded.
- Valid input/context: Landscape frame and rotation metadata.
- Failure condition: Rotation changes between frames.
- Required safe outcome: Invalidate cached regions.
- Recovery trigger: Calibrate new geometry.
- Recovery contract: Fresh regions used.
- Evidence artifact: Orientation fixture.
- Implementation owner: `capture`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-10-03-T01 — normal path
- Status: NOT_RUN.
- Given: Landscape frame and rotation metadata.
- When: execute the orientation operation through its documented interface.
- Then: Correct transform recorded.
- Collect: Orientation fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-10-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Rotation changes between frames.
- When: submit the same operation with the adverse condition present.
- Then: Invalidate cached regions.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Orientation fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-10-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Calibrate new geometry.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh regions used.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Orientation fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-10-04 — Capture backpressure
- Requirement: Coalesce or reject bounded queue.
- Valid input/context: Capture request while another pending.
- Failure condition: Slow decode and burst requests.
- Required safe outcome: No unbounded memory growth.
- Recovery trigger: Queue drains.
- Recovery contract: Newest requested capture available.
- Evidence artifact: Queue metrics.
- Implementation owner: `capture`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-10-04-T01 — normal path
- Status: NOT_RUN.
- Given: Capture request while another pending.
- When: execute the capture backpressure operation through its documented interface.
- Then: Coalesce or reject bounded queue.
- Collect: Queue metrics; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-10-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Slow decode and burst requests.
- When: submit the same operation with the adverse condition present.
- Then: No unbounded memory growth.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Queue metrics; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-10-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Queue drains.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Newest requested capture available.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Queue metrics; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-10-05 — Storage limits
- Requirement: Digest-addressed file persisted.
- Valid input/context: Failure frame within quota.
- Failure condition: Disk full or quota reached.
- Required safe outcome: Report unavailable evidence and block proof-dependent completion.
- Recovery trigger: Free space then recapture.
- Recovery contract: Evidence stored atomically.
- Evidence artifact: Disk failure test.
- Implementation owner: `capture`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-10-05-T01 — normal path
- Status: NOT_RUN.
- Given: Failure frame within quota.
- When: execute the storage limits operation through its documented interface.
- Then: Digest-addressed file persisted.
- Collect: Disk failure test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-10-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Disk full or quota reached.
- When: submit the same operation with the adverse condition present.
- Then: Report unavailable evidence and block proof-dependent completion.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Disk failure test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-10-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Free space then recapture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Evidence stored atomically.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Disk failure test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M11 — Vision worker
- Gate: G2; package: `workers/vision + vision-client`; release: MVP.
- Scope: Vision worker. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-11-01 — Worker startup
- Requirement: Handshake schema and health ready.
- Valid input/context: Pinned compatible Python and models.
- Failure condition: Missing dependency.
- Required safe outcome: Degraded state and no fake result.
- Recovery trigger: Install locked dependencies.
- Recovery contract: Worker becomes ready.
- Evidence artifact: Version manifest.
- Implementation owner: `workers/vision + vision-client`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-11-01-T01 — normal path
- Status: NOT_RUN.
- Given: Pinned compatible Python and models.
- When: execute the worker startup operation through its documented interface.
- Then: Handshake schema and health ready.
- Collect: Version manifest; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-11-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing dependency.
- When: submit the same operation with the adverse condition present.
- Then: Degraded state and no fake result.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Version manifest; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-11-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install locked dependencies.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Worker becomes ready.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Version manifest; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-11-02 — IPC correlation
- Requirement: Response same request/frame.
- Valid input/context: Request references frame_id.
- Failure condition: Wrong correlation or oversized response.
- Required safe outcome: Reject malformed result.
- Recovery trigger: Valid subsequent request.
- Recovery contract: Correct association.
- Evidence artifact: IPC contract fixture.
- Implementation owner: `workers/vision + vision-client`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-11-02-T01 — normal path
- Status: NOT_RUN.
- Given: Request references frame_id.
- When: execute the ipc correlation operation through its documented interface.
- Then: Response same request/frame.
- Collect: IPC contract fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-11-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Wrong correlation or oversized response.
- When: submit the same operation with the adverse condition present.
- Then: Reject malformed result.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: IPC contract fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-11-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Valid subsequent request.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct association.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: IPC contract fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-11-03 — OCR crop
- Requirement: Recognized text and quality.
- Valid input/context: Authorized labeled HUD crop.
- Failure condition: Tiny blurred crop.
- Required safe outcome: Unknown or low confidence.
- Recovery trigger: Readable crop.
- Recovery contract: Value accepted if threshold reviewed.
- Evidence artifact: Annotated samples.
- Implementation owner: `workers/vision + vision-client`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-11-03-T01 — normal path
- Status: NOT_RUN.
- Given: Authorized labeled HUD crop.
- When: execute the ocr crop operation through its documented interface.
- Then: Recognized text and quality.
- Collect: Annotated samples; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-11-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Tiny blurred crop.
- When: submit the same operation with the adverse condition present.
- Then: Unknown or low confidence.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Annotated samples; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-11-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Readable crop.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Value accepted if threshold reviewed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Annotated samples; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-11-04 — Worker crash
- Requirement: Rust receives typed output.
- Valid input/context: Normal worker returns result.
- Failure condition: Worker exits during inference.
- Required safe outcome: Fail request bounded restart.
- Recovery trigger: Worker healthy after restart.
- Recovery contract: New request succeeds.
- Evidence artifact: Crash and restart trace.
- Implementation owner: `workers/vision + vision-client`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-11-04-T01 — normal path
- Status: NOT_RUN.
- Given: Normal worker returns result.
- When: execute the worker crash operation through its documented interface.
- Then: Rust receives typed output.
- Collect: Crash and restart trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-11-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Worker exits during inference.
- When: submit the same operation with the adverse condition present.
- Then: Fail request bounded restart.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Crash and restart trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-11-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Worker healthy after restart.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New request succeeds.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Crash and restart trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-11-05 — Model integrity
- Requirement: Load model.
- Valid input/context: Local model hash matches manifest.
- Failure condition: Hash mismatch or model missing.
- Required safe outcome: Refuse load.
- Recovery trigger: Restore verified model.
- Recovery contract: Health ready.
- Evidence artifact: SHA256 evidence.
- Implementation owner: `workers/vision + vision-client`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-11-05-T01 — normal path
- Status: NOT_RUN.
- Given: Local model hash matches manifest.
- When: execute the model integrity operation through its documented interface.
- Then: Load model.
- Collect: SHA256 evidence; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-11-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Hash mismatch or model missing.
- When: submit the same operation with the adverse condition present.
- Then: Refuse load.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: SHA256 evidence; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-11-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore verified model.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Health ready.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: SHA256 evidence; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M12 — Observation parsing
- Gate: G2; package: `observations`; release: MVP.
- Scope: Observation parsing. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-12-01 — Level field
- Requirement: Typed integer with provenance.
- Valid input/context: Labeled readable level string.
- Failure condition: Ambiguous glyph O/0 or no level label.
- Required safe outcome: Unknown.
- Recovery trigger: New verified crop.
- Recovery contract: Correct level.
- Evidence artifact: Labeled fixture and parser tests.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-12-01-T01 — normal path
- Status: NOT_RUN.
- Given: Labeled readable level string.
- When: execute the level field operation through its documented interface.
- Then: Typed integer with provenance.
- Collect: Labeled fixture and parser tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-12-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Ambiguous glyph O/0 or no level label.
- When: submit the same operation with the adverse condition present.
- Then: Unknown.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Labeled fixture and parser tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-12-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; New verified crop.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct level.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Labeled fixture and parser tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-12-02 — Gold field
- Requirement: Typed amount and currency.
- Valid input/context: Recognized currency label and valid amount.
- Failure condition: Multiple currency values or separators ambiguous.
- Required safe outcome: Unknown; do not aggregate.
- Recovery trigger: Disambiguated source.
- Recovery contract: Correct amount.
- Evidence artifact: Gold parser fixtures.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-12-02-T01 — normal path
- Status: NOT_RUN.
- Given: Recognized currency label and valid amount.
- When: execute the gold field operation through its documented interface.
- Then: Typed amount and currency.
- Collect: Gold parser fixtures; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-12-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Multiple currency values or separators ambiguous.
- When: submit the same operation with the adverse condition present.
- Then: Unknown; do not aggregate.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Gold parser fixtures; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-12-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Disambiguated source.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct amount.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Gold parser fixtures; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-12-03 — EXP field
- Requirement: Typed value with unit.
- Valid input/context: Visible value or percent with label.
- Failure condition: Progress bar only without scale.
- Required safe outcome: Unknown or explicitly estimated if reviewed.
- Recovery trigger: Numeric display available.
- Recovery contract: Verified unit and value.
- Evidence artifact: EXP fixture.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-12-03-T01 — normal path
- Status: NOT_RUN.
- Given: Visible value or percent with label.
- When: execute the exp field operation through its documented interface.
- Then: Typed value with unit.
- Collect: EXP fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-12-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Progress bar only without scale.
- When: submit the same operation with the adverse condition present.
- Then: Unknown or explicitly estimated if reviewed.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: EXP fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-12-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Numeric display available.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Verified unit and value.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: EXP fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-12-04 — HP field
- Requirement: Value and max if available.
- Valid input/context: Visible numeric HP with valid range.
- Failure condition: Overlay hides HP.
- Required safe outcome: Unknown not previous as current.
- Recovery trigger: Overlay absent and new capture.
- Recovery contract: Fresh HP.
- Evidence artifact: HP fixture.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-12-04-T01 — normal path
- Status: NOT_RUN.
- Given: Visible numeric HP with valid range.
- When: execute the hp field operation through its documented interface.
- Then: Value and max if available.
- Collect: HP fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-12-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Overlay hides HP.
- When: submit the same operation with the adverse condition present.
- Then: Unknown not previous as current.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: HP fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-12-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Overlay absent and new capture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh HP.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: HP fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-12-05 — Character identity
- Requirement: Observation associated with device session.
- Valid input/context: Visible allowed name in correct UI.
- Failure condition: Name changes or same display on new session.
- Required safe outcome: Invalidate old character snapshot.
- Recovery trigger: Reobserve current character.
- Recovery contract: New snapshot isolated.
- Evidence artifact: Session tests.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-12-05-T01 — normal path
- Status: NOT_RUN.
- Given: Visible allowed name in correct UI.
- When: execute the character identity operation through its documented interface.
- Then: Observation associated with device session.
- Collect: Session tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-12-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Name changes or same display on new session.
- When: submit the same operation with the adverse condition present.
- Then: Invalidate old character snapshot.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Session tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-12-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reobserve current character.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New snapshot isolated.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Session tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M13 — State recognition and evidence
- Gate: G2; package: `observations`; release: MVP.
- Scope: State recognition and evidence. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-13-01 — Screen classification
- Requirement: Recognized state with evidence.
- Valid input/context: Labeled foreground HUD fixture.
- Failure condition: Popup obscures key indicators.
- Required safe outcome: Unknown or blocked.
- Recovery trigger: Clean verified HUD.
- Recovery contract: State reclassified.
- Evidence artifact: Confusion matrix.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-13-01-T01 — normal path
- Status: NOT_RUN.
- Given: Labeled foreground HUD fixture.
- When: execute the screen classification operation through its documented interface.
- Then: Recognized state with evidence.
- Collect: Confusion matrix; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-13-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Popup obscures key indicators.
- When: submit the same operation with the adverse condition present.
- Then: Unknown or blocked.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Confusion matrix; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-13-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Clean verified HUD.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: State reclassified.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Confusion matrix; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-13-02 — Selector ambiguity
- Requirement: Unique match returned.
- Valid input/context: One reviewed visual match.
- Failure condition: Two equal candidates.
- Required safe outcome: Ambiguous no action.
- Recovery trigger: Better distinguishing evidence.
- Recovery contract: Unique match or still blocked.
- Evidence artifact: Candidate score trace.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-13-02-T01 — normal path
- Status: NOT_RUN.
- Given: One reviewed visual match.
- When: execute the selector ambiguity operation through its documented interface.
- Then: Unique match returned.
- Collect: Candidate score trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-13-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Two equal candidates.
- When: submit the same operation with the adverse condition present.
- Then: Ambiguous no action.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Candidate score trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-13-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Better distinguishing evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Unique match or still blocked.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Candidate score trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-13-03 — Confidence calibration
- Requirement: Threshold reported with precision and coverage.
- Valid input/context: Independent labeled test set.
- Failure condition: Too few negatives.
- Required safe outcome: No release of selector.
- Recovery trigger: Collect independent negatives.
- Recovery contract: Review threshold again.
- Evidence artifact: Dataset split report.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-13-03-T01 — normal path
- Status: NOT_RUN.
- Given: Independent labeled test set.
- When: execute the confidence calibration operation through its documented interface.
- Then: Threshold reported with precision and coverage.
- Collect: Dataset split report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-13-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Too few negatives.
- When: submit the same operation with the adverse condition present.
- Then: No release of selector.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Dataset split report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-13-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Collect independent negatives.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Review threshold again.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Dataset split report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-13-04 — Observation expiration
- Requirement: Eligible snapshot.
- Valid input/context: Current frame within configured max age.
- Failure condition: Frame exceeds freshness window.
- Required safe outcome: Marked stale.
- Recovery trigger: Fresh observation arrives.
- Recovery contract: Eligible snapshot.
- Evidence artifact: Clock fixture.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-13-04-T01 — normal path
- Status: NOT_RUN.
- Given: Current frame within configured max age.
- When: execute the observation expiration operation through its documented interface.
- Then: Eligible snapshot.
- Collect: Clock fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-13-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Frame exceeds freshness window.
- When: submit the same operation with the adverse condition present.
- Then: Marked stale.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Clock fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-13-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Fresh observation arrives.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Eligible snapshot.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Clock fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-13-05 — Evidence attribution
- Requirement: Reviewer can inspect original permitted frame.
- Valid input/context: Observation includes source and frame hash.
- Failure condition: Missing blob or hash mismatch.
- Required safe outcome: Evidence invalid no completion.
- Recovery trigger: Recapture and verify.
- Recovery contract: New evidence valid.
- Evidence artifact: Digest test.
- Implementation owner: `observations`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-13-05-T01 — normal path
- Status: NOT_RUN.
- Given: Observation includes source and frame hash.
- When: execute the evidence attribution operation through its documented interface.
- Then: Reviewer can inspect original permitted frame.
- Collect: Digest test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-13-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing blob or hash mismatch.
- When: submit the same operation with the adverse condition present.
- Then: Evidence invalid no completion.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Digest test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-13-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Recapture and verify.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New evidence valid.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Digest test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M14 — APK research intake
- Gate: G0; package: `research/intake`; release: MVP research.
- Scope: APK research intake. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-14-01 — File receipt
- Requirement: Hash and size recorded read-only.
- Valid input/context: Operator supplies authorized APK.
- Failure condition: APK absent.
- Required safe outcome: Blocked with missing file.
- Recovery trigger: Provide exact APK.
- Recovery contract: Intake completed after verification.
- Evidence artifact: Intake JSON.
- Implementation owner: `research/intake`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-14-01-T01 — normal path
- Status: NOT_RUN.
- Given: Operator supplies authorized APK.
- When: execute the file receipt operation through its documented interface.
- Then: Hash and size recorded read-only.
- Collect: Intake JSON; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-14-01-T02 — adverse path
- Status: NOT_RUN.
- Given: APK absent.
- When: submit the same operation with the adverse condition present.
- Then: Blocked with missing file.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Intake JSON; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-14-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Provide exact APK.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Intake completed after verification.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Intake JSON; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-14-02 — Scope review
- Requirement: Static lane enabled.
- Valid input/context: Written allowed research scope.
- Failure condition: Unclear rights or prohibited purpose.
- Required safe outcome: Do not run APK reverse workflow.
- Recovery trigger: Scope clarified or test APK supplied.
- Recovery contract: Authorized lane only.
- Evidence artifact: Scope record.
- Implementation owner: `research/intake`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-14-02-T01 — normal path
- Status: NOT_RUN.
- Given: Written allowed research scope.
- When: execute the scope review operation through its documented interface.
- Then: Static lane enabled.
- Collect: Scope record; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-14-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Unclear rights or prohibited purpose.
- When: submit the same operation with the adverse condition present.
- Then: Do not run APK reverse workflow.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Scope record; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-14-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Scope clarified or test APK supplied.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Authorized lane only.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Scope record; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-14-03 — Archive safety
- Requirement: Safe metadata inventory.
- Valid input/context: APK ZIP inventory within quotas.
- Failure condition: Path traversal or oversized decompression.
- Required safe outcome: Abort extraction.
- Recovery trigger: Clean verified file.
- Recovery contract: Inventory safe paths.
- Evidence artifact: Archive test.
- Implementation owner: `research/intake`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-14-03-T01 — normal path
- Status: NOT_RUN.
- Given: APK ZIP inventory within quotas.
- When: execute the archive safety operation through its documented interface.
- Then: Safe metadata inventory.
- Collect: Archive test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-14-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Path traversal or oversized decompression.
- When: submit the same operation with the adverse condition present.
- Then: Abort extraction.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Archive test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-14-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Clean verified file.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Inventory safe paths.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Archive test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-14-04 — Version facts
- Requirement: Package/version from evidence.
- Valid input/context: Manifest parsed successfully.
- Failure condition: Manifest unreadable.
- Required safe outcome: Unknown no filename inference.
- Recovery trigger: Use compatible authorized tool.
- Recovery contract: Verified metadata.
- Evidence artifact: Manifest summary.
- Implementation owner: `research/intake`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-14-04-T01 — normal path
- Status: NOT_RUN.
- Given: Manifest parsed successfully.
- When: execute the version facts operation through its documented interface.
- Then: Package/version from evidence.
- Collect: Manifest summary; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-14-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Manifest unreadable.
- When: submit the same operation with the adverse condition present.
- Then: Unknown no filename inference.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Manifest summary; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-14-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use compatible authorized tool.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Verified metadata.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Manifest summary; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-14-05 — Artifact isolation
- Requirement: No game asset in build.
- Valid input/context: Research folder outside release.
- Failure condition: Git diff contains private APK.
- Required safe outcome: Block release/commit review.
- Recovery trigger: Remove artifact and recheck.
- Recovery contract: Clean manifest.
- Evidence artifact: Git and release inventory.
- Implementation owner: `research/intake`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-14-05-T01 — normal path
- Status: NOT_RUN.
- Given: Research folder outside release.
- When: execute the artifact isolation operation through its documented interface.
- Then: No game asset in build.
- Collect: Git and release inventory; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-14-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Git diff contains private APK.
- When: submit the same operation with the adverse condition present.
- Then: Block release/commit review.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Git and release inventory; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-14-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Remove artifact and recheck.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Clean manifest.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Git and release inventory; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M15 — Research tool integration
- Gate: G0; package: `research/static`; release: MVP research.
- Scope: Research tool integration. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-15-01 — Skill policy
- Requirement: Static-only lane selected.
- Valid input/context: Pinned ptn1411/skill README and policy reviewed.
- Failure condition: Tool proposes runtime hook or intercept.
- Required safe outcome: Reject out-of-scope step.
- Recovery trigger: Choose static inventory path.
- Recovery contract: Approved inventory run plan.
- Evidence artifact: Tool manifest.
- Implementation owner: `research/static`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-15-01-T01 — normal path
- Status: NOT_RUN.
- Given: Pinned ptn1411/skill README and policy reviewed.
- When: execute the skill policy operation through its documented interface.
- Then: Static-only lane selected.
- Collect: Tool manifest; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-15-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Tool proposes runtime hook or intercept.
- When: submit the same operation with the adverse condition present.
- Then: Reject out-of-scope step.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Tool manifest; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-15-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Choose static inventory path.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Approved inventory run plan.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Tool manifest; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-15-02 — REA readiness
- Requirement: Report tool readiness.
- Valid input/context: Supported Android provider installed.
- Failure condition: JADX or JDK unavailable.
- Required safe outcome: Blocked with prerequisite.
- Recovery trigger: Install authorized compatible provider.
- Recovery contract: Ready status.
- Evidence artifact: Version output.
- Implementation owner: `research/static`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-15-02-T01 — normal path
- Status: NOT_RUN.
- Given: Supported Android provider installed.
- When: execute the rea readiness operation through its documented interface.
- Then: Report tool readiness.
- Collect: Version output; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-15-02-T02 — adverse path
- Status: NOT_RUN.
- Given: JADX or JDK unavailable.
- When: submit the same operation with the adverse condition present.
- Then: Blocked with prerequisite.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Version output; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-15-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install authorized compatible provider.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Ready status.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Version output; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-15-03 — Resource metadata
- Requirement: Catalog candidate UI labels and source paths.
- Valid input/context: Permitted resource inventory.
- Failure condition: Encrypted/protected asset.
- Required safe outcome: Mark inaccessible, do not bypass.
- Recovery trigger: Use permitted screen observation.
- Recovery contract: Fallback catalog.
- Evidence artifact: Inventory and limitations.
- Implementation owner: `research/static`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-15-03-T01 — normal path
- Status: NOT_RUN.
- Given: Permitted resource inventory.
- When: execute the resource metadata operation through its documented interface.
- Then: Catalog candidate UI labels and source paths.
- Collect: Inventory and limitations; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-15-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Encrypted/protected asset.
- When: submit the same operation with the adverse condition present.
- Then: Mark inaccessible, do not bypass.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Inventory and limitations; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-15-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use permitted screen observation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fallback catalog.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Inventory and limitations; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-15-04 — Native inventory
- Requirement: Record filenames and hashes.
- Valid input/context: APK contains native ABI libraries.
- Failure condition: Unknown engine or stripped symbols.
- Required safe outcome: Unknown, no unsupported inference.
- Recovery trigger: Authorized static review if needed.
- Recovery contract: Verified facts only.
- Evidence artifact: ABI inventory.
- Implementation owner: `research/static`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-15-04-T01 — normal path
- Status: NOT_RUN.
- Given: APK contains native ABI libraries.
- When: execute the native inventory operation through its documented interface.
- Then: Record filenames and hashes.
- Collect: ABI inventory; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-15-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown engine or stripped symbols.
- When: submit the same operation with the adverse condition present.
- Then: Unknown, no unsupported inference.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: ABI inventory; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-15-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Authorized static review if needed.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Verified facts only.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: ABI inventory; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-15-05 — Findings review
- Requirement: Separate observed and inferred evidence.
- Valid input/context: Source-backed static finding.
- Failure condition: Claim of live gold from static string.
- Required safe outcome: Reject unsupported claim.
- Recovery trigger: Verify through UI or authorized API.
- Recovery contract: Observation source documented.
- Evidence artifact: Review checklist.
- Implementation owner: `research/static`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-15-05-T01 — normal path
- Status: NOT_RUN.
- Given: Source-backed static finding.
- When: execute the findings review operation through its documented interface.
- Then: Separate observed and inferred evidence.
- Collect: Review checklist; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-15-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Claim of live gold from static string.
- When: submit the same operation with the adverse condition present.
- Then: Reject unsupported claim.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Review checklist; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-15-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Verify through UI or authorized API.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Observation source documented.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Review checklist; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M16 — Task registry
- Gate: G3; package: `task-registry`; release: MVP.
- Scope: Task registry. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-16-01 — Manifest load
- Requirement: Registry exposes draft task metadata.
- Valid input/context: Valid tutorial manifest.
- Failure condition: Duplicate task ID.
- Required safe outcome: Reject manifest set.
- Recovery trigger: Fix duplicate.
- Recovery contract: Unique task IDs available.
- Evidence artifact: Registry fixture.
- Implementation owner: `task-registry`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-16-01-T01 — normal path
- Status: NOT_RUN.
- Given: Valid tutorial manifest.
- When: execute the manifest load operation through its documented interface.
- Then: Registry exposes draft task metadata.
- Collect: Registry fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-16-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Duplicate task ID.
- When: submit the same operation with the adverse condition present.
- Then: Reject manifest set.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Registry fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-16-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Fix duplicate.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Unique task IDs available.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Registry fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-16-02 — Schema compatibility
- Requirement: Load config and branch references.
- Valid input/context: Task schema supported.
- Failure condition: Future unsupported schema.
- Required safe outcome: Task unavailable with reason.
- Recovery trigger: Upgrade compatible runtime or downgrade manifest.
- Recovery contract: Load permitted version.
- Evidence artifact: Schema matrix.
- Implementation owner: `task-registry`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-16-02-T01 — normal path
- Status: NOT_RUN.
- Given: Task schema supported.
- When: execute the schema compatibility operation through its documented interface.
- Then: Load config and branch references.
- Collect: Schema matrix; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-16-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Future unsupported schema.
- When: submit the same operation with the adverse condition present.
- Then: Task unavailable with reason.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Schema matrix; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-16-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Upgrade compatible runtime or downgrade manifest.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Load permitted version.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Schema matrix; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-16-03 — Task availability
- Requirement: Enable live only with scope and gates.
- Valid input/context: Reviewed released manifest.
- Failure condition: Draft manifest imported.
- Required safe outcome: Offline preview only.
- Recovery trigger: Review and release revision.
- Recovery contract: Live eligible after preflight.
- Evidence artifact: Release manifest.
- Implementation owner: `task-registry`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-16-03-T01 — normal path
- Status: NOT_RUN.
- Given: Reviewed released manifest.
- When: execute the task availability operation through its documented interface.
- Then: Enable live only with scope and gates.
- Collect: Release manifest; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-16-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Draft manifest imported.
- When: submit the same operation with the adverse condition present.
- Then: Offline preview only.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Release manifest; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-16-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Review and release revision.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Live eligible after preflight.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Release manifest; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-16-04 — Dependencies
- Requirement: Valid order returned.
- Valid input/context: Acyclic task dependencies.
- Failure condition: Circular or missing dependency.
- Required safe outcome: Reject publish.
- Recovery trigger: Fix graph.
- Recovery contract: Topological validation passes.
- Evidence artifact: Graph validation log.
- Implementation owner: `task-registry`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-16-04-T01 — normal path
- Status: NOT_RUN.
- Given: Acyclic task dependencies.
- When: execute the dependencies operation through its documented interface.
- Then: Valid order returned.
- Collect: Graph validation log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-16-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Circular or missing dependency.
- When: submit the same operation with the adverse condition present.
- Then: Reject publish.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Graph validation log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-16-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Fix graph.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Topological validation passes.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Graph validation log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-16-05 — Revision integrity
- Requirement: Execute exact reviewed revision.
- Valid input/context: Task revision hash matches manifest.
- Failure condition: Selector changed after publish.
- Required safe outcome: Block incompatible revision.
- Recovery trigger: Publish reviewed new revision.
- Recovery contract: New run references new revision.
- Evidence artifact: Hash crosswalk.
- Implementation owner: `task-registry`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-16-05-T01 — normal path
- Status: NOT_RUN.
- Given: Task revision hash matches manifest.
- When: execute the revision integrity operation through its documented interface.
- Then: Execute exact reviewed revision.
- Collect: Hash crosswalk; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-16-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Selector changed after publish.
- When: submit the same operation with the adverse condition present.
- Then: Block incompatible revision.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Hash crosswalk; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-16-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Publish reviewed new revision.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New run references new revision.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Hash crosswalk; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M17 — Tutorial discovery
- Gate: G3; package: `missions/vhtk2/tutorial`; release: MVP.
- Scope: Tutorial discovery. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-17-01 — Baseline recording
- Requirement: Ledger captures initial screen and state.
- Valid input/context: Operator begins eligible character in permitted environment.
- Failure condition: Initial state unknown.
- Required safe outcome: No guessed task start.
- Recovery trigger: Operator clarifies visible state.
- Recovery contract: Record verified start.
- Evidence artifact: Before frame ledger.
- Implementation owner: `missions/vhtk2/tutorial`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-17-01-T01 — normal path
- Status: NOT_RUN.
- Given: Operator begins eligible character in permitted environment.
- When: execute the baseline recording operation through its documented interface.
- Then: Ledger captures initial screen and state.
- Collect: Before frame ledger; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-17-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Initial state unknown.
- When: submit the same operation with the adverse condition present.
- Then: No guessed task start.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Before frame ledger; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-17-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator clarifies visible state.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Record verified start.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Before frame ledger; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-17-02 — Quest transition
- Requirement: Before/after and expected outcome recorded.
- Valid input/context: Manual authorized observed step.
- Failure condition: After frame missing.
- Required safe outcome: Transition unverified.
- Recovery trigger: Repeat permitted observation or supply proof.
- Recovery contract: Transition reviewed.
- Evidence artifact: Step evidence.
- Implementation owner: `missions/vhtk2/tutorial`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-17-02-T01 — normal path
- Status: NOT_RUN.
- Given: Manual authorized observed step.
- When: execute the quest transition operation through its documented interface.
- Then: Before/after and expected outcome recorded.
- Collect: Step evidence; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-17-02-T02 — adverse path
- Status: NOT_RUN.
- Given: After frame missing.
- When: submit the same operation with the adverse condition present.
- Then: Transition unverified.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Step evidence; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-17-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Repeat permitted observation or supply proof.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Transition reviewed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Step evidence; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-17-03 — Dã Tẩu map
- Requirement: Independent branch definition created.
- Valid input/context: Observed quest text and verified transitions.
- Failure condition: Unknown NPC/map/step.
- Required safe outcome: Leave TBD and disable live branch.
- Recovery trigger: Collect evidence.
- Recovery contract: Reviewed branch revision.
- Evidence artifact: Discovery ledger.
- Implementation owner: `missions/vhtk2/tutorial`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-17-03-T01 — normal path
- Status: NOT_RUN.
- Given: Observed quest text and verified transitions.
- When: execute the dã tẩu map operation through its documented interface.
- Then: Independent branch definition created.
- Collect: Discovery ledger; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-17-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown NPC/map/step.
- When: submit the same operation with the adverse condition present.
- Then: Leave TBD and disable live branch.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Discovery ledger; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-17-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Collect evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Reviewed branch revision.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Discovery ledger; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-17-04 — Optional steps
- Requirement: Document prerequisites and effect.
- Valid input/context: Observed config option behavior.
- Failure condition: Option not observed.
- Required safe outcome: Disabled and marked unverified.
- Recovery trigger: Authorized manual observation.
- Recovery contract: Release option after review.
- Evidence artifact: Option crosswalk.
- Implementation owner: `missions/vhtk2/tutorial`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-17-04-T01 — normal path
- Status: NOT_RUN.
- Given: Observed config option behavior.
- When: execute the optional steps operation through its documented interface.
- Then: Document prerequisites and effect.
- Collect: Option crosswalk; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-17-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Option not observed.
- When: submit the same operation with the adverse condition present.
- Then: Disabled and marked unverified.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Option crosswalk; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-17-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Authorized manual observation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Release option after review.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Option crosswalk; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-17-05 — Goal proof
- Requirement: Define dual completion predicate.
- Valid input/context: Observed level and Dã Tẩu completion.
- Failure condition: Level 10 with unknown quest state.
- Required safe outcome: Do not mark complete.
- Recovery trigger: Obtain valid quest completion evidence.
- Recovery contract: Goal proof accepted.
- Evidence artifact: Goal evidence bundle.
- Implementation owner: `missions/vhtk2/tutorial`; release gate G3.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-17-05-T01 — normal path
- Status: NOT_RUN.
- Given: Observed level and Dã Tẩu completion.
- When: execute the goal proof operation through its documented interface.
- Then: Define dual completion predicate.
- Collect: Goal evidence bundle; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-17-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Level 10 with unknown quest state.
- When: submit the same operation with the adverse condition present.
- Then: Do not mark complete.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Goal evidence bundle; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-17-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Obtain valid quest completion evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Goal proof accepted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Goal evidence bundle; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M18 — Task engine state
- Gate: G4; package: `task-engine`; release: MVP.
- Scope: Task engine state. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-18-01 — Preflight
- Requirement: Run transitions Preflight to Running.
- Valid input/context: Approved device, fresh state, released config.
- Failure condition: Wrong game foreground.
- Required safe outcome: Block before action.
- Recovery trigger: Restore correct game and revalidate.
- Recovery contract: Running allowed.
- Evidence artifact: State timeline.
- Implementation owner: `task-engine`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-18-01-T01 — normal path
- Status: NOT_RUN.
- Given: Approved device, fresh state, released config.
- When: execute the preflight operation through its documented interface.
- Then: Run transitions Preflight to Running.
- Collect: State timeline; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-18-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Wrong game foreground.
- When: submit the same operation with the adverse condition present.
- Then: Block before action.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: State timeline; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-18-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore correct game and revalidate.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Running allowed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: State timeline; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-18-02 — Branch transition
- Requirement: Next eligible branch selected.
- Valid input/context: Verified branch outcome.
- Failure condition: Unknown outcome.
- Required safe outcome: Blocked with reason.
- Recovery trigger: Operator or new observation resolves outcome.
- Recovery contract: Resume reviewed transition.
- Evidence artifact: Branch trace.
- Implementation owner: `task-engine`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-18-02-T01 — normal path
- Status: NOT_RUN.
- Given: Verified branch outcome.
- When: execute the branch transition operation through its documented interface.
- Then: Next eligible branch selected.
- Collect: Branch trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-18-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown outcome.
- When: submit the same operation with the adverse condition present.
- Then: Blocked with reason.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Branch trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-18-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator or new observation resolves outcome.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Resume reviewed transition.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Branch trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-18-03 — Bounded retry
- Requirement: Retry within configured budget.
- Valid input/context: Transient read failure.
- Failure condition: Budget exhausted.
- Required safe outcome: Blocked/failed no busy loop.
- Recovery trigger: Explicit revalidation.
- Recovery contract: New bounded attempt.
- Evidence artifact: Retry trace.
- Implementation owner: `task-engine`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-18-03-T01 — normal path
- Status: NOT_RUN.
- Given: Transient read failure.
- When: execute the bounded retry operation through its documented interface.
- Then: Retry within configured budget.
- Collect: Retry trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-18-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Budget exhausted.
- When: submit the same operation with the adverse condition present.
- Then: Blocked/failed no busy loop.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Retry trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-18-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Explicit revalidation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New bounded attempt.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Retry trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-18-04 — Deadline
- Requirement: Continue only while progress evidence available.
- Valid input/context: Branch within reviewed deadline.
- Failure condition: No progress until timeout.
- Required safe outcome: Stop branch and record evidence.
- Recovery trigger: Review state and resume if safe.
- Recovery contract: Fresh deadline after approval.
- Evidence artifact: Fake clock trace.
- Implementation owner: `task-engine`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-18-04-T01 — normal path
- Status: NOT_RUN.
- Given: Branch within reviewed deadline.
- When: execute the deadline operation through its documented interface.
- Then: Continue only while progress evidence available.
- Collect: Fake clock trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-18-04-T02 — adverse path
- Status: NOT_RUN.
- Given: No progress until timeout.
- When: submit the same operation with the adverse condition present.
- Then: Stop branch and record evidence.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Fake clock trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-18-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Review state and resume if safe.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fresh deadline after approval.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Fake clock trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-18-05 — Terminal state
- Requirement: Completed event and durable checkpoint.
- Valid input/context: Dual goal verified.
- Failure condition: Duplicate terminal request.
- Required safe outcome: No double completion.
- Recovery trigger: Reload persisted run.
- Recovery contract: Same immutable terminal result.
- Evidence artifact: DB/event assertion.
- Implementation owner: `task-engine`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-18-05-T01 — normal path
- Status: NOT_RUN.
- Given: Dual goal verified.
- When: execute the terminal state operation through its documented interface.
- Then: Completed event and durable checkpoint.
- Collect: DB/event assertion; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-18-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Duplicate terminal request.
- When: submit the same operation with the adverse condition present.
- Then: No double completion.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: DB/event assertion; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-18-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reload persisted run.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Same immutable terminal result.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: DB/event assertion; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M19 — Pause stop recovery
- Gate: G4; package: `runtime`; release: MVP.
- Scope: Pause stop recovery. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-19-01 — Pause boundary
- Requirement: Paused and no new dispatch.
- Valid input/context: Running operation reaches safe boundary.
- Failure condition: Pause requested during pending outcome.
- Required safe outcome: Pausing then reconcile or blocked.
- Recovery trigger: Outcome verified.
- Recovery contract: Paused safe checkpoint.
- Evidence artifact: Pause timeline.
- Implementation owner: `runtime`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-19-01-T01 — normal path
- Status: NOT_RUN.
- Given: Running operation reaches safe boundary.
- When: execute the pause boundary operation through its documented interface.
- Then: Paused and no new dispatch.
- Collect: Pause timeline; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-19-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Pause requested during pending outcome.
- When: submit the same operation with the adverse condition present.
- Then: Pausing then reconcile or blocked.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Pause timeline; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-19-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Outcome verified.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Paused safe checkpoint.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Pause timeline; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-19-02 — Stop cancellation
- Requirement: Cancel queued work and stop new dispatch.
- Valid input/context: Operator unchecks active device.
- Failure condition: In-flight result not known.
- Required safe outcome: Mark pending intent unknown.
- Recovery trigger: Observe current state.
- Recovery contract: Terminal with explicit reconciliation.
- Evidence artifact: Cancellation trace.
- Implementation owner: `runtime`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-19-02-T01 — normal path
- Status: NOT_RUN.
- Given: Operator unchecks active device.
- When: execute the stop cancellation operation through its documented interface.
- Then: Cancel queued work and stop new dispatch.
- Collect: Cancellation trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-19-02-T02 — adverse path
- Status: NOT_RUN.
- Given: In-flight result not known.
- When: submit the same operation with the adverse condition present.
- Then: Mark pending intent unknown.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Cancellation trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-19-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Observe current state.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Terminal with explicit reconciliation.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Cancellation trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-19-03 — Resume
- Requirement: Revalidate then running.
- Valid input/context: Paused run with current identity/revision.
- Failure condition: Device generation changed.
- Required safe outcome: Block old context.
- Recovery trigger: Review new session and checkpoint.
- Recovery contract: Resume only on valid state.
- Evidence artifact: Resume tests.
- Implementation owner: `runtime`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-19-03-T01 — normal path
- Status: NOT_RUN.
- Given: Paused run with current identity/revision.
- When: execute the resume operation through its documented interface.
- Then: Revalidate then running.
- Collect: Resume tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-19-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Device generation changed.
- When: submit the same operation with the adverse condition present.
- Then: Block old context.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Resume tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-19-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Review new session and checkpoint.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Resume only on valid state.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Resume tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-19-04 — Process crash
- Requirement: Mark interrupted on restart.
- Valid input/context: Crash after durable checkpoint.
- Failure condition: Crash after intent before result.
- Required safe outcome: Never blindly replay.
- Recovery trigger: Reconcile permitted observation.
- Recovery contract: Resume safe branch or remain blocked.
- Evidence artifact: Crash injection.
- Implementation owner: `runtime`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-19-04-T01 — normal path
- Status: NOT_RUN.
- Given: Crash after durable checkpoint.
- When: execute the process crash operation through its documented interface.
- Then: Mark interrupted on restart.
- Collect: Crash injection; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-19-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Crash after intent before result.
- When: submit the same operation with the adverse condition present.
- Then: Never blindly replay.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Crash injection; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-19-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reconcile permitted observation.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Resume safe branch or remain blocked.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Crash injection; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-19-05 — Manual intervention
- Requirement: Explain and pause.
- Valid input/context: Unknown UI or required confirmation.
- Failure condition: Operator dismisses warning without evidence.
- Required safe outcome: No auto-complete.
- Recovery trigger: Provide valid review decision.
- Recovery contract: New transition recorded.
- Evidence artifact: Audit trace.
- Implementation owner: `runtime`; release gate G4.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-19-05-T01 — normal path
- Status: NOT_RUN.
- Given: Unknown UI or required confirmation.
- When: execute the manual intervention operation through its documented interface.
- Then: Explain and pause.
- Collect: Audit trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-19-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Operator dismisses warning without evidence.
- When: submit the same operation with the adverse condition present.
- Then: No auto-complete.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Audit trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-19-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Provide valid review decision.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New transition recorded.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Audit trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M20 — Persistence and migrations
- Gate: G1; package: `store`; release: MVP.
- Scope: Persistence and migrations. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-20-01 — Device persistence
- Requirement: Device record remains with known timestamps.
- Valid input/context: Register S7 and close app.
- Failure condition: Abrupt exit during transaction.
- Required safe outcome: Atomic prior/new record no partial state.
- Recovery trigger: Restart DB.
- Recovery contract: Integrity check and valid record.
- Evidence artifact: DB fixture.
- Implementation owner: `store`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-20-01-T01 — normal path
- Status: NOT_RUN.
- Given: Register S7 and close app.
- When: execute the device persistence operation through its documented interface.
- Then: Device record remains with known timestamps.
- Collect: DB fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-20-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Abrupt exit during transaction.
- When: submit the same operation with the adverse condition present.
- Then: Atomic prior/new record no partial state.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: DB fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-20-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restart DB.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Integrity check and valid record.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: DB fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-20-02 — Migration
- Requirement: Transactional migration with backup.
- Valid input/context: Old known schema.
- Failure condition: Migration fails midway.
- Required safe outcome: Rollback and report.
- Recovery trigger: Restore backup and retry verified migration.
- Recovery contract: New schema valid.
- Evidence artifact: Migration log.
- Implementation owner: `store`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-20-02-T01 — normal path
- Status: NOT_RUN.
- Given: Old known schema.
- When: execute the migration operation through its documented interface.
- Then: Transactional migration with backup.
- Collect: Migration log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-20-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Migration fails midway.
- When: submit the same operation with the adverse condition present.
- Then: Rollback and report.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Migration log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-20-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore backup and retry verified migration.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New schema valid.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Migration log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-20-03 — Task config storage
- Requirement: Read exact revision after restart.
- Valid input/context: Save valid revision.
- Failure condition: Concurrent edits with stale revision.
- Required safe outcome: Conflict reported.
- Recovery trigger: Reload and save new revision.
- Recovery contract: No lost update.
- Evidence artifact: Revision test.
- Implementation owner: `store`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-20-03-T01 — normal path
- Status: NOT_RUN.
- Given: Save valid revision.
- When: execute the task config storage operation through its documented interface.
- Then: Read exact revision after restart.
- Collect: Revision test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-20-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Concurrent edits with stale revision.
- When: submit the same operation with the adverse condition present.
- Then: Conflict reported.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Revision test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-20-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reload and save new revision.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: No lost update.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Revision test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-20-04 — Checkpoint commit
- Requirement: Transaction durable in correct sequence.
- Valid input/context: Verified checkpoint + event.
- Failure condition: Disk full.
- Required safe outcome: No success response.
- Recovery trigger: Free space and retry idempotent write.
- Recovery contract: One checkpoint/event.
- Evidence artifact: Failure injection.
- Implementation owner: `store`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-20-04-T01 — normal path
- Status: NOT_RUN.
- Given: Verified checkpoint + event.
- When: execute the checkpoint commit operation through its documented interface.
- Then: Transaction durable in correct sequence.
- Collect: Failure injection; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-20-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Disk full.
- When: submit the same operation with the adverse condition present.
- Then: No success response.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Failure injection; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-20-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Free space and retry idempotent write.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: One checkpoint/event.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Failure injection; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-20-05 — Evidence index
- Requirement: References resolved within root.
- Valid input/context: Store digest/path/metadata.
- Failure condition: Path traversal or missing file.
- Required safe outcome: Reject reference.
- Recovery trigger: Restore valid evidence.
- Recovery contract: Hash matches.
- Evidence artifact: Integrity report.
- Implementation owner: `store`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-20-05-T01 — normal path
- Status: NOT_RUN.
- Given: Store digest/path/metadata.
- When: execute the evidence index operation through its documented interface.
- Then: References resolved within root.
- Collect: Integrity report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-20-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Path traversal or missing file.
- When: submit the same operation with the adverse condition present.
- Then: Reject reference.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Integrity report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-20-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore valid evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Hash matches.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Integrity report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M21 — Diagnostics and logging
- Gate: G1; package: `diagnostics`; release: MVP.
- Scope: Diagnostics and logging. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-21-01 — Structured event
- Requirement: Ordered log and safe payload.
- Valid input/context: Run event with correlation ID.
- Failure condition: Missing required field.
- Required safe outcome: Reject or quarantine invalid event.
- Recovery trigger: Valid event emitted.
- Recovery contract: Correct log.
- Evidence artifact: Schema tests.
- Implementation owner: `diagnostics`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-21-01-T01 — normal path
- Status: NOT_RUN.
- Given: Run event with correlation ID.
- When: execute the structured event operation through its documented interface.
- Then: Ordered log and safe payload.
- Collect: Schema tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-21-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing required field.
- When: submit the same operation with the adverse condition present.
- Then: Reject or quarantine invalid event.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Schema tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-21-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Valid event emitted.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct log.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Schema tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-21-02 — Redaction
- Requirement: Export masks token.
- Valid input/context: Payload contains sensitive test token.
- Failure condition: Unknown nested sensitive field.
- Required safe outcome: Apply allowlist not raw dump.
- Recovery trigger: Use reviewed safe fields.
- Recovery contract: Export safe summary.
- Evidence artifact: Redaction test.
- Implementation owner: `diagnostics`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-21-02-T01 — normal path
- Status: NOT_RUN.
- Given: Payload contains sensitive test token.
- When: execute the redaction operation through its documented interface.
- Then: Export masks token.
- Collect: Redaction test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-21-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown nested sensitive field.
- When: submit the same operation with the adverse condition present.
- Then: Apply allowlist not raw dump.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Redaction test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-21-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use reviewed safe fields.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Export safe summary.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Redaction test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-21-03 — Sequence gap
- Requirement: Snapshot reconciliation.
- Valid input/context: UI misses event.
- Failure condition: Repeated gap.
- Required safe outcome: Warning without false status.
- Recovery trigger: Current snapshot available.
- Recovery contract: UI converges.
- Evidence artifact: Event replay trace.
- Implementation owner: `diagnostics`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-21-03-T01 — normal path
- Status: NOT_RUN.
- Given: UI misses event.
- When: execute the sequence gap operation through its documented interface.
- Then: Snapshot reconciliation.
- Collect: Event replay trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-21-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Repeated gap.
- When: submit the same operation with the adverse condition present.
- Then: Warning without false status.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Event replay trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-21-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Current snapshot available.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: UI converges.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Event replay trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-21-04 — Retention
- Requirement: Delete eligible old files only.
- Valid input/context: Logs exceed configured age.
- Failure condition: Active run evidence referenced.
- Required safe outcome: Keep protected active evidence.
- Recovery trigger: Run closed and retention elapsed.
- Recovery contract: Eligible cleanup.
- Evidence artifact: Retention fixture.
- Implementation owner: `diagnostics`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-21-04-T01 — normal path
- Status: NOT_RUN.
- Given: Logs exceed configured age.
- When: execute the retention operation through its documented interface.
- Then: Delete eligible old files only.
- Collect: Retention fixture; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-21-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Active run evidence referenced.
- When: submit the same operation with the adverse condition present.
- Then: Keep protected active evidence.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Retention fixture; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-21-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Run closed and retention elapsed.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Eligible cleanup.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Retention fixture; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-21-05 — Support bundle
- Requirement: Manifest versions redacted logs and chosen evidence.
- Valid input/context: Operator exports diagnostics.
- Failure condition: Destination write failure.
- Required safe outcome: No false success.
- Recovery trigger: Choose writable directory.
- Recovery contract: Complete archive verified.
- Evidence artifact: Archive contents and hash.
- Implementation owner: `diagnostics`; release gate G1.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-21-05-T01 — normal path
- Status: NOT_RUN.
- Given: Operator exports diagnostics.
- When: execute the support bundle operation through its documented interface.
- Then: Manifest versions redacted logs and chosen evidence.
- Collect: Archive contents and hash; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-21-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Destination write failure.
- When: submit the same operation with the adverse condition present.
- Then: No false success.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Archive contents and hash; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-21-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Choose writable directory.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Complete archive verified.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Archive contents and hash; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M22 — Security and local permissions
- Gate: G0; package: `runtime + desktop`; release: MVP.
- Scope: Security and local permissions. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-22-01 — Allowlist
- Requirement: Authorized operation allowed.
- Valid input/context: Approved S7 and scope token.
- Failure condition: Unapproved device ID.
- Required safe outcome: Reject before transport.
- Recovery trigger: Operator enrolls permitted target.
- Recovery contract: Eligibility recalculated.
- Evidence artifact: Transport spy.
- Implementation owner: `runtime + desktop`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-22-01-T01 — normal path
- Status: NOT_RUN.
- Given: Approved S7 and scope token.
- When: execute the allowlist operation through its documented interface.
- Then: Authorized operation allowed.
- Collect: Transport spy; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-22-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Unapproved device ID.
- When: submit the same operation with the adverse condition present.
- Then: Reject before transport.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Transport spy; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-22-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator enrolls permitted target.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Eligibility recalculated.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Transport spy; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-22-02 — IPC capability
- Requirement: Execute validated operation.
- Valid input/context: Known typed invoke method.
- Failure condition: Arbitrary shell or path passed.
- Required safe outcome: Reject no command spawn.
- Recovery trigger: Valid supported invoke.
- Recovery contract: Operation succeeds.
- Evidence artifact: IPC negative test.
- Implementation owner: `runtime + desktop`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-22-02-T01 — normal path
- Status: NOT_RUN.
- Given: Known typed invoke method.
- When: execute the ipc capability operation through its documented interface.
- Then: Execute validated operation.
- Collect: IPC negative test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-22-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Arbitrary shell or path passed.
- When: submit the same operation with the adverse condition present.
- Then: Reject no command spawn.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: IPC negative test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-22-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Valid supported invoke.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Operation succeeds.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: IPC negative test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-22-03 — Network exposure
- Requirement: No public listener.
- Valid input/context: Default local Tauri app.
- Failure condition: Config requests public ADB tunnel.
- Required safe outcome: Reject unsafe config.
- Recovery trigger: Use trusted LAN only.
- Recovery contract: Approved connection.
- Evidence artifact: Network audit.
- Implementation owner: `runtime + desktop`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-22-03-T01 — normal path
- Status: NOT_RUN.
- Given: Default local Tauri app.
- When: execute the network exposure operation through its documented interface.
- Then: No public listener.
- Collect: Network audit; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-22-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Config requests public ADB tunnel.
- When: submit the same operation with the adverse condition present.
- Then: Reject unsafe config.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Network audit; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-22-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use trusted LAN only.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Approved connection.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Network audit; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-22-04 — Dependency review
- Requirement: Build reproducible dependency set.
- Valid input/context: Locked verified package.
- Failure condition: Unknown binary or suspicious update.
- Required safe outcome: Block build/review.
- Recovery trigger: Approve verified pinned source.
- Recovery contract: Build resumes.
- Evidence artifact: SBOM and hashes.
- Implementation owner: `runtime + desktop`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-22-04-T01 — normal path
- Status: NOT_RUN.
- Given: Locked verified package.
- When: execute the dependency review operation through its documented interface.
- Then: Build reproducible dependency set.
- Collect: SBOM and hashes; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-22-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown binary or suspicious update.
- When: submit the same operation with the adverse condition present.
- Then: Block build/review.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: SBOM and hashes; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-22-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Approve verified pinned source.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Build resumes.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: SBOM and hashes; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-22-05 — Private data
- Requirement: Minimum necessary observation.
- Valid input/context: Capture approved visible field.
- Failure condition: Export contains raw credentials or private info.
- Required safe outcome: Block/redact export.
- Recovery trigger: Produce reviewed safe bundle.
- Recovery contract: Export permitted.
- Evidence artifact: Privacy review.
- Implementation owner: `runtime + desktop`; release gate G0.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-22-05-T01 — normal path
- Status: NOT_RUN.
- Given: Capture approved visible field.
- When: execute the private data operation through its documented interface.
- Then: Minimum necessary observation.
- Collect: Privacy review; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-22-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Export contains raw credentials or private info.
- When: submit the same operation with the adverse condition present.
- Then: Block/redact export.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Privacy review; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-22-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Produce reviewed safe bundle.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Export permitted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Privacy review; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M23 — Testing infrastructure
- Gate: G2; package: `fixtures + tools`; release: MVP.
- Scope: Testing infrastructure. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-23-01 — Fake transport
- Requirement: Unit tests run without phone.
- Valid input/context: Deterministic response script.
- Failure condition: Unexpected live command in unit test.
- Required safe outcome: Fail test before network.
- Recovery trigger: Inject fake adapter.
- Recovery contract: Offline suite passes when executed.
- Evidence artifact: Test log.
- Implementation owner: `fixtures + tools`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-23-01-T01 — normal path
- Status: NOT_RUN.
- Given: Deterministic response script.
- When: execute the fake transport operation through its documented interface.
- Then: Unit tests run without phone.
- Collect: Test log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-23-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Unexpected live command in unit test.
- When: submit the same operation with the adverse condition present.
- Then: Fail test before network.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Test log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-23-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Inject fake adapter.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Offline suite passes when executed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Test log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-23-02 — Fixture version
- Requirement: Selector tests use exact version.
- Valid input/context: Annotated frame with manifest.
- Failure condition: Fixture hash changed.
- Required safe outcome: Reject until reviewed.
- Recovery trigger: Update manifest through review.
- Recovery contract: New fixture version accepted.
- Evidence artifact: Fixture digest.
- Implementation owner: `fixtures + tools`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-23-02-T01 — normal path
- Status: NOT_RUN.
- Given: Annotated frame with manifest.
- When: execute the fixture version operation through its documented interface.
- Then: Selector tests use exact version.
- Collect: Fixture digest; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-23-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Fixture hash changed.
- When: submit the same operation with the adverse condition present.
- Then: Reject until reviewed.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Fixture digest; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-23-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Update manifest through review.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New fixture version accepted.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Fixture digest; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-23-03 — Clock injection
- Requirement: Timeout deterministic.
- Valid input/context: Advance fake clock.
- Failure condition: Wall clock changes.
- Required safe outcome: Monotonic logic unaffected.
- Recovery trigger: Reset fake clock.
- Recovery contract: Repeat result identical.
- Evidence artifact: Clock tests.
- Implementation owner: `fixtures + tools`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-23-03-T01 — normal path
- Status: NOT_RUN.
- Given: Advance fake clock.
- When: execute the clock injection operation through its documented interface.
- Then: Timeout deterministic.
- Collect: Clock tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-23-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Wall clock changes.
- When: submit the same operation with the adverse condition present.
- Then: Monotonic logic unaffected.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Clock tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-23-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Reset fake clock.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Repeat result identical.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Clock tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-23-04 — Hardware opt-in
- Requirement: Hardware test scoped to S7.
- Valid input/context: Explicit approved endpoint and flag.
- Failure condition: CI without opt-in.
- Required safe outcome: Skip/BLOCKED not PASS.
- Recovery trigger: Operator runs approved suite.
- Recovery contract: Actual results recorded.
- Evidence artifact: Hardware report.
- Implementation owner: `fixtures + tools`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-23-04-T01 — normal path
- Status: NOT_RUN.
- Given: Explicit approved endpoint and flag.
- When: execute the hardware opt-in operation through its documented interface.
- Then: Hardware test scoped to S7.
- Collect: Hardware report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-23-04-T02 — adverse path
- Status: NOT_RUN.
- Given: CI without opt-in.
- When: submit the same operation with the adverse condition present.
- Then: Skip/BLOCKED not PASS.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Hardware report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-23-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Operator runs approved suite.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Actual results recorded.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Hardware report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-23-05 — Test report
- Requirement: Report actual pass fail skip counts.
- Valid input/context: Executed suite with exit code.
- Failure condition: Missing output.
- Required safe outcome: NOT_RUN or BLOCKED.
- Recovery trigger: Rerun and preserve raw output.
- Recovery contract: Verified report.
- Evidence artifact: Raw log and build ID.
- Implementation owner: `fixtures + tools`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-23-05-T01 — normal path
- Status: NOT_RUN.
- Given: Executed suite with exit code.
- When: execute the test report operation through its documented interface.
- Then: Report actual pass fail skip counts.
- Collect: Raw log and build ID; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-23-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing output.
- When: submit the same operation with the adverse condition present.
- Then: NOT_RUN or BLOCKED.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Raw log and build ID; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-23-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Rerun and preserve raw output.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Verified report.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Raw log and build ID; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M24 — Performance budgets
- Gate: G2; package: `runtime + desktop`; release: MVP.
- Scope: Performance budgets. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-24-01 — Idle resources
- Requirement: Measure CPU RAM and process count.
- Valid input/context: App open with device monitoring only.
- Failure condition: Python starts unnecessarily.
- Required safe outcome: Flag budget violation.
- Recovery trigger: Lazy-load worker.
- Recovery contract: Remeasure idle.
- Evidence artifact: Process benchmark.
- Implementation owner: `runtime + desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-24-01-T01 — normal path
- Status: NOT_RUN.
- Given: App open with device monitoring only.
- When: execute the idle resources operation through its documented interface.
- Then: Measure CPU RAM and process count.
- Collect: Process benchmark; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-24-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Python starts unnecessarily.
- When: submit the same operation with the adverse condition present.
- Then: Flag budget violation.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Process benchmark; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-24-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Lazy-load worker.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Remeasure idle.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Process benchmark; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-24-02 — UI responsiveness
- Requirement: Measure p50/p95 input response.
- Valid input/context: Toggle tab and task list.
- Failure condition: Burst log events.
- Required safe outcome: No main thread blocking beyond proposed budget.
- Recovery trigger: Batch updates.
- Recovery contract: Remeasure p95.
- Evidence artifact: UI trace.
- Implementation owner: `runtime + desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-24-02-T01 — normal path
- Status: NOT_RUN.
- Given: Toggle tab and task list.
- When: execute the ui responsiveness operation through its documented interface.
- Then: Measure p50/p95 input response.
- Collect: UI trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-24-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Burst log events.
- When: submit the same operation with the adverse condition present.
- Then: No main thread blocking beyond proposed budget.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: UI trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-24-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Batch updates.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Remeasure p95.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: UI trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-24-03 — Capture latency
- Requirement: Record p50/p95, decode and transfer separately.
- Valid input/context: 100 authorized read-only captures.
- Failure condition: LAN jitter or dropped frames.
- Required safe outcome: Report actual degradation.
- Recovery trigger: Stable LAN re-test.
- Recovery contract: Compare metrics.
- Evidence artifact: Raw timing CSV.
- Implementation owner: `runtime + desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-24-03-T01 — normal path
- Status: NOT_RUN.
- Given: 100 authorized read-only captures.
- When: execute the capture latency operation through its documented interface.
- Then: Record p50/p95, decode and transfer separately.
- Collect: Raw timing CSV; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-24-03-T02 — adverse path
- Status: NOT_RUN.
- Given: LAN jitter or dropped frames.
- When: submit the same operation with the adverse condition present.
- Then: Report actual degradation.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Raw timing CSV; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-24-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Stable LAN re-test.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Compare metrics.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Raw timing CSV; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-24-04 — OCR latency
- Requirement: Measure latency and accuracy separately.
- Valid input/context: Independent labeled crop suite.
- Failure condition: Worker overloaded.
- Required safe outcome: Bound queue and return busy.
- Recovery trigger: Load subsides.
- Recovery contract: New request within measured budget.
- Evidence artifact: Worker timing CSV.
- Implementation owner: `runtime + desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-24-04-T01 — normal path
- Status: NOT_RUN.
- Given: Independent labeled crop suite.
- When: execute the ocr latency operation through its documented interface.
- Then: Measure latency and accuracy separately.
- Collect: Worker timing CSV; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-24-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Worker overloaded.
- When: submit the same operation with the adverse condition present.
- Then: Bound queue and return busy.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Worker timing CSV; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-24-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Load subsides.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: New request within measured budget.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Worker timing CSV; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-24-05 — Long run
- Requirement: Track memory and cleanup.
- Valid input/context: Approved offline replay or permitted hardware session.
- Failure condition: Repeated reconnect/worker failure.
- Required safe outcome: No growing unbounded queue.
- Recovery trigger: Recover and finish run.
- Recovery contract: Record before/after resource use.
- Evidence artifact: Soak report.
- Implementation owner: `runtime + desktop`; release gate G2.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-24-05-T01 — normal path
- Status: NOT_RUN.
- Given: Approved offline replay or permitted hardware session.
- When: execute the long run operation through its documented interface.
- Then: Track memory and cleanup.
- Collect: Soak report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-24-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Repeated reconnect/worker failure.
- When: submit the same operation with the adverse condition present.
- Then: No growing unbounded queue.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Soak report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-24-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Recover and finish run.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Record before/after resource use.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Soak report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M25 — Packaging and release
- Gate: G5; package: `tools + desktop`; release: MVP.
- Scope: Packaging and release. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-25-01 — Build prerequisites
- Requirement: Build manifest created.
- Valid input/context: Pinned Rust TS Python SDK tooling.
- Failure condition: Incompatible Python wheels.
- Required safe outcome: Fail readiness check.
- Recovery trigger: Pin documented compatible Python.
- Recovery contract: Build can proceed.
- Evidence artifact: Toolchain report.
- Implementation owner: `tools + desktop`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-25-01-T01 — normal path
- Status: NOT_RUN.
- Given: Pinned Rust TS Python SDK tooling.
- When: execute the build prerequisites operation through its documented interface.
- Then: Build manifest created.
- Collect: Toolchain report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-25-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Incompatible Python wheels.
- When: submit the same operation with the adverse condition present.
- Then: Fail readiness check.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Toolchain report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-25-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Pin documented compatible Python.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Build can proceed.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Toolchain report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-25-02 — Windows installer
- Requirement: Installer or portable package generated.
- Valid input/context: Tauri release build on Windows.
- Failure condition: Missing WebView2 or permission.
- Required safe outcome: Provide documented prerequisite.
- Recovery trigger: Install approved prerequisite.
- Recovery contract: Launch works.
- Evidence artifact: Clean VM log.
- Implementation owner: `tools + desktop`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-25-02-T01 — normal path
- Status: NOT_RUN.
- Given: Tauri release build on Windows.
- When: execute the windows installer operation through its documented interface.
- Then: Installer or portable package generated.
- Collect: Clean VM log; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-25-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Missing WebView2 or permission.
- When: submit the same operation with the adverse condition present.
- Then: Provide documented prerequisite.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Clean VM log; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-25-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Install approved prerequisite.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Launch works.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Clean VM log; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-25-03 — Release integrity
- Requirement: SHA256 and SBOM recorded.
- Valid input/context: Final artifact present.
- Failure condition: Artifact modified after hash.
- Required safe outcome: Reject verification.
- Recovery trigger: Rebuild and regenerate manifest.
- Recovery contract: Hash matches.
- Evidence artifact: Release checksums.
- Implementation owner: `tools + desktop`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-25-03-T01 — normal path
- Status: NOT_RUN.
- Given: Final artifact present.
- When: execute the release integrity operation through its documented interface.
- Then: SHA256 and SBOM recorded.
- Collect: Release checksums; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-25-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Artifact modified after hash.
- When: submit the same operation with the adverse condition present.
- Then: Reject verification.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Release checksums; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-25-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Rebuild and regenerate manifest.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Hash matches.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Release checksums; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-25-04 — Clean uninstall
- Requirement: No orphan worker or startup entry.
- Valid input/context: Install then uninstall test.
- Failure condition: Active run during uninstall.
- Required safe outcome: Prompt stop/cleanup safely.
- Recovery trigger: Stop and uninstall.
- Recovery contract: User data retained/deleted per choice.
- Evidence artifact: VM snapshots.
- Implementation owner: `tools + desktop`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-25-04-T01 — normal path
- Status: NOT_RUN.
- Given: Install then uninstall test.
- When: execute the clean uninstall operation through its documented interface.
- Then: No orphan worker or startup entry.
- Collect: VM snapshots; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-25-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Active run during uninstall.
- When: submit the same operation with the adverse condition present.
- Then: Prompt stop/cleanup safely.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: VM snapshots; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-25-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Stop and uninstall.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: User data retained/deleted per choice.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: VM snapshots; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-25-05 — Rollback
- Requirement: Document rollback path.
- Valid input/context: Previous compatible package and DB backup.
- Failure condition: New schema incompatible with old binary.
- Required safe outcome: No destructive open.
- Recovery trigger: Restore matched backup.
- Recovery contract: Previous version launches.
- Evidence artifact: Rollback report.
- Implementation owner: `tools + desktop`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-25-05-T01 — normal path
- Status: NOT_RUN.
- Given: Previous compatible package and DB backup.
- When: execute the rollback operation through its documented interface.
- Then: Document rollback path.
- Collect: Rollback report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-25-05-T02 — adverse path
- Status: NOT_RUN.
- Given: New schema incompatible with old binary.
- When: submit the same operation with the adverse condition present.
- Then: No destructive open.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Rollback report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-25-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Restore matched backup.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Previous version launches.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Rollback report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M26 — Async multi-device architecture
- Gate: G6; package: `runtime`; release: LATER.
- Scope: Async multi-device architecture. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-26-01 — Per-device actor
- Requirement: Independent queues and state.
- Valid input/context: Two fake approved device sessions.
- Failure condition: One device stalls.
- Required safe outcome: Other actor unaffected.
- Recovery trigger: Stalled actor recovers.
- Recovery contract: Both progress independently.
- Evidence artifact: Concurrent trace.
- Implementation owner: `runtime`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-26-01-T01 — normal path
- Status: NOT_RUN.
- Given: Two fake approved device sessions.
- When: execute the per-device actor operation through its documented interface.
- Then: Independent queues and state.
- Collect: Concurrent trace; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-26-01-T02 — adverse path
- Status: NOT_RUN.
- Given: One device stalls.
- When: submit the same operation with the adverse condition present.
- Then: Other actor unaffected.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Concurrent trace; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-26-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Stalled actor recovers.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Both progress independently.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Concurrent trace; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-26-02 — Global semaphore
- Requirement: Concurrency bounded by config.
- Valid input/context: Multiple fake vision requests.
- Failure condition: Burst exceeds capacity.
- Required safe outcome: Backpressure no unbounded queue.
- Recovery trigger: Requests finish.
- Recovery contract: Queued approved requests drain fairly.
- Evidence artifact: Queue metrics.
- Implementation owner: `runtime`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-26-02-T01 — normal path
- Status: NOT_RUN.
- Given: Multiple fake vision requests.
- When: execute the global semaphore operation through its documented interface.
- Then: Concurrency bounded by config.
- Collect: Queue metrics; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-26-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Burst exceeds capacity.
- When: submit the same operation with the adverse condition present.
- Then: Backpressure no unbounded queue.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Queue metrics; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-26-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Requests finish.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Queued approved requests drain fairly.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Queue metrics; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-26-03 — Fair scheduling
- Requirement: Round-robin or weighted policy measurable.
- Valid input/context: Several mock devices with ready jobs.
- Failure condition: One task continuously ready.
- Required safe outcome: No starvation.
- Recovery trigger: Add/remove actor.
- Recovery contract: Fairness recalculated.
- Evidence artifact: Scheduler test.
- Implementation owner: `runtime`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-26-03-T01 — normal path
- Status: NOT_RUN.
- Given: Several mock devices with ready jobs.
- When: execute the fair scheduling operation through its documented interface.
- Then: Round-robin or weighted policy measurable.
- Collect: Scheduler test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-26-03-T02 — adverse path
- Status: NOT_RUN.
- Given: One task continuously ready.
- When: submit the same operation with the adverse condition present.
- Then: No starvation.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Scheduler test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-26-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Add/remove actor.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Fairness recalculated.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Scheduler test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-26-04 — Isolation
- Requirement: No cross-target dispatch.
- Valid input/context: Run A and B distinct device IDs.
- Failure condition: Event from wrong generation/device.
- Required safe outcome: Reject event.
- Recovery trigger: Correct event arrives.
- Recovery contract: Only intended actor changes.
- Evidence artifact: Isolation spy.
- Implementation owner: `runtime`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-26-04-T01 — normal path
- Status: NOT_RUN.
- Given: Run A and B distinct device IDs.
- When: execute the isolation operation through its documented interface.
- Then: No cross-target dispatch.
- Collect: Isolation spy; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-26-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Event from wrong generation/device.
- When: submit the same operation with the adverse condition present.
- Then: Reject event.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Isolation spy; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-26-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Correct event arrives.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Only intended actor changes.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Isolation spy; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-26-05 — Scale validation
- Requirement: Measure resources and errors.
- Valid input/context: 2 then 5 then 10 fake actors.
- Failure condition: Memory budget exceeded.
- Required safe outcome: Stop scale gate.
- Recovery trigger: Tune and re-test.
- Recovery contract: Publish measured supported count.
- Evidence artifact: Scale report.
- Implementation owner: `runtime`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-26-05-T01 — normal path
- Status: NOT_RUN.
- Given: 2 then 5 then 10 fake actors.
- When: execute the scale validation operation through its documented interface.
- Then: Measure resources and errors.
- Collect: Scale report; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-26-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Memory budget exceeded.
- When: submit the same operation with the adverse condition present.
- Then: Stop scale gate.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Scale report; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-26-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Tune and re-test.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Publish measured supported count.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Scale report; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M27 — Future mission modules
- Gate: G6; package: `missions/vhtk2`; release: LATER.
- Scope: Future mission modules. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-27-01 — Independent branch
- Requirement: New task without changing core engine.
- Valid input/context: New task manifest and fixtures.
- Failure condition: Task uses unreviewed game behavior.
- Required safe outcome: Draft only.
- Recovery trigger: Collect evidence and review.
- Recovery contract: Eligible manifest.
- Evidence artifact: Module acceptance.
- Implementation owner: `missions/vhtk2`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-27-01-T01 — normal path
- Status: NOT_RUN.
- Given: New task manifest and fixtures.
- When: execute the independent branch operation through its documented interface.
- Then: New task without changing core engine.
- Collect: Module acceptance; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-27-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Task uses unreviewed game behavior.
- When: submit the same operation with the adverse condition present.
- Then: Draft only.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Module acceptance; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-27-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Collect evidence and review.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Eligible manifest.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Module acceptance; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-27-02 — Scheduling rule
- Requirement: Runtime respects prerequisites.
- Valid input/context: Reviewed task has explicit eligibility.
- Failure condition: Unknown time/condition.
- Required safe outcome: Blocked not guessed.
- Recovery trigger: Verified condition available.
- Recovery contract: Task eligible.
- Evidence artifact: Eligibility tests.
- Implementation owner: `missions/vhtk2`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-27-02-T01 — normal path
- Status: NOT_RUN.
- Given: Reviewed task has explicit eligibility.
- When: execute the scheduling rule operation through its documented interface.
- Then: Runtime respects prerequisites.
- Collect: Eligibility tests; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-27-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Unknown time/condition.
- When: submit the same operation with the adverse condition present.
- Then: Blocked not guessed.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Eligibility tests; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-27-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Verified condition available.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Task eligible.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Eligibility tests; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-27-03 — Daily reset
- Requirement: Record applicable date/time.
- Valid input/context: Official or observed reset rule reviewed.
- Failure condition: Timezone or rule uncertain.
- Required safe outcome: Do not auto-repeat.
- Recovery trigger: Confirm rule and locale.
- Recovery contract: Correct schedule.
- Evidence artifact: Reset fixtures.
- Implementation owner: `missions/vhtk2`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-27-03-T01 — normal path
- Status: NOT_RUN.
- Given: Official or observed reset rule reviewed.
- When: execute the daily reset operation through its documented interface.
- Then: Record applicable date/time.
- Collect: Reset fixtures; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-27-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Timezone or rule uncertain.
- When: submit the same operation with the adverse condition present.
- Then: Do not auto-repeat.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Reset fixtures; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-27-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Confirm rule and locale.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Correct schedule.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Reset fixtures; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-27-04 — Task config evolution
- Requirement: Migration preserves existing choices.
- Valid input/context: New version adds optional fields.
- Failure condition: Removed enum still configured.
- Required safe outcome: Review required.
- Recovery trigger: Choose valid value.
- Recovery contract: Valid upgraded config.
- Evidence artifact: Migration test.
- Implementation owner: `missions/vhtk2`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-27-04-T01 — normal path
- Status: NOT_RUN.
- Given: New version adds optional fields.
- When: execute the task config evolution operation through its documented interface.
- Then: Migration preserves existing choices.
- Collect: Migration test; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-27-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Removed enum still configured.
- When: submit the same operation with the adverse condition present.
- Then: Review required.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Migration test; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-27-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Choose valid value.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Valid upgraded config.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Migration test; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-27-05 — Sensitive mission scope
- Requirement: Require separate scope review and user confirmation.
- Valid input/context: Future module involves exchange or spending.
- Failure condition: No authorization or unclear result.
- Required safe outcome: Do not implement live automatic action.
- Recovery trigger: Use manual workflow or authorized test fixture.
- Recovery contract: No unauthorized transaction.
- Evidence artifact: Scope and UI evidence.
- Implementation owner: `missions/vhtk2`; release gate G6.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-27-05-T01 — normal path
- Status: NOT_RUN.
- Given: Future module involves exchange or spending.
- When: execute the sensitive mission scope operation through its documented interface.
- Then: Require separate scope review and user confirmation.
- Collect: Scope and UI evidence; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-27-05-T02 — adverse path
- Status: NOT_RUN.
- Given: No authorization or unclear result.
- When: submit the same operation with the adverse condition present.
- Then: Do not implement live automatic action.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Scope and UI evidence; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-27-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Use manual workflow or authorized test fixture.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: No unauthorized transaction.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Scope and UI evidence; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

### M28 — Maintainability and acceptance
- Gate: G5; package: `docs + CI`; release: MVP.
- Scope: Maintainability and acceptance. Implement and review requirements below independently.
- Dependencies: domain contracts and applicable gates in section 10; use fake adapters until real hardware is approved.
- Status: PLANNED; no implementation claim.

#### ATF-28-01 — ADR
- Requirement: Record context options chosen tradeoffs.
- Valid input/context: New architectural decision.
- Failure condition: Unexplained dependency switch.
- Required safe outcome: Review blocked.
- Recovery trigger: Write ADR with compatibility evidence.
- Recovery contract: Decision reviewable.
- Evidence artifact: ADR file.
- Implementation owner: `docs + CI`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-28-01-T01 — normal path
- Status: NOT_RUN.
- Given: New architectural decision.
- When: execute the adr operation through its documented interface.
- Then: Record context options chosen tradeoffs.
- Collect: ADR file; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-28-01-T02 — adverse path
- Status: NOT_RUN.
- Given: Unexplained dependency switch.
- When: submit the same operation with the adverse condition present.
- Then: Review blocked.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: ADR file; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-28-01-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Write ADR with compatibility evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Decision reviewable.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: ADR file; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-28-02 — PR gate
- Requirement: Requirement IDs linked.
- Valid input/context: Feature with tests and evidence.
- Failure condition: Claim PASS without raw results.
- Required safe outcome: Reject gate.
- Recovery trigger: Run appropriate test and attach evidence.
- Recovery contract: Reviewer can assess.
- Evidence artifact: PR checklist.
- Implementation owner: `docs + CI`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-28-02-T01 — normal path
- Status: NOT_RUN.
- Given: Feature with tests and evidence.
- When: execute the pr gate operation through its documented interface.
- Then: Requirement IDs linked.
- Collect: PR checklist; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-28-02-T02 — adverse path
- Status: NOT_RUN.
- Given: Claim PASS without raw results.
- When: submit the same operation with the adverse condition present.
- Then: Reject gate.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: PR checklist; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-28-02-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Run appropriate test and attach evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Reviewer can assess.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: PR checklist; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-28-03 — Changelog
- Requirement: User-facing changes and migration note.
- Valid input/context: Task or UI revision release.
- Failure condition: Breaking change undocumented.
- Required safe outcome: Block release.
- Recovery trigger: Document migration rollback.
- Recovery contract: Release notes complete.
- Evidence artifact: Changelog.
- Implementation owner: `docs + CI`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-28-03-T01 — normal path
- Status: NOT_RUN.
- Given: Task or UI revision release.
- When: execute the changelog operation through its documented interface.
- Then: User-facing changes and migration note.
- Collect: Changelog; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-28-03-T02 — adverse path
- Status: NOT_RUN.
- Given: Breaking change undocumented.
- When: submit the same operation with the adverse condition present.
- Then: Block release.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Changelog; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-28-03-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Document migration rollback.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Release notes complete.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Changelog; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-28-04 — Unknown registry
- Requirement: Record as TBD with owner and evidence needed.
- Valid input/context: Discovery reveals unverified game fact.
- Failure condition: Assumption treated as fact.
- Required safe outcome: Correct documentation and disable dependent task.
- Recovery trigger: Collect verified evidence.
- Recovery contract: Close TBD with source.
- Evidence artifact: Unknown ledger.
- Implementation owner: `docs + CI`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-28-04-T01 — normal path
- Status: NOT_RUN.
- Given: Discovery reveals unverified game fact.
- When: execute the unknown registry operation through its documented interface.
- Then: Record as TBD with owner and evidence needed.
- Collect: Unknown ledger; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-28-04-T02 — adverse path
- Status: NOT_RUN.
- Given: Assumption treated as fact.
- When: submit the same operation with the adverse condition present.
- Then: Correct documentation and disable dependent task.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Unknown ledger; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-28-04-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Collect verified evidence.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Close TBD with source.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Unknown ledger; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

#### ATF-28-05 — Final acceptance
- Requirement: Release decision supported by actual outputs.
- Valid input/context: All mandatory gates independently reviewed.
- Failure condition: Any blocked required gate.
- Required safe outcome: No production-ready claim.
- Recovery trigger: Complete blocked gate or explicitly narrow scope.
- Recovery contract: Accurate release status.
- Evidence artifact: Signed-off checklist.
- Implementation owner: `docs + CI`; release gate G5.
- Implementation note: validate in the owning service; UI may reflect but must not be the only enforcement.
- Status: PLANNED.
##### ATF-28-05-T01 — normal path
- Status: NOT_RUN.
- Given: All mandatory gates independently reviewed.
- When: execute the final acceptance operation through its documented interface.
- Then: Release decision supported by actual outputs.
- Collect: Signed-off checklist; record input, actual outcome and build revision.
- Pass rule: observed outcome matches the requirement; no invented proof.
##### ATF-28-05-T02 — adverse path
- Status: NOT_RUN.
- Given: Any blocked required gate.
- When: submit the same operation with the adverse condition present.
- Then: No production-ready claim.
- Assert: no unrelated device operation, silent success or invalid durable state.
- Collect: Signed-off checklist; retain error code and redacted trace.
- Pass rule: failure is surfaced and the safe outcome is observed.
##### ATF-28-05-T03 — recovery path
- Status: NOT_RUN.
- Given: T02 reached its documented safe state; Complete blocked gate or explicitly narrow scope.
- When: revalidate prerequisites and retry or resume through the supported path.
- Then: Accurate release status.
- Assert: previous failure remains diagnosable; no blind replay of uncertain side effects.
- Collect: Signed-off checklist; compare pre-failure and recovered state.
- Pass rule: the specified recovery result is observed, or an explicit BLOCKED result is recorded if prerequisites cannot be met.
- Review: attach command/fixture, actual result, exit status, timestamp and reviewer; hardware unavailable = BLOCKED.

## 13. Cross-cutting integration matrix
All combinations below are planned and not executed. These are system-level tests distinct from module tests.

### E2E-001 — S7 offline at launch
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Known endpoint unreachable.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Registry shows Offline; no run starts.
- Recovery: Reconnect allowed endpoint and revalidate.
- Expected after recovery: Current generation online; revalidate identity and prerequisites; auto-run only if the device remains armed in the same app process.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-002 — S7 unauthorized
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: ADB unauthorized response.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Show device authorization guidance; no action.
- Recovery: Operator confirms normal authorization on device.
- Expected after recovery: Refresh status and eligibility.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-003 — Endpoint reused
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Different identity at saved IP.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Block session and preserve old record.
- Recovery: Operator restores approved S7.
- Expected after recovery: Revalidate identity and new generation.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-004 — Game not foreground
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Home screen or other app visible.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Block tutorial preflight.
- Recovery: Operator opens permitted game.
- Expected after recovery: Fresh foreground proof required.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-005 — Version mismatch
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Game version differs from reviewed task revision.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Disable task pending review.
- Recovery: Review compatible revision.
- Expected after recovery: Only matching released manifest becomes eligible.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-006 — Stale frame
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Old session frame delivered after reconnect.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Reject observation.
- Recovery: Request new frame.
- Expected after recovery: New generation observation accepted.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-007 — Level ambiguity
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: OCR returns uncertain level glyph.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Display Unknown; no level gate.
- Recovery: New independent clear capture.
- Expected after recovery: Verified level updated.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-008 — Quest incomplete at Lv10
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Level 10 and unknown/incomplete Dã Tẩu.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Block completion.
- Recovery: Verify completion evidence.
- Expected after recovery: Dual predicate may pass.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-009 — Dã Tẩu complete below Lv10
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Quest proof but level below target.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: No success claim.
- Recovery: Observe eligible level after authorized progress.
- Expected after recovery: Dual predicate re-evaluated.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-010 — Wrong task config revision
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Config edited while run active.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Old snapshot retained.
- Recovery: Uncheck and recheck the device after safe cancellation.
- Expected after recovery: New revision referenced.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-011 — Disk full during checkpoint
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Database or evidence write fails.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Block success and record safe error if possible.
- Recovery: Free disk and reconcile.
- Expected after recovery: Checkpoint committed once.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-012 — Worker dies
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: OCR process exits while task awaits read.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Blocked; UI responsive.
- Recovery: Restart bounded worker.
- Expected after recovery: Fresh observation needed.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-013 — Stop during read
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Read request pending.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: No new action after cancellation.
- Recovery: Cleanup worker/transport request.
- Expected after recovery: Cancelled with event proof.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-014 — Stop during uncertain action
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Mock action pending outcome.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: No blind replay.
- Recovery: Reconcile fresh authorized observation.
- Expected after recovery: Terminal status records ambiguity.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-015 — App crash
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Crash with pending checkpoint intent.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Restart marks Interrupted.
- Recovery: Review durable intent and observed state.
- Expected after recovery: Safe resume or blocked.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-016 — Long label at 200% DPI
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Vietnamese task name exceeds row width.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Footer remains reachable.
- Recovery: Resize or hover.
- Expected after recovery: Label accessible, no lost control.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-017 — Event gap
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: UI misses sequence number.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Refresh snapshot; no stale green status.
- Recovery: Snapshot returns current seq.
- Expected after recovery: UI converges.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-018 — Unverified optional task
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Draft task option enabled via import.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Reject unsupported config.
- Recovery: Disable option.
- Expected after recovery: Valid revision saved.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-019 — Unsupported package schema
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: New task schema runtime cannot parse.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Task unavailable.
- Recovery: Install reviewed compatible release.
- Expected after recovery: Manifest revalidated.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-020 — Log export privacy
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Fixture contains synthetic sensitive value.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Redact or reject export.
- Recovery: Choose safe bundle.
- Expected after recovery: Export contains only reviewed fields.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-021 — Preview closed
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Operator closes optional preview during task.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Task state unchanged.
- Recovery: Open preview again.
- Expected after recovery: No duplicate workers.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-022 — Shutdown while reconnecting
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Pending reconnect timer.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Cancel timer and release resources.
- Recovery: Restart app.
- Expected after recovery: Stored device shown, no stale running status.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-023 — Two mock actors
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Second device simulated for later phase.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: No mixed events or device IDs.
- Recovery: Cancel one actor.
- Expected after recovery: Other remains isolated.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-024 — Version downgrade
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: DB schema newer than old runtime.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Refuse unsafe migration.
- Recovery: Restore compatible backup.
- Expected after recovery: Old runtime loads backup.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

### E2E-025 — Evidence tamper
- Status: NOT_RUN.
- Mode: deterministic fixture first; authorized hardware when relevant and available.
- Given: Screenshot digest differs.
- When: trigger the affected operation through the desktop/service boundary.
- Expected: Evidence invalid, completion blocked.
- Recovery: Collect fresh permitted evidence.
- Expected after recovery: Verified proof linked.
- Collect: ordered event trace, applicable DB rows, redacted UI screenshot, build ID and actual exit status.
- Fail if: unexpected operation occurs or UI/service/database disagree about terminal outcome.

## 14. Milestone execution order
### Sprint A — foundations
- Create clean repository and lock dependency versions.
- Add Rust contracts, Tauri shell and TypeScript bridge, fake transport.
- Implement compact shell and persistent device registry; verify G1 mock tests.
- Run approved S7 capability probe when accessible; capture actual results.
### Sprint B — observation
- Implement capture and supervised Python vision worker.
- Establish labeled independent fixture corpus for level, quest state and other visible fields.
- Run negative tests for ambiguity and stale data; report accuracy and coverage.
- Complete static APK intake if file and authorization are available.
### Sprint C — Tân thủ discovery
- Observe permitted human gameplay from an eligible starting state.
- Fill the discovery ledger and review Dã Tẩu branch, options and completion criteria.
- Implement only reviewed state transitions in a permitted environment.
- Run deterministic replay and recovery tests before live validation.
### Sprint D — release
- Execute actual authorized end-to-end run and record both quest and Level 10 proof.
- Exercise checkbox cancellation, reconnect, restart disarm, unknown states and evidence loss.
- Test clean Windows build/installer, DPI, storage migration, privacy and release hashes.
- Block production release on failed or missing mandatory gates.
### Sprint E — extensions (not MVP)
- Add each future task independently after its own discovery/review.
- Build fake multi-device scheduler, measure bounded concurrency, then approved hardware expansion.
- Reassess game policy and hardware/network capabilities before larger deployment.

## 15. Acceptance report template
- Release version: TBD
- Commit SHA: TBD
- Build artifact SHA256: TBD
- Device and Android version: TBD
- APK hash/version: TBD
- Scope approval reference: TBD
- G0: NOT_RUN
- G1: NOT_RUN
- G2: NOT_RUN
- G3: NOT_RUN
- G4: NOT_RUN
- G5: NOT_RUN
- G6: LATER
- Actual test counts: TBD
- Actual Level 10 result: NOT_OBSERVED
- Actual Dã Tẩu completion: NOT_OBSERVED
- Evidence paths: TBD
- Reviewer decision: BLOCKED until applicable evidence is present.

## 16. Final non-negotiables
- No reuse of prior product code or database.
- Do not turn the compact operator tool into a Studio or workflow designer.
- Do not claim APK analysis or live device connection occurred in this document.
- Do not substitute scripted screenshots for genuine hardware evidence.
- Do not implement protected access, bypass or game modification.
- Prefer correctness and recovery over maximum action rate.
- When uncertainty remains, show it to the operator and preserve a reviewable state.
- The initial acceptance is a verified permitted Tân thủ/Dã Tẩu run to Level 10, not the number of modules shown.


## 17. Revision v1.1 — bổ sung yêu cầu và nghiệm thu V5
- Đây là delta backlog bắt buộc cùng các yêu cầu v1.0 đã sửa; không có test nào đã chạy.
- Các thiết bị ngoài S7 và số vàng dùng trong test là fixture; cấm seed giả trong production.
- Thông số TTL vàng/level đề xuất 30 giây cho tổng hiện thời, có thể chỉnh sau benchmark; stale khi session mất kết nối hoặc vượt TTL. Không tự mở giao diện game để đọc vàng nếu gây xung đột nhiệm vụ; lấy mẫu khi nguồn hợp lệ có sẵn.
- Giá trị gold truyền IPC dưới dạng canonical decimal string; Rust kiểm tra giới hạn, tổng chính xác, TypeScript dùng BigInt hoặc định dạng chuỗi; không cast sang Number.
- Aggregate phải hiển thị ví dụ `Tổng vàng online (2/3): 57.900` nếu thiếu một máy; cùng loại tiền và nhân vật đã xác minh.
- G1 bổ sung kiểm tra UI V5, checkbox, focus, splitter, DPI; G2 bổ sung accuracy/coverage vàng; G4 bổ sung cancellation/reconnect/restart; G6 chỉ kiểm thử quy mô bằng fixture trước.
- Chỉ release nếu các gate bắt buộc có bằng chứng; không dùng tài liệu này như chứng nhận chạy thật.

### ATF-V5-01 — Header Fluent
- Requirement: 38 DIP, logo 23 DIP, title and game one line, native controls.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: DPI screenshots + window event trace.
#### ATF-V5-01-T01
- Status: NOT_RUN.
- Given: Launch default 660×720 in light/dark.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: 38 DIP, logo 23 DIP, title and game one line, native controls.
- Collect: DPI screenshots + window event trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-01-T02
- Status: NOT_RUN.
- Given: Double-click title region; click window control; drag from control.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Window drag only on noninteractive region; maximize restores; no accidental checkbox change.
- Collect: DPI screenshots + window event trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-01-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: DPI screenshots + window event trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-02 — One-line device grid
- Requirement: Single-line row with device endpoint, connection, Lv., gold, work and menu.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Bounding boxes + screenshots.
#### ATF-V5-02-T01
- Status: NOT_RUN.
- Given: Load 6 devices fixture with long aliases.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Single-line row with device endpoint, connection, Lv., gold, work and menu.
- Collect: Bounding boxes + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-02-T02
- Status: NOT_RUN.
- Given: Resize to minimum and 200% DPI.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Keep essential columns, truncate alias with accessible tooltip, never wrap rows.
- Collect: Bounding boxes + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-02-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Bounding boxes + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-03 — Resizable regions
- Requirement: Device/task independent scroll and persisted splitter.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Layout persistence trace.
#### ATF-V5-03-T01
- Status: NOT_RUN.
- Given: Drag splitter then restart.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Device/task independent scroll and persisted splitter.
- Collect: Layout persistence trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-03-T02
- Status: NOT_RUN.
- Given: Attempt shrink below usable area.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Clamp region sizes; footer and both checkboxes reachable.
- Collect: Layout persistence trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-03-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Layout persistence trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-04 — Focus versus arm
- Requirement: Focusing a row does not arm or disarm.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Intent trace + transport spy.
#### ATF-V5-04-T01
- Status: NOT_RUN.
- Given: Click name of offline row while S7 running fixture.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Focusing a row does not arm or disarm.
- Collect: Intent trace + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-04-T02
- Status: NOT_RUN.
- Given: Sort gold and then filter device list.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Stable ID retains arm, task run and focus independently.
- Collect: Intent trace + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-04-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Intent trace + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-05 — Verified gold
- Requirement: Render exact verified decimal string and source timestamp.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Golden fixtures + parser results.
#### ATF-V5-05-T01
- Status: NOT_RUN.
- Given: Observe 128650 in verified fixture.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Render exact verified decimal string and source timestamp.
- Collect: Golden fixtures + parser results; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-05-T02
- Status: NOT_RUN.
- Given: OCR returns ambiguous currency or digits.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Show — for unknown; never substitute zero or other currency.
- Collect: Golden fixtures + parser results; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-05-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Golden fixtures + parser results; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-06 — Stale gold
- Requirement: Offline prior verified value visibly stale; exclude from total.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Event sequence + screenshots.
#### ATF-V5-06-T01
- Status: NOT_RUN.
- Given: Disconnect device with prior gold.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Offline prior verified value visibly stale; exclude from total.
- Collect: Event sequence + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-06-T02
- Status: NOT_RUN.
- Given: Late old-generation value arrives.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Do not overwrite latest valid observation; stale marker and age present.
- Collect: Event sequence + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-06-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Event sequence + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-07 — Total gold coverage
- Requirement: Sum current verified matching currency only; coverage visible.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Aggregate assertions + screenshot.
#### ATF-V5-07-T01
- Status: NOT_RUN.
- Given: Three eligible fixtures 12580,45320,128650.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Sum current verified matching currency only; coverage visible.
- Collect: Aggregate assertions + screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-07-T02
- Status: NOT_RUN.
- Given: One stale/unknown or duplicate character identity.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Exclude stale/unknown and duplicate; partial total labeled, no valid values renders —.
- Collect: Aggregate assertions + screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-07-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Aggregate assertions + screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-08 — Numeric sorting
- Requirement: Gold and Level numeric sort; unknown last.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Order assertions + actor trace.
#### ATF-V5-08-T01
- Status: NOT_RUN.
- Given: Sort 9, 100, 1000 and unknown.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Gold and Level numeric sort; unknown last.
- Collect: Order assertions + actor trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-08-T02
- Status: NOT_RUN.
- Given: Change sort with running task.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: No string sort error, no task priority or arm mutation.
- Collect: Order assertions + actor trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-08-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Order assertions + actor trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-09 — Gold precision
- Requirement: Exact integer arithmetic without JS safe integer loss.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Parser boundary tests.
#### ATF-V5-09-T01
- Status: NOT_RUN.
- Given: Fixture value 9007199254740993 as decimal string.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Exact integer arithmetic without JS safe integer loss.
- Collect: Parser boundary tests; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-09-T02
- Status: NOT_RUN.
- Given: Negative/overflow/unknown format input.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reject unsupported input; no silent rounding or parse fallback.
- Collect: Parser boundary tests; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-09-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Parser boundary tests; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-10 — Gold history
- Requirement: Read-only observed snapshots with source and time.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: History query + fixture.
#### ATF-V5-10-T01
- Status: NOT_RUN.
- Given: Open details on gold cell.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Read-only observed snapshots with source and time.
- Collect: History query + fixture; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-10-T02
- Status: NOT_RUN.
- Given: Compare different currency/character or stale samples.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Do not report gain/loss as fact; show noncomparable status.
- Collect: History query + fixture; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-10-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: History query + fixture; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-11 — Checkbox order independence
- Requirement: Either checkbox order creates exactly one eligible run.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Fake actor race trace.
#### ATF-V5-11-T01
- Status: NOT_RUN.
- Given: Enable task then device; repeat in reverse.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Either checkbox order creates exactly one eligible run.
- Collect: Fake actor race trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-11-T02
- Status: NOT_RUN.
- Given: Duplicate event or rapid on/off.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: At most one live run per device; final accepted revision wins.
- Collect: Fake actor race trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-11-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Fake actor race trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-12 — No manual start surface
- Requirement: Only device/task checkboxes initiate Auto Run.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: IPC allowlist + screenshots.
#### ATF-V5-12-T01
- Status: NOT_RUN.
- Given: Open all three tabs and configuration.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Only device/task checkboxes initiate Auto Run.
- Collect: IPC allowlist + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-12-T02
- Status: NOT_RUN.
- Given: Invoke removed public start/pause/stop command.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Unknown command rejected; no dispatch; no duplicate UI buttons.
- Collect: IPC allowlist + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-12-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: IPC allowlist + screenshots; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-13 — Uncheck active task
- Requirement: Revoke task dispatch, reconcile in-flight, advance eligible next.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Ordered action and cancel trace.
#### ATF-V5-13-T01
- Status: NOT_RUN.
- Given: Uncheck active task with second released task enabled in mock.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Revoke task dispatch, reconcile in-flight, advance eligible next.
- Collect: Ordered action and cancel trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-13-T02
- Status: NOT_RUN.
- Given: Transport result unknown.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Do not dispatch next until safe reconciliation; show Blocked if unresolved.
- Collect: Ordered action and cancel trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-13-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Ordered action and cancel trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-14 — Uncheck device
- Requirement: Cancel all queued work even with blocked worker.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Cancellation timeline + transport spy.
#### ATF-V5-14-T01
- Status: NOT_RUN.
- Given: Uncheck device while capture awaits.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Cancel all queued work even with blocked worker.
- Collect: Cancellation timeline + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-14-T02
- Status: NOT_RUN.
- Given: Late worker result arrives.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: No new dispatch after revoke; late result cannot re-arm.
- Collect: Cancellation timeline + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-14-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Cancellation timeline + transport spy; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-15 — Reconnect same process
- Requirement: Keep intent but invalidate old session; resume only after revalidate.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Generation and checkpoint trace.
#### ATF-V5-15-T01
- Status: NOT_RUN.
- Given: Disconnect armed S7 fixture then reconnect.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Keep intent but invalidate old session; resume only after revalidate.
- Collect: Generation and checkpoint trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-15-T02
- Status: NOT_RUN.
- Given: Identity mismatch at same endpoint.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Block, never use old generation or replay uncertain actions.
- Collect: Generation and checkpoint trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-15-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Generation and checkpoint trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-16 — Restart disarmed
- Requirement: Persist task prefs/order/config but not armed rights.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Database + startup trace.
#### ATF-V5-16-T01
- Status: NOT_RUN.
- Given: Close with checked device, reopen.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Persist task prefs/order/config but not armed rights.
- Collect: Database + startup trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-16-T02
- Status: NOT_RUN.
- Given: Crash with pending action.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: All devices unarmed, interrupted record retained; recheck after reconciliation.
- Collect: Database + startup trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-16-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Database + startup trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-17 — No unintended repeat
- Requirement: Completed one-shot task not repeated while checked.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Run uniqueness assertions.
#### ATF-V5-17-T01
- Status: NOT_RUN.
- Given: Task completes with dual proof fixture.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Completed one-shot task not repeated while checked.
- Collect: Run uniqueness assertions; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-17-T02
- Status: NOT_RUN.
- Given: Repeated reconcile tick or reconnect.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: No duplicate execution; recurrence only from reviewed policy.
- Collect: Run uniqueness assertions; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-17-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Run uniqueness assertions; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-18 — Unsupported task guard
- Requirement: Future task cannot be armed in MVP.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: IPC negative test.
#### ATF-V5-18-T01
- Status: NOT_RUN.
- Given: Try ticking unreviewed future task.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Future task cannot be armed in MVP.
- Collect: IPC negative test; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-18-T02
- Status: NOT_RUN.
- Given: Call service directly with unsupported manifest.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reject with explicit capability error; no run.
- Collect: IPC negative test; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-18-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: IPC negative test; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-19 — Utility conflict guard
- Requirement: Shared utility actor and disabled unreviewed features.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Config validation trace.
#### ATF-V5-19-T01
- Status: NOT_RUN.
- Given: Open utility config and edit threshold.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Shared utility actor and disabled unreviewed features.
- Collect: Config validation trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-19-T02
- Status: NOT_RUN.
- Given: Enable unsupported utility or invalid percentage.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reject invalid/unsupported config; no independent dispatch.
- Collect: Config validation trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-19-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Config validation trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-20 — Partial selection
- Requirement: Header checkbox mixed state and eligibility.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Selection matrix and service trace.
#### ATF-V5-20-T01
- Status: NOT_RUN.
- Given: Select subset of approved devices fixture.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Header checkbox mixed state and eligibility.
- Collect: Selection matrix and service trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-20-T02
- Status: NOT_RUN.
- Given: Bulk select with unapproved devices present.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Only permitted supported IDs change; unsupported remain unarmed.
- Collect: Selection matrix and service trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-20-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Selection matrix and service trace; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-21 — Log and status truth
- Requirement: Actual Rust state, timestamp, error, device and task shown.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: UI/event snapshot comparisons.
#### ATF-V5-21-T01
- Status: NOT_RUN.
- Given: Simulated blocked preflight.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Actual Rust state, timestamp, error, device and task shown.
- Collect: UI/event snapshot comparisons; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-21-T02
- Status: NOT_RUN.
- Given: Dropped or out-of-order event.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Refresh snapshot; no fake Running or success.
- Collect: UI/event snapshot comparisons; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-21-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: UI/event snapshot comparisons; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

### ATF-V5-22 — Scale UI fixture
- Requirement: Virtual rows and bounded event batching for future device list.
- Owner: owning desktop/runtime/observation service as applicable; PLANNED.
- Evidence: Profiler and screenshot.
#### ATF-V5-22-T01
- Status: NOT_RUN.
- Given: Render fixture 1/10/50/100/200.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Virtual rows and bounded event batching for future device list.
- Collect: Profiler and screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-22-T02
- Status: NOT_RUN.
- Given: Fast sorting and event bursts.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: No cross-row data mix; UI responsiveness measured, no hardware claim.
- Collect: Profiler and screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.
#### ATF-V5-22-T03
- Status: NOT_RUN.
- Given: Recover from T02 using fresh verified inputs.
- When: execute the corresponding documented operation on deterministic fixture; hardware only with authorization.
- Then: Reconcile to current intent and data without unrelated dispatch or silent success.
- Collect: Profiler and screenshot; record build, fixture, actual result and reviewer.
- Pass only on observed evidence; if required prerequisites unavailable mark BLOCKED.

## 18. Handover và changelog
- v1.1: thay header hai tầng bằng Fluent V5, tăng rộng 660 DIP, bảng thiết bị một dòng, vàng và tổng vàng có provenance, Light/Dark.
- v1.1: thay public run controls bằng checkbox intent, sửa test cũ và giữ cancellation nội bộ.
- v1.1: bổ sung test delta, các mục tiện ích tham chiếu, layout co giãn, lịch sử vàng read-only.
- Quyết định đề xuất chưa được người dùng chốt riêng: min 520×580, TTL 30 giây, splitter mặc định, cơ chế disarm khi app restart (theo đề xuất trước), cách deduplicate tổng vàng. Có thể điều chỉnh qua ADR.
- Chưa khảo sát APK, S7, game policy, mission ledger, dữ liệu vàng thật hoặc đo hiệu năng; không có mã nguồn hoặc executable mới.
- AI Agent phải thực hiện Sprint A theo gates; không tự công bố PASS, không sử dụng dữ liệu mẫu như quan sát thật.
- End of blueprint v1.1.
