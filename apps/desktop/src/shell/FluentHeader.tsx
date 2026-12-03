import React from "react";
import { tauriClient } from "../api/tauriClient";

interface FluentHeaderProps {
  onMinimize?: () => void;
  onToggleMaximize?: () => void;
  onClose?: () => void;
}

/**
 * Fluent V5 single-line header (38 DIP).
 * Drag region is strictly isolated to `.atf-header-brand` and NEVER wraps window buttons (SPEC_01).
 */
export const FluentHeader: React.FC<FluentHeaderProps> = ({
  onMinimize,
  onToggleMaximize,
  onClose,
}) => {
  const handleMinimize = () => {
    if (onMinimize) return onMinimize();
    tauriClient.winMinimize().catch(() => {});
  };

  const handleMaximize = () => {
    if (onToggleMaximize) return onToggleMaximize();
    tauriClient.winToggleMaximize().catch(() => {});
  };

  const handleClose = () => {
    if (onClose) return onClose();
    tauriClient.winCloseOrExit("dashboard").catch(() => {});
  };

  return (
    <header className="atf-header">
      <div
        className="atf-header-brand"
        data-tauri-drag-region
        style={{ flex: 1, height: "100%", WebkitAppRegion: "drag" } as React.CSSProperties}
        onDoubleClick={handleMaximize}
      >
        <span className="atf-logo-box" aria-label="ATFarm Logo">
          A
        </span>
        <span className="atf-brand-title">ATFarm</span>
        <span className="atf-brand-divider" aria-hidden="true">
          │
        </span>
        <span
          className="atf-brand-game"
          title="Võ Hiệp Truyền Kỳ II Mobile (com.blackhole.jx2mobile v1.0.32)"
        >
          Võ Hiệp Truyền Kỳ II Mobile
        </span>
      </div>
      <div
        className="atf-window-controls"
        style={{ WebkitAppRegion: "no-drag" } as React.CSSProperties}
        onMouseDown={(e) => e.stopPropagation()}
      >
        <button
          type="button"
          className="atf-win-btn"
          title="Thu nhỏ"
          aria-label="Thu nhỏ"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={handleMinimize}
        >
          ─
        </button>
        <button
          type="button"
          className="atf-win-btn"
          title="Phóng to / Khôi phục"
          aria-label="Phóng to"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={handleMaximize}
        >
          □
        </button>
        <button
          type="button"
          className="atf-win-btn atf-win-btn-close"
          title="Đóng"
          aria-label="Đóng"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={handleClose}
        >
          ×
        </button>
      </div>
    </header>
  );
};
