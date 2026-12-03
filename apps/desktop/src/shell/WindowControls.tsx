import React from "react";
import { tauriClient } from "../api/tauriClient";

interface WindowControlsProps {
  onClose?: () => void;
  isLauncher?: boolean;
}

/**
 * Tauri v2 reliable Window Controls (Minimize, Maximize/Restore, Close).
 * Strictly isolated outside `data-tauri-drag-region` with `no-drag` and `stopPropagation`
 * so native drag regions never intercept button clicks (SPEC_01 E2E-01).
 */
export const WindowControls: React.FC<WindowControlsProps> = ({
  onClose,
  isLauncher = false,
}) => {
  const [isCloseHovered, setIsCloseHovered] = React.useState(false);

  const stopDragPropagation = (e: React.MouseEvent) => {
    e.stopPropagation();
  };

  const handleMinimize = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await tauriClient.winMinimize();
    } catch (err) {
      console.error("[WindowControls] Lỗi thu nhỏ taskbar:", err);
    }
  };

  const handleToggleMaximize = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      await tauriClient.winToggleMaximize();
    } catch (err) {
      console.error("[WindowControls] Lỗi phóng to/thu nhỏ:", err);
    }
  };

  const handleClose = async (e: React.MouseEvent) => {
    e.preventDefault();
    e.stopPropagation();
    try {
      if (onClose) {
        onClose();
      }
      await tauriClient.winCloseOrExit(isLauncher ? "launcher" : "dashboard");
    } catch (err) {
      console.error("[WindowControls] Lỗi đóng/thoát cửa sổ:", err);
    }
  };

  return (
    <div
      data-testid="window-controls"
      onMouseDown={stopDragPropagation}
      style={{
        display: "flex",
        alignItems: "stretch",
        height: "100%",
        WebkitAppRegion: "no-drag",
      } as React.CSSProperties}
    >
      {/* Minimize Button */}
      <button
        type="button"
        data-testid="btn-win-minimize"
        aria-label="Thu nhỏ cửa sổ"
        title="Hạ xuống Taskbar (Minimize)"
        onMouseDown={stopDragPropagation}
        onClick={handleMinimize}
        style={{
          width: "36px",
          height: "100%",
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          border: "none",
          background: "transparent",
          color: "var(--atf-text)",
          cursor: "pointer",
          fontSize: "14px",
          outline: "none",
          transition: "background 0.15s ease",
          WebkitAppRegion: "no-drag",
        } as React.CSSProperties}
        onMouseEnter={(e) =>
          (e.currentTarget.style.background =
            "var(--atf-hover-bg, rgba(128,128,128,0.15))")
        }
        onMouseLeave={(e) => (e.currentTarget.style.background = "transparent")}
      >
        &#8212;
      </button>

      {/* Maximize / Restore Button */}
      <button
        type="button"
        data-testid="btn-win-maximize"
        aria-label="Phóng to hoặc khôi phục cửa sổ"
        title="Phóng to / Thu nhỏ (Maximize)"
        onMouseDown={stopDragPropagation}
        onClick={handleToggleMaximize}
        style={{
          width: "36px",
          height: "100%",
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          border: "none",
          background: "transparent",
          color: "var(--atf-text)",
          cursor: "pointer",
          fontSize: "13px",
          outline: "none",
          transition: "background 0.15s ease",
          WebkitAppRegion: "no-drag",
        } as React.CSSProperties}
        onMouseEnter={(e) =>
          (e.currentTarget.style.background =
            "var(--atf-hover-bg, rgba(128,128,128,0.15))")
        }
        onMouseLeave={(e) => (e.currentTarget.style.background = "transparent")}
      >
        &#9633;
      </button>

      {/* Close Button */}
      <button
        type="button"
        data-testid="btn-win-close"
        aria-label="Đóng cửa sổ"
        title={
          isLauncher
            ? "Thoát hoàn toàn ứng dụng"
            : "Đóng bảng điều khiển (Về Launcher)"
        }
        onMouseDown={stopDragPropagation}
        onClick={handleClose}
        onMouseEnter={() => setIsCloseHovered(true)}
        onMouseLeave={() => setIsCloseHovered(false)}
        style={{
          width: "40px",
          height: "100%",
          display: "inline-flex",
          alignItems: "center",
          justifyContent: "center",
          border: "none",
          background: isCloseHovered ? "#EF4444" : "transparent",
          color: isCloseHovered ? "#FFFFFF" : "var(--atf-text)",
          cursor: "pointer",
          fontSize: "15px",
          fontWeight: 700,
          outline: "none",
          transition: "background 0.15s ease, color 0.15s ease",
          WebkitAppRegion: "no-drag",
        } as React.CSSProperties}
      >
        &#10005;
      </button>
    </div>
  );
};
