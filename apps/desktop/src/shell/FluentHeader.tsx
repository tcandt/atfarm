import React from "react";

interface FluentHeaderProps {
  onMinimize?: () => void;
  onToggleMaximize?: () => void;
  onClose?: () => void;
}

/**
 * Fluent V5 single-line header (38 DIP, logo 23×23 DIP, ATFarm 14px semibold, divider, game name).
 * Draggable only on empty title region, never on buttons (ATF-01-03, ATF-V5-01).
 */
export const FluentHeader: React.FC<FluentHeaderProps> = ({
  onMinimize,
  onToggleMaximize,
  onClose,
}) => {
  return (
    <header
      className="atf-header"
      data-tauri-drag-region="true"
      onDoubleClick={(e) => {
        if ((e.target as HTMLElement).closest("button")) return;
        onToggleMaximize?.();
      }}
    >
      <div className="atf-header-brand" data-tauri-drag-region="true">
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
      <div className="atf-window-controls">
        <button
          type="button"
          className="atf-win-btn"
          title="Thu nhỏ"
          aria-label="Thu nhỏ"
          onClick={onMinimize}
        >
          ─
        </button>
        <button
          type="button"
          className="atf-win-btn"
          title="Phóng to / Khôi phục"
          aria-label="Phóng to"
          onClick={onToggleMaximize}
        >
          □
        </button>
        <button
          type="button"
          className="atf-win-btn atf-win-btn-close"
          title="Đóng"
          aria-label="Đóng"
          onClick={onClose}
        >
          ×
        </button>
      </div>
    </header>
  );
};
