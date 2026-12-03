import React, { useEffect, useMemo, useRef, useState } from "react";
import {
  CharacterSnapshot,
  DeviceRecord,
  DeviceRuntimeView,
  DeviceState,
  GoldAggregateSummary,
  TaskRun,
  deviceStateLabelVi,
  deviceStatusLabelVi,
  runStatusLabelVi,
} from "../contracts";

/**
 * SPEC_01 Compact V5 Device Grid (Section 6.3).
 * Strict columns: [Checkbox] | [Icon + Tên giả lập] | [Badge Trạng thái] | [Dòng log ngắn mới nhất / Tiến độ] | [Menu ⋯]
 * - NEVER shows resolution (e.g. 960x540 / 1280x720) or IP:Port (127.0.0.1:xxxx) in main table columns (F03).
 * - NEVER renders Start / Pause / Stop buttons (F02, ADR-0001).
 * - Strictly separates Row Click (Focus profile) from Checkbox (toggle_device_enabled) (F01).
 */
export interface Spec01DeviceGridProps {
  devices: DeviceRuntimeView[];
  selectedDeviceId: string | null;
  onSelectDevice: (deviceId: string) => void;
  onToggleDeviceEnabled: (deviceId: string, enabled: boolean) => void;
  onToggleAllDevices: (enabled: boolean) => void;
  onArrangeWindows?: () => void;
  onRescanDevices?: () => void;
  onOpenDeviceMenu?: (
    dev: DeviceRuntimeView,
    anchor: { top: number; right: number }
  ) => void;
}

export function badgeStyleForState(state: DeviceState): {
  bg: string;
  fg: string;
  dot: string;
} {
  switch (state) {
    case "READY_MONITORING":
    case "RUNNING":
      return { bg: "rgba(34, 197, 94, 0.14)", fg: "#16a34a", dot: "●" };
    case "WAITING_FOR_TASK":
    case "WAITING_LAUNCH_SLOT":
    case "LAUNCHING_EMULATOR":
    case "CHECKING_ADB":
    case "WAITING_ANDROID_BOOT":
    case "CHECKING_ROOT_AND_APP":
    case "PAUSING":
      return { bg: "rgba(245, 158, 11, 0.16)", fg: "#d97706", dot: "◐" };
    case "PAUSED":
      return { bg: "rgba(100, 116, 139, 0.16)", fg: "#64748b", dot: "❚❚" };
    case "NEEDS_ATTENTION":
    case "ERROR":
      return { bg: "rgba(239, 68, 68, 0.15)", fg: "#dc2626", dot: "!" };
    case "OFFLINE":
    default:
      return { bg: "rgba(148, 163, 184, 0.14)", fg: "#64748b", dot: "○" };
  }
}

export interface Spec01DeviceRowProps {
  dev: DeviceRuntimeView;
  isSelected: boolean;
  onSelectDevice: (deviceId: string) => void;
  onToggleDeviceEnabled: (deviceId: string, enabled: boolean) => void;
  onOpenDeviceMenu?: (
    dev: DeviceRuntimeView,
    anchor: { top: number; right: number }
  ) => void;
}

