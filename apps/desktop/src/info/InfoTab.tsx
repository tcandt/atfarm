import React from "react";
import {
  CharacterSnapshot,
  DeviceRecord,
  GameRuntimeTelemetry,
  GoldHistoryEntry,
  TaskRun,
  TelemetryManifest,
  WorldSnapshot,
  deviceStatusLabelVi,
  formatGoldViVn,
  formatRvaHex,
  runStatusLabelVi,
  screenStateLabelVi,
  liveMapName,
  sectLabelVi,
} from "../contracts";

export const LiveTelemetryDetails: React.FC<{ snapshot?: WorldSnapshot | null }> = ({ snapshot: s }) => {
  const value = (v: number | null | undefined) => v == null ? "—" : v.toLocaleString("vi-VN");
  const pair = (a: number | null | undefined, b: number | null | undefined) => `${value(a)} / ${value(b)}`;
  const mode = (value: string | null | undefined) => value === "LUYEN_CONG" ? "Luyện công" : value ?? "UNKNOWN";
  const progress = (count: number | null | undefined, required: number) =>
    count == null ? `UNKNOWN / ${required}` : pair(count, required);
  const rows = [
    ...(s?.observation_mode ? [["Chế độ quan sát", s.observation_mode]] : []),
    ...(s?.quest_safety ? [
      ["PK thực tế / mong muốn", `${mode(s.quest_safety.observed_mode)} / ${mode(s.quest_safety.desired_mode)}`],
      ["Yêu cầu / ACK Luyện công", `${mode(s.quest_safety.requested_mode)} / ${mode(s.quest_safety.acknowledged_mode)}`],
      ["Nguồn PK / xung đột", `${s.quest_safety.mode_source} / ${s.quest_safety.mode_conflict ? "CONFLICT" : "—"}`],
      ["Vận Tiêu", `${s.quest_safety.event_status} · ${s.quest_safety.state}`],
      ["Khung giờ tiếp theo", s.quest_safety.next_window_server_ms == null ? "UNKNOWN (giờ server)"
        : new Date(s.quest_safety.next_window_server_ms).toLocaleString("vi-VN", {timeZone: "Asia/Ho_Chi_Minh"})],
      ["Nguồn giờ server", s.quest_safety.server_clock_source ?? "UNKNOWN"],
      ["Bản đồ bị giới hạn", s.quest_safety.blocked_maps.map(liveMapName).join(", ") || "—"],
      ["Nhiệm vụ tạm hoãn", s.quest_safety.suspended_quest_id == null ? "—" : `#${s.quest_safety.suspended_quest_id}`],
      ["Nhiệm vụ thay thế", s.quest_safety.alternative_quest_id == null ? "Chưa có workflow đủ điều kiện" : `#${s.quest_safety.alternative_quest_id}`],
      ["Chờ Luyện công", s.quest_safety.cooldown_remaining_seconds == null ? "UNKNOWN"
        : `${s.quest_safety.cooldown_remaining_seconds} s`],
    ] : []),
    ["Phái", sectLabelVi(s?.sect_id) ?? "—"],
    ["EXP hiện tại / lên cấp", pair(s?.exp, s?.exp_next_level)],
    ["Bản đồ hiện tại", liveMapName(s?.map_id)],
    ["Tọa độ (x, y)", `(${value(s?.pos_x)}, ${value(s?.pos_y)})`],
    ["Độ bền thấp nhất", s?.durability_min_pct == null ? "—" : `${s.durability_min_pct}%`],
    ["Tiền mặt (đồng)", value(s?.cash)],
    ["Vàng", value(s?.gold_coin)],
    ["Sức nặng", pair(s?.bag_weight, s?.bag_weight_max)],
    ["Ô túi", pair(s?.bag_used, s?.bag_capacity)],
    ["Tổ đội", s?.in_party == null ? "—" : !s.in_party ? "Chưa có tổ đội"
      : `${s.is_party_leader == null ? "—" : s.is_party_leader ? "Đội trưởng" : "Thành viên"} · ${value(s.party_member_count)}/8`],
    ["Nhiệm vụ RAM", [
      ...(s?.active_missions ?? []).map(m => `#${m.mission_id} · ${m.progress_current}/${m.progress_target}`),
      ...(s?.pending_mission_progress ?? []).map(id => `#${id} · —`),
    ].join(" · ") || "—"],
    ...(s?.main_quest ? [
      ["Chính tuyến", `#${s.main_quest.quest_id} · ${s.main_quest.title}`],
      ["Nhánh / trạng thái", `${s.main_quest.branch_id} / ${s.main_quest.state}`],
      ...s.main_quest.objectives.map(o => [
        `${o.kind === "KILL" ? "Tiêu diệt" : o.kind === "COLLECT" ? "Thu thập" : o.kind}: ${o.target_name}`,
        pair(o.current, o.required),
      ]),
      ["Workflow đã lưu", `v${s.main_quest.workflow_version} · ${s.main_quest.workflow_verification}`],
      ["Đủ điều kiện thực thi", s.main_quest.execution_ready ? "Có" : "Chưa đủ"],
      ["Nhiệm vụ kế tiếp xác minh", s.main_quest.next_quest_id == null ? "—" : `#${s.main_quest.next_quest_id}`],
      ["Checkpoint", s.main_quest.checkpoint_saved_at_ms == null ? "Chưa lưu" : new Date(s.main_quest.checkpoint_saved_at_ms).toLocaleString("vi-VN")],
    ] : []),
    ...(s?.objective_progress ?? []).flatMap(o => [
      [`#${o.quest_id} · ${o.target} · xác minh`, `${progress(o.observed_count, o.required_count)} · ${o.status}`],
      [`#${o.quest_id} · ${o.target} · UI`, progress(o.observed_ui_count, o.required_count)],
      [`#${o.quest_id} · ${o.target} · số xác nhận gần nhất`, value(o.last_confirmed_count)],
      [`#${o.quest_id} · ${o.target} · nguồn`, o.evidence_source ?? "UNKNOWN"],
      [`#${o.quest_id} · ${o.target} · lý do`, o.unknown_reason ?? "—"],
    ]),
    ...(s?.quest_progress_observations ?? []).map((o, i) => [
      `Lịch sử game ${i + 1} · ${o.target}`,
      `${pair(o.reported_current, o.reported_required)} · UNBOUND_PROGRESS · ${o.source} · ${new Date(o.captured_at_ms).toLocaleString("vi-VN")} · Task/lần nhận: —`,
    ]),
    ...(s?.quest_history_read_error ? [["Lỗi đọc bằng chứng", s.quest_history_read_error]] : []),
    ["Quái đã xác thực trong KB", value(s?.verified_quest_monster_count)],
    ["Sư Môn", s?.sumon?.status_text ?? "—"],
    ["Lượt đã nhận / đã trả", pair(s?.sumon?.accepted_today, s?.sumon?.completed_today)],
    ["Mô tả / mục tiêu thực tế", `${s?.sumon?.description_label ?? "—"} / ${s?.sumon?.actual_target_name ?? "—"}`],
    ["Tiến độ Sư Môn", pair(s?.sumon?.current_count, s?.sumon?.required_count)],
    ["NPC trả nhiệm vụ", s?.sumon?.return_npc ?? "—"],
    ["Bản đồ đích", liveMapName(s?.sumon?.destination_map)],
    ["Loại bản đồ / di chuyển", `${s?.sumon?.map_class ?? "—"} / ${s?.sumon?.travel_method ?? "—"}`],
    ["Ngày server / reset", `${s?.sumon?.server_day ?? "—"} / ${value(s?.sumon?.reset_at_ms)}`],
    ["Thời gian / thử lại", `${value(s?.sumon?.elapsed_ms == null ? null : Math.floor(s.sumon.elapsed_ms / 1000))} s / ${value(s?.sumon?.retry_count)}`],
    ["Lịch sử trả có ACK", s?.sumon?.history.length ? s.sumon.history.map(h => `#${h.mission_id} · ${h.completed_counter}/10`).join(" · ") : "—"],
    ["Tính đường / cache / gộp lệnh", `${value(s?.navigation?.path_plans)} / ${value(s?.navigation?.waypoint_cache_hits)} / ${value(s?.navigation?.duplicate_walks_suppressed)}`],
  ];
    return <>{s?.quest_safety && s.quest_safety.state !== "READY" && <div
      role="alert" data-testid="quest-event-blocker" style={{color: "#b91c1c", fontSize: 12, overflowWrap: "anywhere"}}>
      {s.quest_safety.reason}
    </div>}{s?.main_quest?.reason_code && <div role="alert" data-testid="main-quest-blocker"
      style={{ color: "#b91c1c", fontSize: 12, margin: "8px 0", overflowWrap: "anywhere" }}>
      <strong>{s.main_quest.reason_code}</strong>: {s.main_quest.detail}
    </div>}{s?.sumon?.warnings?.map(warning => <div key={warning.code}
      role={warning.blocking ? "alert" : "status"}
      style={{ color: warning.blocking ? "#b91c1c" : "#a16207", fontSize: 12, margin: "8px 0", overflowWrap: "anywhere" }}>
      <strong>{warning.code}</strong>: {warning.reason}<br />{warning.remedy}
    </div>)}<dl data-testid="spec25-live-telemetry" style={{ display: "grid", gridTemplateColumns: "1fr 2fr", gap: "4px 8px", fontSize: 12, margin: "8px 0" }}>
    {rows.map(([label, text]) => <React.Fragment key={label}><dt>{label}</dt><dd style={{ margin: 0, overflowWrap: "anywhere" }}>{text}</dd></React.Fragment>)}
    </dl></>;
};

