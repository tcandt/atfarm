import React, { useState } from "react";
import { AppSettings } from "../contracts";

interface SettingsDialogProps {
  settings: AppSettings;
  onSave: (next: AppSettings) => void;
  onClose: () => void;
}

/**
 * Single Settings modal/view triggered from footer gear icon (ATF-05-05).
 */
export const SettingsDialog: React.FC<SettingsDialogProps> = ({
  settings,
  onSave,
  onClose,
}) => {
  const [draft, setDraft] = useState<AppSettings>(settings);

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0, 0, 0, 0.35)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 50,
      }}
    >
      <div
        style={{
          width: "380px",
          background: "var(--atf-surface-bg)",
          border: "1px solid var(--atf-border)",
          borderRadius: "6px",
          padding: "12px",
          display: "flex",
          flexDirection: "column",
          gap: "10px",
          fontSize: "12px",
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            paddingBottom: "6px",
            borderBottom: "1px solid var(--atf-border)",
          }}
        >
          <strong>Cài đặt hệ thống ATFarm</strong>
          <button type="button" className="atf-btn-icon" onClick={onClose}>
            ×
          </button>
        </div>

        <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span>Giao diện (Theme):</span>
          <select
            className="atf-input-compact"
            value={draft.theme}
            onChange={(e) =>
              setDraft((p) => ({
                ...p,
                theme: e.target.value as "light" | "dark" | "system",
              }))
            }
          >
            <option value="light">Sáng</option>
            <option value="dark">Tối</option>
            <option value="system">Hệ thống</option>
          </select>
        </label>

        <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span>Thời hạn tươi của Vàng (TTL giây):</span>
          <input
            type="number"
            min={5}
            max={300}
            className="atf-input-compact"
            style={{ width: "80px" }}
            value={draft.goldTtlSeconds}
            onChange={(e) =>
              setDraft((p) => ({
                ...p,
                goldTtlSeconds: Math.max(5, Number(e.target.value)),
              }))
            }
          />
        </label>

        <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span>Thời hạn tươi của Level (TTL giây):</span>
          <input
            type="number"
            min={5}
            max={600}
            className="atf-input-compact"
            style={{ width: "80px" }}
            value={draft.levelTtlSeconds}
            onChange={(e) =>
              setDraft((p) => ({
                ...p,
                levelTtlSeconds: Math.max(5, Number(e.target.value)),
              }))
            }
          />
        </label>

        <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span>Hạn mức lưu trữ ảnh Evidence (MB):</span>
          <input
            type="number"
            min={50}
            max={2000}
            className="atf-input-compact"
            style={{ width: "80px" }}
            value={draft.storageQuotaMb}
            onChange={(e) =>
              setDraft((p) => ({
                ...p,
                storageQuotaMb: Math.max(50, Number(e.target.value)),
              }))
            }
          />
        </label>

        <label style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <span>Lưu ảnh lỗi (ngày):</span>
          <input
            type="number"
            min={1}
            max={90}
            className="atf-input-compact"
            style={{ width: "80px" }}
            value={draft.retentionFailureImageDays}
            onChange={(e) =>
              setDraft((p) => ({
                ...p,
                retentionFailureImageDays: Math.max(1, Number(e.target.value)),
              }))
            }
          />
        </label>

        <div
          style={{
            display: "flex",
            justifyContent: "flex-end",
            gap: "6px",
            paddingTop: "6px",
            borderTop: "1px solid var(--atf-border)",
          }}
        >
          <button type="button" className="atf-btn-small" onClick={onClose}>
            Hủy
          </button>
          <button
            type="button"
            className="atf-btn-small atf-btn-primary"
            onClick={() => {
              onSave(draft);
              onClose();
            }}
          >
            Lưu cài đặt
          </button>
        </div>
      </div>
    </div>
  );
};