export const Spec01DeviceRow: React.FC<Spec01DeviceRowProps> = ({
  dev,
  isSelected,
  onSelectDevice,
  onToggleDeviceEnabled,
  onOpenDeviceMenu,
}) => {
  const badge = badgeStyleForState(dev.state);
  const statusText = dev.status_text || deviceStateLabelVi(dev.state);
  const rawSummary = (dev.latest_log_line ?? "").trim();
  const latestLine =
    rawSummary.length > 0 &&
    rawSummary.toLowerCase() !== statusText.trim().toLowerCase()
      ? rawSummary
      : "";

  return (
    <div
      role="row"
      data-testid={`device-row-${dev.device_id}`}
      data-selected={isSelected ? "true" : "false"}
      onClick={() => onSelectDevice(dev.device_id)}
      style={{
        display: "flex",
        alignItems: "center",
        gap: "6px",
        height: "32px",
        padding: "0 6px",
        borderBottom: "1px solid var(--atf-border)",
        background: isSelected
          ? "var(--atf-row-focus, #e0e7ff)"
          : "transparent",
        cursor: "pointer",
      }}
    >
      {/* 1. Checkbox (isolated from row click!) */}
      <div
        data-testid={`device-checkbox-cell-${dev.device_id}`}
        onClick={(e) => e.stopPropagation()}
        style={{ display: "flex", alignItems: "center", flexShrink: 0 }}
      >
        <input
          type="checkbox"
          data-testid={`device-checkbox-${dev.device_id}`}
          className="atf-checkbox"
          checked={dev.enabled}
          onChange={(e) =>
            onToggleDeviceEnabled(dev.device_id, e.target.checked)
          }
          title="Tích để tự động khởi động & chạy tài khoản này"
        />
      </div>

      {/* 2. Icon + Tên giả lập (NO IP, NO Resolution) */}
      <div
        data-testid={`device-name-${dev.device_id}`}
        style={{
          display: "flex",
          alignItems: "center",
          gap: "5px",
          minWidth: "96px",
          maxWidth: "116px",
          flexShrink: 0,
        }}
        title={`${dev.display_name} (${dev.device_id})`}
      >
        <span
          style={{
            width: "18px",
            height: "18px",
            borderRadius: "4px",
            background: dev.powered_on
              ? "linear-gradient(135deg, #f59e0b, #d97706)"
              : "#94a3b8",
            color: "#ffffff",
            fontSize: "9px",
            fontWeight: 800,
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            flexShrink: 0,
          }}
        >
          LD
        </span>
        <span
          style={{
            fontWeight: 600,
            fontSize: "12px",
            overflow: "hidden",
            textOverflow: "ellipsis",
            whiteSpace: "nowrap",
          }}
        >
          {dev.display_name}
        </span>
      </div>

      {/* 3. Badge Trạng thái */}
      <span
        data-testid={`device-status-${dev.device_id}`}
        style={{
          fontSize: "10.5px",
          fontWeight: 600,
          padding: "1px 6px",
          borderRadius: "999px",
          background: badge.bg,
          color: badge.fg,
          whiteSpace: "nowrap",
          flexShrink: 0,
        }}
      >
        {badge.dot} {statusText}
      </span>

      {/* 4. Dòng log ngắn mới nhất / Tiến độ */}
      <div
        data-testid={`device-progress-${dev.device_id}`}
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: "11px",
          color: "var(--atf-text-muted)",
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        }}
        title={latestLine}
      >
        {latestLine}
      </div>

      {/* 5. Menu ⋯ */}
      {onOpenDeviceMenu && (
        <div
          onClick={(e) => e.stopPropagation()}
          style={{ flexShrink: 0 }}
        >
          <button
            type="button"
            data-testid={`device-menu-${dev.device_id}`}
            className="atf-btn-icon-lg"
            title="Mở menu thao tác giả lập"
            onClick={(e) => {
              e.stopPropagation();
              const rect = e.currentTarget.getBoundingClientRect();
              const top = Math.min(rect.bottom + 2, window.innerHeight - 280);
              const right = Math.max(8, window.innerWidth - rect.right);
              onOpenDeviceMenu(dev, { top, right });
            }}
          >
            ⋯
          </button>
        </div>
      )}
    </div>
  );
};

export const Spec01DeviceGrid: React.FC<Spec01DeviceGridProps> = ({
  devices,
  selectedDeviceId,
  onSelectDevice,
  onToggleDeviceEnabled,
  onToggleAllDevices,
  onArrangeWindows,
  onRescanDevices,
  onOpenDeviceMenu,
}) => {
  const allChecked = devices.length > 0 && devices.every((d) => d.enabled);
  const someChecked = devices.some((d) => d.enabled) && !allChecked;
  const allRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (allRef.current) {
      allRef.current.indeterminate = someChecked;
    }
  }, [someChecked]);

  return (
    <section
      data-testid="spec01-device-grid"
      aria-label="Danh sách thiết bị Compact V5"
      style={{
        borderBottom: "1px solid var(--atf-border)",
        background: "var(--atf-canvas-bg)",
        padding: "4px 8px",
        flexShrink: 0,
      }}
    >
      {/* Toolbar: All checkbox | Sắp xếp | Quét lại (NO Start/Pause buttons!) */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          marginBottom: "4px",
          padding: "0 4px",
        }}
      >
        <label
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: "6px",
            cursor: "pointer",
            fontSize: "12px",
            fontWeight: 600,
            color: "var(--atf-text)",
            userSelect: "none",
          }}
          title="Chọn hoặc bỏ chọn tất cả giả lập"
        >
          <input
            ref={allRef}
            type="checkbox"
            data-testid="checkbox-all-devices"
            className="atf-checkbox"
            checked={allChecked}
            disabled={devices.length === 0}
            onChange={(e) => onToggleAllDevices(e.target.checked)}
          />
          <span>All ({devices.length})</span>
        </label>

        <div style={{ display: "flex", alignItems: "center", gap: "4px" }}>
          {onArrangeWindows && (
            <button
              type="button"
              data-testid="btn-arrange-windows"
              className="atf-btn-small"
              onClick={onArrangeWindows}
              title="Sắp xếp lại vị trí các cửa sổ LDPlayer trên màn hình"
              style={{ fontWeight: 600, height: "22px", padding: "0 6px" }}
            >
              ⊞ Sắp xếp
            </button>
          )}
          {onRescanDevices && (
            <button
              type="button"
              data-testid="btn-rescan-devices"
              className="atf-btn-small"
              onClick={onRescanDevices}
              title="Quét lại danh sách giả lập LDPlayer"
              style={{ height: "22px", padding: "0 6px" }}
            >
              ↻ Quét lại
            </button>
          )}
        </div>
      </div>

      {/* Compact V5 Table: Checkbox | Icon+Name | Status Badge | Latest Log | Menu */}
      <div
        style={{
          minHeight: "140px",
          maxHeight: "260px",
          overflowY: "auto",
          border: "1px solid var(--atf-border)",
          borderRadius: "4px",
          background: "var(--atf-surface-bg, #ffffff)",
        }}
      >
        {devices.length === 0 ? (
          <div
            style={{
              textAlign: "center",
              padding: "14px 10px",
              color: "var(--atf-text-muted)",
              fontSize: "11.5px",
            }}
          >
            Không tìm thấy giả lập LDPlayer nào. Bấm <strong>Quét lại</strong> để kiểm tra.
          </div>
        ) : (
          devices.map((dev) => (
            <Spec01DeviceRow
              key={dev.device_id}
              dev={dev}
              isSelected={dev.device_id === selectedDeviceId}
              onSelectDevice={onSelectDevice}
              onToggleDeviceEnabled={onToggleDeviceEnabled}
              onOpenDeviceMenu={onOpenDeviceMenu}
            />
          ))
        )}
      </div>
    </section>
  );
};

