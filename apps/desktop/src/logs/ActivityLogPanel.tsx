import React, { useState } from "react";
import { EventEnvelope } from "../contracts";

interface ActivityLogPanelProps {
  events: EventEnvelope[];
  heightDip?: number;
  onResizeHeightDip?: (nextHeightDip: number) => void;
  droppedPreviewCount?: number;
}

/**
 * Resizable & Collapsible bounded Activity Log panel (default 88 DIP, range 48–320 DIP, ATF-05-04, ATF-V5-03, ATF-V5-21).
 */
export const ActivityLogPanel: React.FC<ActivityLogPanelProps> = ({
  events,
  heightDip = 88,
  onResizeHeightDip,
  droppedPreviewCount = 0,
}) => {
  const [collapsed, setCollapsed] = useState(false);

  const handleDragStart = (e: React.MouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    const startY = e.clientY;
    const startHeight = collapsed ? 48 : heightDip;

    const onMove = (moveEvent: MouseEvent) => {
      // Dragging upward (moveEvent.clientY < startY) increases log panel height
      const delta = startY - moveEvent.clientY;
      const nextHeight = Math.min(320, Math.max(48, startHeight + delta));
      if (collapsed && delta > 6) {
        setCollapsed(false);
      }
      onResizeHeightDip?.(nextHeight);
    };

    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return (
    <section className="atf-log-panel" aria-label="Nhật ký hoạt động">
      {/* Top Splitter Handle for resizing the Activity Log */}
      <div
        className="atf-splitter atf-log-splitter"
        title="Kéo lên/xuống để thay đổi chiều cao Nhật ký hoạt động (Nhấp đúp để đặt lại 88px)"
        onMouseDown={handleDragStart}
        onDoubleClick={() => {
          setCollapsed(false);
          onResizeHeightDip?.(88);
        }}
      >
        ═══
      </div>
      <div
        className="atf-log-header"
        style={{ cursor: "row-resize" }}
        title="Kéo thanh tiêu đề để thay đổi chiều cao Nhật ký hoạt động"
        onMouseDown={handleDragStart}
      >
        <span>
          Nhật ký hoạt động ({events.length})
          {droppedPreviewCount > 0
            ? ` · Đã gộp ${droppedPreviewCount} sự kiện`
            : ""}
        </span>
        <button
          type="button"
          className="atf-btn-icon"
          style={{ height: "18px", padding: "0 5px", cursor: "pointer" }}
          title={collapsed ? "Mở rộng nhật ký" : "Thu gọn nhật ký"}
          onClick={() => setCollapsed((c) => !c)}
        >
          {collapsed ? "⌄" : "⌃"}
        </button>
      </div>
      {!collapsed && (
        <div
          className="atf-log-list"
          style={{ height: `${heightDip}px` }}
        >
          {events.map((ev) => {
            const timePart = ev.timestamp.includes("T")
              ? ev.timestamp.split("T")[1]?.slice(0, 8) ?? ev.timestamp
              : ev.timestamp;
            const payloadObj =
              typeof ev.payload === "object" && ev.payload !== null
                ? (ev.payload as Record<string, unknown>)
                : {};
            const msg =
              typeof payloadObj.message === "string"
                ? payloadObj.message
                : JSON.stringify(payloadObj);

            const sev =
              ev.severity ||
              (ev.type.includes("error") ||
              ev.type.includes("failed") ||
              ev.type.includes("rejected")
                ? "error"
                : ev.type.includes("blocked") || ev.type.includes("warn")
                ? "warn"
                : ev.type.includes("ready") ||
                  ev.type.includes("completed") ||
                  ev.type.includes("started")
                ? "success"
                : "info");

            return (
              <div
                key={`${ev.seq}-${ev.correlationId}`}
                className={`atf-log-item atf-log-${sev}`}
              >
                <span style={{ color: "var(--atf-text-muted)" }}>
                  [{timePart} #{ev.seq}]
                </span>{" "}
                <strong>[{ev.type}]</strong>{" "}
                {ev.deviceId ? `(${ev.deviceId}) ` : ""}
                <span>{msg}</span>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
};
