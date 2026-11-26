import React, { useState } from "react";
import { DeviceRecord, UtilitySettings } from "../contracts";

interface UtilitiesTabProps {
  device: DeviceRecord;
  utilities: UtilitySettings;
  onCaptureScreenshot: (deviceId: string) => void;
  onRunOcrDiagnostic: (deviceId: string) => void;
  onExportRedactedLogs: () => void;
  onSaveUtilities: (next: UtilitySettings) => string | null;
}

/**
 * Tab "Tiện ích" (Section 03.4, M06, ATF-06-01..06-03, ATF-V5-19).
 * Shared utility actor, read-only diagnostics enabled, unreviewed live combat/trade actions disabled.
 */
export const UtilitiesTab: React.FC<UtilitiesTabProps> = ({
  device,
  utilities,
  onCaptureScreenshot,
  onRunOcrDiagnostic,
  onExportRedactedLogs,
  onSaveUtilities,
}) => {
  const [draft, setDraft] = useState<UtilitySettings>(utilities);
  const [message, setMessage] = useState<string | null>(null);
  const [previewNote, setPreviewNote] = useState<string | null>(null);

  const isOnline = device.status === "online";

  const handleSave = () => {
    const err = onSaveUtilities(draft);
    if (err) {
      setMessage(err);
    } else {
      setMessage("Đã lưu thông số tiện ích hợp lệ (0–100%).");
    }
  };

  return (
    <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: "10px" }}>
      {/* Read-only Device Diagnostics (ATF-06-01..06-03) */}
      <div
        style={{
          padding: "8px",
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          display: "flex",
          flexDirection: "column",
          gap: "6px",
        }}
      >
        <strong>Chẩn đoán & Quan sát (Read-only · {device.label})</strong>
        <div style={{ display: "flex", flexWrap: "wrap", gap: "6px" }}>
          <button
            type="button"
            className="atf-btn-small atf-btn-primary"
            disabled={!isOnline}
            title={
              isOnline
                ? "Chụp ảnh màn hình PNG từ thiết bị hiện tại (ATF-06-01)"
                : "Thiết bị đang Offline — vui lòng kết nối lại"
            }
            onClick={() => onCaptureScreenshot(device.id)}
          >
            Chụp ảnh màn hình
          </button>
          <button
            type="button"
            className="atf-btn-small"
            disabled={!isOnline}
            title="Chạy kiểm tra OCR crop Level/Vàng/HP/EXP trên frame hiện tại (ATF-06-03)"
            onClick={() => onRunOcrDiagnostic(device.id)}
          >
            Kiểm tra OCR
          </button>
          <button
            type="button"
            className="atf-btn-small"
            onClick={() =>
              setPreviewNote(
                "Preview mở cửa sổ scrcpy riêng theo yêu cầu, không nhúng video liên tục vào cửa sổ chính (ATF-06-02)."
              )
            }
          >
            Xem màn hình (Preview riêng)
          </button>
          <button
            type="button"
            className="atf-btn-small"
            title="Xuất gói nhật ký đã che thông tin nhạy cảm (ATF-21-05)"
            onClick={onExportRedactedLogs}
          >
            Xuất nhật ký đã lọc
          </button>
        </div>
        {!isOnline && (
          <span style={{ fontSize: "11px", color: "var(--atf-warn)" }}>
            Thiết bị chưa Online. Nhấn ↻ trên thanh công cụ thiết bị để kết nối ADB trước khi chụp ảnh.
          </span>
        )}
        {previewNote && (
          <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
            {previewNote}
          </span>
        )}
      </div>

      {/* Reference Utility Configurations (Section 03.4 & ATF-V5-19) */}
      <div
        style={{
          padding: "8px",
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          display: "flex",
          flexDirection: "column",
          gap: "7px",
        }}
      >
        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <strong>Tiện ích chung (Dùng chung actor thiết bị)</strong>
          <span className="atf-badge atf-badge-warn">Chế độ tham chiếu MVP</span>
        </div>

        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "6px", fontSize: "12px" }}>
          <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "6px" }}>
            <span>Sửa trang bị dưới (%):</span>
            <input
              type="number"
              min={0}
              max={100}
              className="atf-input-compact"
              style={{ width: "60px" }}
              value={draft.repairBelowPct}
              onChange={(e) =>
                setDraft((p) => ({ ...p, repairBelowPct: Number(e.target.value) }))
              }
            />
          </label>

          <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "6px" }}>
            <span>Đợi hồi sinh (phút):</span>
            <input
              type="number"
              min={0}
              max={60}
              className="atf-input-compact"
              style={{ width: "60px" }}
              value={draft.reviveWaitMinutes}
              onChange={(e) =>
                setDraft((p) => ({
                  ...p,
                  reviveWaitMinutes: Number(e.target.value),
                }))
              }
            />
          </label>

          <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "6px" }}>
            <span>Hồi HP/Mana dưới (%):</span>
            <input
              type="number"
              min={0}
              max={100}
              className="atf-input-compact"
              style={{ width: "60px" }}
              value={draft.restoreHpMpPct}
              onChange={(e) =>
                setDraft((p) => ({ ...p, restoreHpMpPct: Number(e.target.value) }))
              }
            />
          </label>

          <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: "6px" }}>
            <span>Ngồi thiền đến (%):</span>
            <input
              type="number"
              min={0}
              max={100}
              className="atf-input-compact"
              style={{ width: "60px" }}
              value={draft.meditateUntilPct}
              onChange={(e) =>
                setDraft((p) => ({
                  ...p,
                  meditateUntilPct: Number(e.target.value),
                }))
              }
            />
          </label>
        </div>

        <div style={{ display: "flex", gap: "14px", fontSize: "12px", opacity: 0.7 }}>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={false} disabled />
            <span>Kỹ năng đánh thường (Chưa mở)</span>
          </label>
          <label style={{ display: "flex", alignItems: "center", gap: "6px" }}>
            <input type="checkbox" className="atf-checkbox" checked={false} disabled />
            <span>Trạng thái PK Hòa Bình (Chưa mở)</span>
          </label>
        </div>

        <div style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
          Các nhóm gửi vàng, thủ khố, bán đồ, Ngũ độc tà chú mặc định khóa trong MVP để bảo đảm an toàn tài nguyên.
        </div>

        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
          <span style={{ fontSize: "12px", color: "var(--atf-primary)" }}>
            {message ?? ""}
          </span>
          <button
            type="button"
            className="atf-btn-small atf-btn-primary"
            onClick={handleSave}
          >
            Lưu cấu hình tiện ích
          </button>
        </div>
      </div>
    </div>
  );
};