// =========================================================================
// Legacy CompactShell DeviceGrid wrapper (also strictly conforms to Compact V5:
// NO resolution or IP column rendered in main table cells)
// =========================================================================

interface DeviceGridProps {
  heightDip: number;
  devices: DeviceRecord[];
  characters: Record<string, CharacterSnapshot>;
  activeRuns: TaskRun[];
  goldAggregate: GoldAggregateSummary;
  focusedDeviceId: string;
  onFocusDevice: (deviceId: string) => void;
  onToggleDeviceArmed: (deviceId: string, armed: boolean) => void;
  onToggleBulkApprovedArmed: (armed: boolean) => void;
  onRefreshProbe: (deviceId?: string) => void;
  onAddEndpoint: (endpoint: string, alias?: string) => void;
  onDisconnectDevice: (deviceId: string) => void;
  onCaptureDevice: (deviceId: string) => void;
}

export const DeviceGrid: React.FC<DeviceGridProps> = ({
  heightDip,
  devices,
  activeRuns,
  goldAggregate,
  focusedDeviceId,
  onFocusDevice,
  onToggleDeviceArmed,
  onToggleBulkApprovedArmed,
  onRefreshProbe,
  onDisconnectDevice,
  onCaptureDevice,
}) => {
  const [searchQuery, setSearchQuery] = useState("");
  const [openMenu, setOpenMenu] = useState<{
    deviceId: string;
    top: number;
    right: number;
  } | null>(null);

  const headerCheckboxRef = useRef<HTMLInputElement | null>(null);
  const approvedDevices = useMemo(
    () => devices.filter((d) => d.approved),
    [devices]
  );
  const armedApprovedCount = useMemo(
    () => approvedDevices.filter((d) => d.armed).length,
    [approvedDevices]
  );
  const totalArmedCount = useMemo(
    () => devices.filter((d) => d.armed).length,
    [devices]
  );

  useEffect(() => {
    if (headerCheckboxRef.current) {
      headerCheckboxRef.current.indeterminate =
        armedApprovedCount > 0 && armedApprovedCount < approvedDevices.length;
    }
  }, [armedApprovedCount, approvedDevices.length]);

  const visibleDevices = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return q
      ? devices.filter((d) => d.label.toLowerCase().includes(q))
      : devices;
  }, [devices, searchQuery]);

  return (
    <section
      className="atf-device-region"
      style={{ height: `${heightDip}px`, minHeight: "120px" }}
      aria-label="Danh sách thiết bị"
    >
      <div className="atf-device-toolbar">
        <div className="atf-toolbar-counts">
          <strong>Thiết bị ({devices.length})</strong>
        </div>
        <div className="atf-toolbar-actions">
          <input
            type="search"
            className="atf-input-compact"
            placeholder="⌕ Tìm thiết bị..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            style={{ width: "128px" }}
            aria-label="Tìm thiết bị"
          />
          <button
            type="button"
            className="atf-btn-icon"
            title="Quét lại kết nối"
            onClick={() => onRefreshProbe()}
          >
            ↻
          </button>
        </div>
      </div>

      <div className="atf-table-scroll">
        <table className="atf-grid-table">
          <thead>
            <tr>
              <th style={{ width: "28px", textAlign: "center" }}>
                <input
                  ref={headerCheckboxRef}
                  type="checkbox"
                  className="atf-checkbox"
                  checked={
                    approvedDevices.length > 0 &&
                    armedApprovedCount === approvedDevices.length
                  }
                  disabled={approvedDevices.length === 0}
                  title="Chọn/Bỏ chọn tất cả thiết bị"
                  onChange={(e) => onToggleBulkApprovedArmed(e.target.checked)}
                />
              </th>
              <th>Giả lập</th>
              <th style={{ width: "96px" }}>Trạng thái</th>
              <th>Tiến độ</th>
              <th style={{ width: "40px", textAlign: "center" }}>⋯</th>
            </tr>
          </thead>
          <tbody>
            {visibleDevices.map((dev) => {
              const run = activeRuns.find((r) => r.deviceId === dev.id);
              const isFocused = dev.id === focusedDeviceId;
              const workLabel =
                dev.status === "offline"
                  ? "Chờ kết nối"
                  : run
                  ? runStatusLabelVi(run.status)
                  : dev.armed
                  ? "Chờ chọn NV"
                  : "Tắt";

              return (
                <tr
                  key={dev.id}
                  className={`atf-device-row ${
                    isFocused ? "atf-device-row-focused" : ""
                  }`}
                  onClick={() => onFocusDevice(dev.id)}
                >
                  <td
                    style={{ textAlign: "center" }}
                    onClick={(e) => e.stopPropagation()}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={dev.armed}
                      disabled={!dev.approved}
                      onChange={(e) =>
                        onToggleDeviceArmed(dev.id, e.target.checked)
                      }
                    />
                  </td>
                  <td title={dev.label}>
                    <strong>{dev.label}</strong>
                  </td>
                  <td>
                    <span
                      className={`atf-badge ${
                        dev.status === "online"
                          ? "atf-badge-online"
                          : dev.status === "unauthorized" || dev.status === "error"
                          ? "atf-badge-danger"
                          : "atf-badge-offline"
                      }`}
                    >
                      {dev.status === "online" ? "●" : "○"}{" "}
                      {deviceStatusLabelVi(dev.status)}
                    </span>
                  </td>
                  <td>{workLabel}</td>
                  <td
                    className="atf-cell-menu"
                    style={{ textAlign: "center" }}
                    onClick={(e) => e.stopPropagation()}
                  >
                    <button
                      type="button"
                      className="atf-btn-icon"
                      style={{ height: "20px", padding: "0 4px" }}
                      title="Menu thiết bị"
                      onClick={(e) => {
                        const rect = e.currentTarget.getBoundingClientRect();
                        setOpenMenu((prev) =>
                          prev?.deviceId === dev.id
                            ? null
                            : {
                                deviceId: dev.id,
                                top: rect.bottom + 4,
                                right: Math.max(8, window.innerWidth - rect.right),
                              }
                        );
                      }}
                    >
                      ⋯
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {openMenu &&
        (() => {
          const menuDev = devices.find((d) => d.id === openMenu.deviceId);
          if (!menuDev) return null;
          const isOnline = menuDev.status === "online";
          return (
            <>
              <div
                style={{ position: "fixed", inset: 0, zIndex: 999 }}
                onClick={() => setOpenMenu(null)}
              />
              <div
                className="atf-dropdown-menu"
                role="menu"
                style={{ top: `${openMenu.top}px`, right: `${openMenu.right}px` }}
              >
                <button
                  type="button"
                  className="atf-dropdown-item"
                  onClick={() => {
                    onRefreshProbe(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Kết nối lại</span>
                  <span>↻</span>
                </button>
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled={!isOnline}
                  onClick={() => {
                    onCaptureDevice(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Chụp ảnh</span>
                  <span>📷</span>
                </button>
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled={!isOnline}
                  onClick={() => {
                    onDisconnectDevice(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Ngắt kết nối</span>
                  <span>✕</span>
                </button>
              </div>
            </>
          );
        })()}

      <div className="atf-device-summary-bar">
        <span>
          {totalArmedCount}/{devices.length} đã chọn
        </span>
        <span>{goldAggregate.coverageLabel}</span>
      </div>
    </section>
  );
};
