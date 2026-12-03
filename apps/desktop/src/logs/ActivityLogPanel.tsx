import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  DeviceLogEntry,
  EventEnvelope,
  formatDeviceLogLine,
  formatEpochTimeHHMMSS,
} from "../contracts";

export type LogFilterScope = "all" | "selected";

export interface ActivityLogPanelProps {
  /** SPEC_01 per-device real-time logs */
  deviceLogs?: DeviceLogEntry[];
  /** Currently focused device id (for `[Riêng: <Tên LD đang chọn>]` filter) */
  selectedDeviceId?: string | null;
  selectedDeviceName?: string | null;
  /** Controlled or default filter scope */
  filterScope?: LogFilterScope;
  onFilterScopeChange?: (scope: LogFilterScope) => void;
  /** Controlled or default errors-only filter */
  errorsOnly?: boolean;
  onErrorsOnlyChange?: (only: boolean) => void;
  /** Clear logs callback (clears in-memory buffer only, never deletes .jsonl on disk) */
  onClearLogs?: (deviceId?: string) => void;
  /** Legacy CompactShell events support */
  events?: EventEnvelope[];
  heightDip?: number;
  onResizeHeightDip?: (nextHeightDip: number) => void;
  droppedPreviewCount?: number;
}

export function logEntryReactKey(
  entry: Pick<DeviceLogEntry, "timestamp_ms" | "id">
): string {
  return `${entry.timestamp_ms}-${entry.id}`;
}

/**
 * Pure filtering helper exported for deterministic unit testing (SPEC_01 F04).
 */
export function filterDeviceLogs(
  logs: DeviceLogEntry[],
  scope: LogFilterScope,
  selectedDeviceId: string | null | undefined,
  errorsOnly: boolean
): DeviceLogEntry[] {
  return logs.filter((entry) => {
    if (scope === "selected" && selectedDeviceId) {
      if (entry.device_id !== selectedDeviceId) return false;
    }
    if (errorsOnly && entry.level !== "ERROR") {
      return false;
    }
    return true;
  });
}

/**
 * SPEC_01 Real-Time Per-Device Activity Log Panel (Section 6.3):
 * - Filter tabs: `[Tất cả]` | `[Riêng: <Tên LD đang chọn>]` | `[Chỉ lỗi]`
 * - Actions: `Sao chép`, `Xóa log hiển thị`, `Mở rộng / Thu gọn`, `Đóng/Mở`
 * - Dedup repeat badge `(xN)`
 * - Drag-to-resize height handle
 * - Smart Auto-Scroll (only scrolls to bottom when near bottom; shows `↓ Log mới` when scrolled up)
 */