export interface Spec02InfoTabProps {
  profile?: {
    id?: string;
    name?: string;
    package?: string;
    mainActivity?: string;
    arch?: string;
    runtime?: {
      engine?: string;
      nativeLibrary?: string;
    };
  } | null;
  focusedDeviceId?: string | null;
  focusedDeviceName?: string | null;
  manifest: TelemetryManifest | null;
  runtimeTelemetry: GameRuntimeTelemetry | null;
  worldSnapshot?: WorldSnapshot | null;
}

/**
 * SPEC_02 Tab "THÔNG TIN" (Section 7):
 * - Displays dynamic ASLR Base VA, PID, and SHA-256 verification status for the focused device.
 * - Formats all symbol RVA offsets strictly in Hex (`0x2E098A`...) with decimal tooltip on hover.
 * - Fixed table layout (44% / 18% / 20% / 18%), truncated symbol cells with full title tooltip,
 *   and bottom padding (`16px`) so the final row is never clipped.
 */
export const Spec02InfoTab: React.FC<Spec02InfoTabProps> = ({
  profile,
  focusedDeviceId,
  focusedDeviceName,
  manifest,
  runtimeTelemetry,
  worldSnapshot,
}) => {
  const libName =
    runtimeTelemetry?.lib_name ||
    manifest?.native_library ||
    profile?.runtime?.nativeLibrary ||
    "libMyGame.so";
  const isAttached = Boolean(
    runtimeTelemetry?.attached && runtimeTelemetry?.lib_base_va_hex
  );
  const shaVerified = Boolean(runtimeTelemetry?.sha256_verified);
  const shaMismatch = runtimeTelemetry?.sha256_status === "mismatch";
  const shaMissing = runtimeTelemetry?.sha256_status === "missing_expected";

  const symbols = manifest?.symbols ?? [];
  const expectedShaFull = manifest?.expected_sha256?.[0] ?? "Chưa cấu hình";
  const actualShaFull = runtimeTelemetry?.sha256_actual ?? "Chưa xác định";
  const displayedSha = isAttached ? runtimeTelemetry?.sha256_actual : manifest?.expected_sha256?.[0];
  const displayedShaShort = displayedSha
    ? `${displayedSha.slice(0, 16)}…`
    : "Chưa cấu hình";
  const shaBadgeTooltip = shaVerified
    ? `SHA-256 khớp (${actualShaFull})`
    : `Thực tế: ${actualShaFull}\nKỳ vọng: ${expectedShaFull}`;

  return (
    <div
      data-testid="spec02-info-tab"
      style={{
        display: "flex",
        flexDirection: "column",
        gap: "10px",
        paddingBottom: "16px",
      }}
    >
      {/* Card 1: Profile & Dynamic ASLR Runtime Telemetry */}
      <div
        style={{
          border: "1px solid var(--atf-border)",
          borderRadius: "6px",
          padding: "8px 10px",
          background: "var(--atf-canvas-bg)",
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            marginBottom: "6px",
            gap: "8px",
          }}
        >
          <h4 style={{ margin: 0, fontSize: "12.5px" }}>
            Thông Số Hồ Sơ & Gắn Kết Bộ Nhớ
          </h4>
          {focusedDeviceName && (
            <span
              data-testid="info-focused-device"
              style={{
                fontSize: "10.5px",
                padding: "1px 6px",
                borderRadius: "999px",
                background: "var(--atf-row-focus, #e0e7ff)",
                color: "var(--atf-text)",
                fontWeight: 600,
              }}
            >
              Focus: {focusedDeviceName}
            </span>
          )}
        </div>

        <div
          style={{
            display: "grid",
            gridTemplateColumns: "126px 1fr",
            gap: "3px 8px",
            fontSize: "11.5px",
            alignItems: "center",
          }}
        >
          <span style={{ color: "var(--atf-text-muted)" }}>Ứng dụng:</span>
          <strong
            style={{
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {profile?.name || manifest?.target_package || "—"}
          </strong>

          <span style={{ color: "var(--atf-text-muted)" }}>Package:</span>
          <code
            style={{
              fontSize: "11px",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={profile?.package || manifest?.target_package || ""}
          >
            {profile?.package || manifest?.target_package || "—"}
          </code>

          <span style={{ color: "var(--atf-text-muted)" }}>
            Kiến trúc / Engine:
          </span>
          <span>
            {profile?.arch || manifest?.architecture || "—"} ·{" "}
            {profile?.runtime?.engine || "cocos2dx"} · {libName}
          </span>

          <span style={{ color: "var(--atf-text-muted)" }}>
            Base động (ASLR):
          </span>
          <div
            data-testid="info-dynamic-base"
            style={{
              display: "flex",
              alignItems: "center",
              flexWrap: "wrap",
              gap: "5px",
              minWidth: 0,
            }}
          >
            {isAttached ? (
              <>
                <code style={{ fontWeight: 700, fontSize: "11.5px" }}>
                  {runtimeTelemetry?.lib_base_va_hex}
                </code>
                <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                  (PID: {runtimeTelemetry?.pid ?? "—"})
                </span>
                <span
                  data-testid="info-sha256-badge"
                  title={shaBadgeTooltip}
                  className={`atf-badge ${
                    shaVerified ? "atf-badge-online" : "atf-badge-danger"
                  }`}
                >
                  {shaVerified ? "SHA-256 Verified" : "SHA-256 Mismatch"}
                </span>
              </>
            ) : shaMismatch || shaMissing ? (
              <>
                <code style={{ fontSize: "11.5px" }}>
                  {runtimeTelemetry?.lib_base_va_hex ?? "Chưa gắn kết (Runtime)"}
                </code>
                <span
                  data-testid="info-sha256-badge"
                  title={shaBadgeTooltip}
                  className="atf-badge atf-badge-danger"
                >
                  {shaMismatch ? "SHA-256 Mismatch" : "Thiếu SHA-256"}
                </span>
              </>
            ) : (
              <span
                data-testid="info-unattached-label"
                style={{ color: "var(--atf-text-muted)", fontSize: "11.5px" }}
              >
                Chưa gắn kết (Runtime)
              </span>
            )}
          </div>

          <span style={{ color: "var(--atf-text-muted)" }}>
            {isAttached ? "SHA-256 đang gắn:" : "SHA-256 mặc định:"}
          </span>
          <code
            style={{
              fontSize: "10.5px",
              color: "var(--atf-text-muted)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            data-testid="info-library-sha256"
            title={displayedSha ?? ""}
          >
            {displayedShaShort}
          </code>
        </div>

        {/* Live WorldSnapshot Telemetry Strip */}
        <div
          data-testid="info-world-snapshot"
          style={{
            marginTop: "6px",
            paddingTop: "6px",
            borderTop: "1px dashed var(--atf-border)",
            display: "grid",
            gridTemplateColumns: "1fr 1fr",
            gap: "3px 10px",
            fontSize: "11.5px",
          }}
        >
          <div>
            <span style={{ color: "var(--atf-text-muted)" }}>Màn hình: </span>
            <strong>
              {worldSnapshot ? screenStateLabelVi(worldSnapshot.screen) : "—"}
            </strong>
          </div>
          <div>
            <span style={{ color: "var(--atf-text-muted)" }}>Độ trễ đọc RAM: </span>
            <strong>
              {worldSnapshot ? `${worldSnapshot.read_latency_ms} ms` : "—"}
            </strong>
          </div>
          <div>
            <span style={{ color: "var(--atf-text-muted)" }}>Nhân vật: </span>
            <strong>
              {worldSnapshot?.role_name
                ? `${worldSnapshot.role_name}${
                    typeof worldSnapshot.level === "number"
                      ? ` (Lv.${worldSnapshot.level})`
                      : ""
                  }`
                : "—"}
            </strong>
          </div>
          <div>
            <span style={{ color: "var(--atf-text-muted)" }}>HP / MP: </span>
            <strong>
              {typeof worldSnapshot?.hp === "number"
                ? `${worldSnapshot.hp}/${worldSnapshot.hp_max ?? "?"}`
                : "—"}{" "}
              ·{" "}
              {typeof worldSnapshot?.mp === "number"
                ? `${worldSnapshot.mp}/${worldSnapshot.mp_max ?? "?"}`
                : "—"}
            </strong>
          </div>
        </div>
      </div>

      <LiveTelemetryDetails snapshot={worldSnapshot} />

      {/* Card 2: RVA Telemetry Anchors Table (Fixed Layout, Hex RVA, Zero Overflow/Clipping) */}
      <div
        style={{
          border: "1px solid var(--atf-border)",
          borderRadius: "6px",
          padding: "10px",
          background: "var(--atf-canvas-bg)",
        }}
      >
        <h4 style={{ margin: "0 0 4px 0", fontSize: "12.5px" }}>
          Điểm Neo Trạng Thái (RVA Hex · {libName})
        </h4>
        <p
          style={{
            fontSize: "11px",
            color: "var(--atf-text-muted)",
            margin: "0 0 8px 0",
          }}
        >
          Địa chỉ thực tế được tính động theo công thức{" "}
          <code>VA = Base_ASLR + RVA</code> cho thiết bị{" "}
          <strong>{focusedDeviceName || focusedDeviceId || "đang chọn"}</strong>.
        </p>

        <div
          data-testid="info-telemetry-scroll"
          style={{
            maxHeight: "220px",
            overflowY: "auto",
            paddingBottom: "16px",
            border: "1px solid var(--atf-border)",
            borderRadius: "4px",
          }}
        >
          <table
            data-testid="info-telemetry-table"
            className="atf-grid-table"
            style={{
              width: "100%",
              tableLayout: "fixed",
              borderCollapse: "collapse",
            }}
          >
            <colgroup>
              <col style={{ width: "44%" }} />
              <col style={{ width: "18%" }} />
              <col style={{ width: "20%" }} />
              <col style={{ width: "18%" }} />
            </colgroup>
            <thead>
              <tr>
                <th style={{ textAlign: "left" }}>Symbol / Component</th>
                <th style={{ textAlign: "left" }}>Nhóm</th>
                <th style={{ textAlign: "left" }}>RVA (Hex)</th>
                <th style={{ textAlign: "left" }}>Xác minh</th>
              </tr>
            </thead>
            <tbody>
              {symbols.length === 0 ? (
                <tr>
                  <td
                    colSpan={4}
                    style={{
                      textAlign: "center",
                      padding: "10px",
                      color: "var(--atf-text-muted)",
                    }}
                  >
                    Chưa nạp danh sách symbol telemetry.
                  </td>
                </tr>
              ) : (
                symbols.map((sym) => {
                  const hexVal = formatRvaHex(sym.rva);
                  return (
                    <tr key={`${sym.group}-${sym.name}-${sym.rva}`}>
                      <td
                        title={sym.name}
                        style={{
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {sym.name}
                      </td>
                      <td
                        title={`${sym.group}/${sym.category}`}
                        style={{
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {sym.category || sym.group}
                      </td>
                      <td
                        data-testid={`rva-cell-${sym.name}`}
                        title={`Decimal: ${sym.rva}`}
                        style={{
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        <code style={{ fontSize: "11px" }}>{hexVal}</code>
                      </td>
                      <td
                        style={{
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        <span
                          className={`atf-badge ${
                            sym.verified ? "atf-badge-online" : "atf-badge-warn"
                          }`}
                        >
                          {sym.verified ? "Verified" : "Pending"}
                        </span>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
};

interface InfoTabProps {
  device: DeviceRecord;
  character?: CharacterSnapshot;
  activeRun?: TaskRun;
  goldHistory: GoldHistoryEntry[];
}

/**
 * Tab "Thông tin" (Section 03.5, ATF-06-04, ATF-06-05, ATF-V5-10).
 * Displays verified hardware/package evidence, Character card with provenance, and read-only Gold history.
 */
export const InfoTab: React.FC<InfoTabProps> = ({
  device,
  character,
  activeRun,
  goldHistory,
}) => {
  const caps = device.capabilities;

  return (
    <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: "8px", fontSize: "12px" }}>
      {/* Hardware & Package Card (ATF-06-04) */}
      <div
        style={{
          padding: "8px",
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          gap: "4px 12px",
        }}
      >
        <div>
          <strong>Thiết bị đang chọn:</strong> {device.label} ({device.endpoint})
        </div>
        <div>
          <strong>Trạng thái:</strong> {deviceStatusLabelVi(device.status)} (Gen.{device.generation})
        </div>
        <div>
          <strong>Model / ABI:</strong> {caps?.model ?? "—"} · {caps?.abi ?? "—"}
        </div>
        <div>
          <strong>Android API / Resolution:</strong>{" "}
          {caps?.apiLevel ? `API ${caps.apiLevel}` : "—"} ·{" "}
          {caps?.width && caps?.height ? `${caps.width}×${caps.height}` : "—"}
        </div>
        <div>
          <strong>Package / Version:</strong>{" "}
          {caps?.foregroundPackage ?? "com.blackhole.jx2mobile"} v
          {caps?.gameVersion ?? "1.0.32"}
        </div>
        <div>
          <strong>Phiên chạy hiện tại:</strong>{" "}
          {activeRun
            ? `${runStatusLabelVi(activeRun.status)} (${activeRun.id.slice(0, 10)})`
            : "Không có"}
        </div>
      </div>

      {/* Character Snapshot Card with Provenance (ATF-06-05) */}
      <div
        style={{
          padding: "8px",
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          display: "grid",
          gridTemplateColumns: "1fr 1fr",
          gap: "4px 12px",
        }}
      >
        <div>
          <strong>Level:</strong>{" "}
          {character && character.level.quality === "verified" && character.level.value !== null
            ? `${character.level.value} (${character.level.quality})`
            : `— (${character?.level.quality ?? "unknown"})`}
        </div>
        <div>
          <strong>Vàng:</strong>{" "}
          <span
            className={
              character?.gold.quality === "verified" ? "atf-gold-verified" : ""
            }
          >
            {character &&
            (character.gold.quality === "verified" ||
              character.gold.quality === "stale") &&
            character.gold.value
              ? `${formatGoldViVn(character.gold.value)} (${character.gold.quality})`
              : `— (${character?.gold.quality ?? "unknown"})`}
          </span>
        </div>
        <div>
          <strong>HP:</strong>{" "}
          {character && character.hp.quality === "verified" && character.hp.value !== null
            ? `${character.hp.value}${character.maxHp ? `/${character.maxHp}` : ""}`
            : "—"}
        </div>
        <div>
          <strong>EXP:</strong>{" "}
          {character && character.exp.quality === "verified" && character.exp.value
            ? character.exp.value
            : "—"}
        </div>
        <div style={{ gridColumn: "1 / -1", color: "var(--atf-text-muted)", fontSize: "11px" }}>
          Nguồn: {character?.level.source ?? "screen"} · Quan sát lúc:{" "}
          {character?.level.observedAt ?? "—"} · Không suy diễn giá trị 0 khi chưa đọc được
        </div>
      </div>

      {/* Read-only Gold History Table (ATF-V5-10) */}
      <div
        style={{
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          overflow: "hidden",
        }}
      >
        <div
          style={{
            padding: "4px 8px",
            background: "var(--atf-table-header-bg)",
            fontWeight: 600,
            borderBottom: "1px solid var(--atf-border)",
          }}
        >
          Lịch sử quan sát Vàng (Read-only · chỉ tính delta khi cùng loại tiền & nhân vật)
        </div>
        <table className="atf-grid-table">
          <thead>
            <tr>
              <th>Thời điểm</th>
              <th className="atf-num-gold">Số vàng</th>
              <th>Độ tin cậy</th>
              <th>Nguồn</th>
              <th className="atf-num-center">Chênh lệch</th>
            </tr>
          </thead>
          <tbody>
            {goldHistory.length === 0 ? (
              <tr>
                <td colSpan={5} style={{ textAlign: "center", padding: "8px" }}>
                  Chưa có lịch sử quan sát vàng cho thiết bị này.
                </td>
              </tr>
            ) : (
              goldHistory.map((h) => (
                <tr key={h.id}>
                  <td>{h.observedAt.replace("T", " ").slice(0, 19)}</td>
                  <td className="atf-num-gold">
                    {formatGoldViVn(h.amountDecimal)}
                  </td>
                  <td>{h.quality}</td>
                  <td>{h.source}</td>
                  <td className="atf-num-center">
                    {h.comparableDelta ?? "Không so sánh"}
                  </td>
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
};
