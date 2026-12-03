import React, { useEffect, useState } from "react";
import { AppRegistry, AppSummary, tauriClient } from "../api/tauriClient";
import { WindowControls } from "../shell/WindowControls";

interface AppLauncherProps {
  onSelectApp: (appId: string) => void;
  currentTheme: "light" | "dark";
  onToggleTheme: () => void;
}

export const AppLauncher: React.FC<AppLauncherProps> = ({
  onSelectApp,
  currentTheme,
  onToggleTheme,
}) => {
  const [registry, setRegistry] = useState<AppRegistry | null>(null);
  const [loading, setLoading] = useState(true);
  const [hoveredAppId, setHoveredAppId] = useState<string | null>(null);

  useEffect(() => {
    let mounted = true;
    tauriClient.getProfileRegistry().then((reg) => {
      if (mounted) {
        setRegistry(reg);
        setLoading(false);
      }
    });
    return () => {
      mounted = false;
    };
  }, []);

  return (
    <div
      className="atf-launcher-container"
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100vh",
        background: "var(--atf-canvas-bg)",
        color: "var(--atf-text)",
        userSelect: "none",
        border: "1px solid var(--atf-border)",
      }}
    >
      {/* Top Header with Strictly Separated Drag Region & 3 Window Control Buttons */}
      <header
        style={{
          height: "38px",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 0 0 14px",
          borderBottom: "1px solid var(--atf-border)",
          background: "var(--atf-title-bg, #ffffff)",
          cursor: "default",
        }}
      >
        <div
          data-tauri-drag-region
          style={{
            display: "flex",
            alignItems: "center",
            gap: "10px",
            flex: 1,
            height: "100%",
            WebkitAppRegion: "drag",
          } as React.CSSProperties}
        >
          <span
            style={{
              fontWeight: 800,
              fontSize: "14px",
              letterSpacing: "0.5px",
              color: "var(--atf-primary)",
            }}
          >
            ATFARM RUNNER
          </span>
          <span
            className="atf-badge"
            style={{
              fontSize: "10px",
              background: "var(--atf-table-header-bg)",
              color: "var(--atf-text-muted)",
            }}
          >
            Multi-App E2E
          </span>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            height: "100%",
            WebkitAppRegion: "no-drag",
          } as React.CSSProperties}
        >
          <button
            type="button"
            className="atf-btn-icon"
            title="Đổi giao diện Sáng / Tối"
            onClick={onToggleTheme}
            style={{
              fontSize: "13px",
              width: "28px",
              height: "28px",
              marginRight: "8px",
              WebkitAppRegion: "no-drag",
            } as React.CSSProperties}
          >
            {currentTheme === "light" ? "🌙" : "☀️"}
          </button>

          {/* 3 Window Control Buttons: Minimize, Maximize, Close (exit app) */}
          <WindowControls isLauncher={true} />
        </div>
      </header>

      {/* Main Content Body */}
      <main
        style={{
          flex: 1,
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          padding: "24px 20px",
          overflowY: "auto",
        }}
      >
        <div style={{ textAlign: "center", marginBottom: "26px", maxWidth: "500px" }}>
          <h2
            style={{
              fontSize: "20px",
              fontWeight: 700,
              marginBottom: "8px",
              color: "var(--atf-text)",
            }}
          >
            Chọn Ứng Dụng Khởi Chạy
          </h2>
          <p style={{ fontSize: "13px", color: "var(--atf-text-muted)", margin: 0 }}>
            Hệ thống sẽ nạp toàn bộ kịch bản, bản đồ nhiệm vụ và dữ liệu tài khoản
            tương ứng với hồ sơ ứng dụng bạn chọn.
          </p>
        </div>

        {loading ? (
          <div style={{ fontSize: "13px", color: "var(--atf-text-muted)" }}>
            Đang tải danh sách ứng dụng...
          </div>
        ) : (
          <div
            style={{
              display: "flex",
              flexDirection: "column",
              gap: "14px",
              width: "100%",
              maxWidth: "560px",
            }}
          >
            {registry?.apps.map((app: AppSummary) => {
              const isKht2 = app.id === "kht2";
              const isHovered = hoveredAppId === app.id;

              return (
                <div
                  key={app.id}
                  onMouseEnter={() => setHoveredAppId(app.id)}
                  onMouseLeave={() => setHoveredAppId(null)}
                  onClick={() => onSelectApp(app.id)}
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "10px",
                    padding: "14px",
                    borderRadius: "8px",
                    border: isHovered
                      ? "1.5px solid var(--atf-primary)"
                      : "1px solid var(--atf-border)",
                    background: isHovered
                      ? "var(--atf-row-hover, rgba(0, 120, 212, 0.04))"
                      : "var(--atf-surface-bg, #ffffff)",
                    boxShadow: isHovered
                      ? "0 4px 12px rgba(0, 0, 0, 0.08)"
                      : "0 1px 3px rgba(0, 0, 0, 0.04)",
                    cursor: "pointer",
                    transition: "all 0.18s ease-in-out",
                  }}
                >
                  {/* Top: App icon & info */}
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "12px",
                      flex: 1,
                      minWidth: 0,
                    }}
                  >
                    <div
                      style={{
                        width: "40px",
                        height: "40px",
                        borderRadius: "10px",
                        background: isKht2
                          ? "linear-gradient(135deg, #0078d4, #2b88d8)"
                          : "linear-gradient(135deg, #d83b01, #ea4a1f)",
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "center",
                        color: "#fff",
                        fontWeight: 800,
                        fontSize: "15px",
                        flexShrink: 0,
                        boxShadow: "0 2px 6px rgba(0,0,0,0.15)",
                      }}
                    >
                      {isKht2 ? "K2" : "VH"}
                    </div>
                    <div style={{ flex: 1, minWidth: 0 }}>
                      <div
                        style={{
                          display: "flex",
                          alignItems: "center",
                          gap: "6px",
                          marginBottom: "3px",
                          flexWrap: "wrap",
                        }}
                      >
                        <span
                          style={{
                            fontWeight: 700,
                            fontSize: "14px",
                            whiteSpace: "nowrap",
                          }}
                        >
                          {app.name}
                        </span>
                        <span
                          className={`atf-badge ${
                            isKht2 ? "atf-badge-online" : "atf-badge-warn"
                          }`}
                          style={{ fontSize: "10px", whiteSpace: "nowrap" }}
                        >
                          {isKht2 ? "x86 · Live Ready" : "arm64-v8a"}
                        </span>
                      </div>
                      <div
                        style={{
                          fontSize: "11px",
                          color: "var(--atf-text-muted)",
                          fontFamily: "monospace",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        }}
                      >
                        {app.package}
                      </div>
                    </div>
                  </div>

                  {/* Bottom: Enter Dashboard Button - Guaranteed Single Line */}
                  <button
                    type="button"
                    className="atf-btn-small atf-btn-primary"
                    style={{
                      width: "100%",
                      whiteSpace: "nowrap",
                      flexShrink: 0,
                      height: "32px",
                      padding: "0 14px",
                      fontSize: "12.5px",
                      fontWeight: 600,
                      borderRadius: "6px",
                      display: "inline-flex",
                      alignItems: "center",
                      justifyContent: "center",
                      gap: "6px",
                      pointerEvents: "none",
                    }}
                  >
                    <span>Vào Bảng Điều Khiển</span>
                    <span style={{ fontSize: "15px", lineHeight: "1" }}>›</span>
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </main>

      {/* Footer Info */}
      <footer
        style={{
          height: "32px",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          borderTop: "1px solid var(--atf-border)",
          fontSize: "11px",
          color: "var(--atf-text-muted)",
          background: "var(--atf-surface-bg, #ffffff)",
        }}
      >
        <span>
          ATFarm Multi-Profile Android E2E Test Runner · State-Driven (No OCR)
        </span>
      </footer>
    </div>
  );
};