export const ActivityLogPanel: React.FC<ActivityLogPanelProps> = ({
  deviceLogs,
  selectedDeviceId = null,
  selectedDeviceName = null,
  filterScope: controlledScope,
  onFilterScopeChange,
  errorsOnly: controlledErrorsOnly,
  onErrorsOnlyChange,
  onClearLogs,
  events,
  heightDip = 128,
  onResizeHeightDip,
  droppedPreviewCount = 0,
}) => {
  const [collapsed, setCollapsed] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [internalScope, setInternalScope] = useState<LogFilterScope>("all");
  const [internalErrorsOnly, setInternalErrorsOnly] = useState(false);
  const [copiedNotice, setCopiedNotice] = useState(false);
  const [isNearBottom, setIsNearBottom] = useState(true);
  const [hasUnreadBelow, setHasUnreadBelow] = useState(false);

  const listRef = useRef<HTMLDivElement | null>(null);
  const activeScope = controlledScope ?? internalScope;
  const activeErrorsOnly = controlledErrorsOnly ?? internalErrorsOnly;

  const setScope = (next: LogFilterScope) => {
    if (onFilterScopeChange) onFilterScopeChange(next);
    else setInternalScope(next);
  };

  const setErrorsOnly = (next: boolean) => {
    if (onErrorsOnlyChange) onErrorsOnlyChange(next);
    else setInternalErrorsOnly(next);
  };

  // Normalize legacy EventEnvelope[] into DeviceLogEntry[] if deviceLogs not provided
  const normalizedLogs: DeviceLogEntry[] = useMemo(() => {
    if (deviceLogs) return deviceLogs;
    if (!events) return [];
    return events.map((ev) => {
      const payloadObj =
        typeof ev.payload === "object" && ev.payload !== null
          ? (ev.payload as Record<string, unknown>)
          : {};
      const msg =
        typeof payloadObj.message === "string"
          ? payloadObj.message
          : JSON.stringify(payloadObj);
      const sev = (ev.severity || "info").toUpperCase();
      const level =
        sev === "ERROR" || sev === "WARN" || sev === "SUCCESS" || sev === "DEBUG"
          ? sev
          : "INFO";
      const ts = Date.parse(ev.timestamp) || Date.now();
      return {
        id: ev.seq,
        timestamp_ms: ts,
        last_timestamp_ms: ts,
        device_id: ev.deviceId ?? null,
        device_name: ev.deviceId || "Hệ thống",
        level,
        category: "SYSTEM",
        message: msg,
        repeat_count: 1,
      };
    });
  }, [deviceLogs, events]);

  const filteredLogs = useMemo(
    () =>
      filterDeviceLogs(
        normalizedLogs,
        activeScope,
        selectedDeviceId,
        activeErrorsOnly
      ),
    [normalizedLogs, activeScope, selectedDeviceId, activeErrorsOnly]
  );

  // Smart Auto-Scroll (Section 6.3)
  useEffect(() => {
    const el = listRef.current;
    if (!el || collapsed) return;
    if (isNearBottom) {
      el.scrollTop = el.scrollHeight;
      setHasUnreadBelow(false);
    } else if (filteredLogs.length > 0) {
      setHasUnreadBelow(true);
    }
  }, [filteredLogs, collapsed, isNearBottom]);

  const handleScroll = () => {
    const el = listRef.current;
    if (!el) return;
    const distanceFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
    const near = distanceFromBottom <= 24;
    setIsNearBottom(near);
    if (near) {
      setHasUnreadBelow(false);
    }
  };

  const scrollToBottom = () => {
    const el = listRef.current;
    if (el) {
      el.scrollTop = el.scrollHeight;
    }
    setIsNearBottom(true);
    setHasUnreadBelow(false);
  };

  const handleCopy = async () => {
    const text = filteredLogs.map(formatDeviceLogLine).join("\n");
    try {
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        await navigator.clipboard.writeText(text);
      }
      setCopiedNotice(true);
      setTimeout(() => setCopiedNotice(false), 1500);
    } catch {
      // Ignore clipboard failures in headless/non-secure contexts
    }
  };

  const handleDragStart = (e: React.MouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    const startY = e.clientY;
    const startHeight = collapsed ? 80 : expanded ? 300 : heightDip;

    const onMove = (moveEvent: MouseEvent) => {
      const delta = startY - moveEvent.clientY;
      const nextHeight = Math.min(360, Math.max(64, startHeight + delta));
      if (collapsed && delta > 6) {
        setCollapsed(false);
      }
      setExpanded(false);
      onResizeHeightDip?.(nextHeight);
    };

    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const effectiveHeight = expanded ? 280 : heightDip;
  const selectedLabel = selectedDeviceName || selectedDeviceId || "Chưa chọn";

  return (
    <section
      className="atf-log-panel"
      data-testid="activity-log-panel"
      aria-label="Nhật ký thời gian thực"
      style={{
        display: "flex",
        flexDirection: "column",
        flexShrink: 0,
        borderTop: "1px solid var(--atf-border)",
        background: "#0f172a",
        color: "#e2e8f0",
        position: "relative",
      }}
    >
      {/* Top Drag Resize Handle */}
      <div
        className="atf-splitter atf-log-splitter"
        title="Kéo lên/xuống để thay đổi chiều cao khung Nhật ký"
        onMouseDown={handleDragStart}
        onDoubleClick={() => {
          setCollapsed(false);
          setExpanded(false);
          onResizeHeightDip?.(128);
        }}
        style={{
          height: "6px",
          cursor: "ns-resize",
          background: "#1e293b",
          display: "flex",
          alignItems: "center",
          justifyContent: "center",
          fontSize: "9px",
          color: "#64748b",
          userSelect: "none",
        }}
      >
        ═══
      </div>

      {/* Header Toolbar */}
      <div
        onMouseDown={handleDragStart}
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: "4px",
          padding: "3px 6px",
          background: "#1e293b",
          borderBottom: "1px solid #334155",
          fontSize: "11px",
          flexWrap: "wrap",
          cursor: "ns-resize",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: "4px", flexWrap: "wrap" }}>
          <strong style={{ color: "#f8fafc", marginRight: "4px" }}>
            Nhật ký thời gian thực ({filteredLogs.length})
          </strong>
          {droppedPreviewCount > 0 && (
            <span style={{ color: "#94a3b8" }}>· gộp {droppedPreviewCount}</span>
          )}

          {/* Filter: Tất cả */}
          <button
            type="button"
            data-testid="log-filter-all"
            onClick={() => setScope("all")}
            style={{
              padding: "1px 6px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: activeScope === "all" ? "#2563eb" : "#0f172a",
              color: "#f8fafc",
              cursor: "pointer",
            }}
          >
            Tất cả
          </button>

          {/* Filter: Riêng thiết bị đang chọn */}
          <button
            type="button"
            data-testid="log-filter-selected"
            disabled={!selectedDeviceId}
            onClick={() => setScope("selected")}
            title={
              selectedDeviceId
                ? `Chỉ hiển thị nhật ký của ${selectedLabel}`
                : "Chọn 1 giả lập ở bảng trên để lọc riêng"
            }
            style={{
              padding: "1px 6px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: activeScope === "selected" ? "#2563eb" : "#0f172a",
              color: selectedDeviceId ? "#f8fafc" : "#64748b",
              cursor: selectedDeviceId ? "pointer" : "not-allowed",
              maxWidth: "130px",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            Riêng: {selectedLabel}
          </button>

          {/* Filter: Chỉ lỗi */}
          <button
            type="button"
            data-testid="log-filter-errors"
            onClick={() => setErrorsOnly(!activeErrorsOnly)}
            style={{
              padding: "1px 6px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: activeErrorsOnly ? "1px solid #ef4444" : "1px solid #475569",
              background: activeErrorsOnly ? "#b91c1c" : "#0f172a",
              color: "#f8fafc",
              cursor: "pointer",
            }}
          >
            Chỉ lỗi
          </button>
        </div>

        {/* Right Controls: Sao chép, Xóa log, Mở rộng/Thu gọn, Đóng/Mở */}
        <div style={{ display: "flex", alignItems: "center", gap: "3px" }}>
          <button
            type="button"
            data-testid="log-btn-copy"
            title="Sao chép nhật ký đang hiển thị"
            onClick={handleCopy}
            style={{
              padding: "1px 5px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: "#0f172a",
              color: "#cbd5e1",
              cursor: "pointer",
            }}
          >
            {copiedNotice ? "✓ Đã chép" : "Sao chép"}
          </button>
          <button
            type="button"
            data-testid="log-btn-clear"
            title="Xóa log hiển thị (không xóa file .jsonl trên đĩa)"
            onClick={() =>
              onClearLogs?.(
                activeScope === "selected" ? selectedDeviceId ?? undefined : undefined
              )
            }
            style={{
              padding: "1px 5px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: "#0f172a",
              color: "#cbd5e1",
              cursor: "pointer",
            }}
          >
            Xóa
          </button>
          <button
            type="button"
            data-testid="log-btn-expand"
            title={expanded ? "Thu gọn chiều cao" : "Mở rộng chiều cao"}
            onClick={() => {
              setCollapsed(false);
              setExpanded((v) => !v);
            }}
            style={{
              padding: "1px 5px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: "#0f172a",
              color: "#cbd5e1",
              cursor: "pointer",
            }}
          >
            {expanded ? "Thu gọn" : "Mở rộng"}
          </button>
          <button
            type="button"
            data-testid="log-btn-collapse"
            title={collapsed ? "Mở khung nhật ký" : "Đóng khung nhật ký"}
            onClick={() => setCollapsed((c) => !c)}
            style={{
              padding: "1px 5px",
              fontSize: "10.5px",
              borderRadius: "3px",
              border: "1px solid #475569",
              background: "#0f172a",
              color: "#cbd5e1",
              cursor: "pointer",
            }}
          >
            {collapsed ? "Mở" : "Đóng"}
          </button>
        </div>
      </div>

      {/* Scrollable Log Body */}
      {!collapsed && (
        <div
          ref={listRef}
          data-testid="log-list-body"
          onScroll={handleScroll}
          style={{
            height: `${effectiveHeight}px`,
            overflowY: "auto",
            padding: "5px 8px",
            fontFamily: "Consolas, 'Courier New', monospace",
            fontSize: "11px",
            lineHeight: "1.45",
            userSelect: "text",
          }}
        >
          {filteredLogs.length === 0 ? (
            <div style={{ color: "#64748b", fontStyle: "italic" }}>
              Chưa có nhật ký nào phù hợp bộ lọc hiện tại.
            </div>
          ) : (
            filteredLogs.map((entry) => {
              const color =
                entry.level === "ERROR"
                  ? "#f87171"
                  : entry.level === "SUCCESS"
                  ? "#4ade80"
                  : entry.level === "WARN"
                  ? "#fbbf24"
                  : "#e2e8f0";
              const ts = formatEpochTimeHHMMSS(
                entry.last_timestamp_ms || entry.timestamp_ms
              );

              const rowKey = logEntryReactKey(entry);
              return (
                <div
                  key={rowKey}
                  data-log-key={rowKey}
                  data-testid={`log-entry-${entry.id}`}
                  style={{ color, marginBottom: "2px", wordBreak: "break-word" }}
                >
                  <span style={{ color: "#94a3b8" }}>[{ts}]</span>{" "}
                  <span style={{ color: "#60a5fa", fontWeight: 600 }}>
                    [{entry.device_name}]
                  </span>{" "}
                  <span>{entry.message}</span>
                  {entry.repeat_count > 1 && (
                    <span
                      data-testid={`log-dedup-badge-${entry.id}`}
                      style={{
                        marginLeft: "5px",
                        padding: "0 4px",
                        borderRadius: "999px",
                        background: "rgba(148, 163, 184, 0.25)",
                        color: "#f8fafc",
                        fontSize: "10px",
                        fontWeight: 700,
                      }}
                    >
                      (x{entry.repeat_count})
                    </span>
                  )}
                </div>
              );
            })
          )}

          {hasUnreadBelow && (
            <button
              type="button"
              data-testid="log-jump-bottom"
              onClick={scrollToBottom}
              style={{
                position: "sticky",
                bottom: "4px",
                left: "calc(100% - 76px)",
                padding: "2px 8px",
                fontSize: "10.5px",
                fontWeight: 700,
                borderRadius: "999px",
                border: "none",
                background: "#2563eb",
                color: "#ffffff",
                cursor: "pointer",
                boxShadow: "0 2px 6px rgba(0,0,0,0.35)",
              }}
            >
              ↓ Log mới
            </button>
          )}
        </div>
      )}
    </section>
  );
};
