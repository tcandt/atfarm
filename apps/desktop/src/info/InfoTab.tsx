import React from "react";
import {
  CharacterSnapshot,
  DeviceRecord,
  GoldHistoryEntry,
  TaskRun,
  deviceStatusLabelVi,
  formatGoldViVn,
  runStatusLabelVi,
} from "../contracts";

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
