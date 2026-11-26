import React, { useMemo, useRef, useEffect, useState } from "react";
import {
  CharacterSnapshot,
  DeviceRecord,
  GoldAggregateSummary,
  TaskRun,
  deviceStatusLabelVi,
  formatGoldViVn,
  runStatusLabelVi,
  sortDevicesNumeric,
} from "../contracts";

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
  characters,
  activeRuns,
  goldAggregate,
  focusedDeviceId,
  onFocusDevice,
  onToggleDeviceArmed,
  onToggleBulkApprovedArmed,
  onRefreshProbe,
  onAddEndpoint,
  onDisconnectDevice,
  onCaptureDevice,
}) => {
  const [searchQuery, setSearchQuery] = useState("");
  const [sortField, setSortField] = useState<"level" | "gold" | null>(null);
  const [sortDirection, setSortDirection] = useState<"asc" | "desc">("desc");
  const [showAddForm, setShowAddForm] = useState(false);
  const [newEndpoint, setNewEndpoint] = useState("192.168.1.168:5555");
  const [newAlias, setNewAlias] = useState("");
  const [openMenu, setOpenMenu] = useState<{
    deviceId: string;
    top: number;
    right: number;
  } | null>(null);

  useEffect(() => {
    const applyAction = (type: string) => {
      if (type === "device-menu") {
        setOpenMenu({ deviceId: "dev-s7", top: 45, right: 30 });
      } else {
        setOpenMenu(null);
      }
    };
    const onCustom = (e: any) => {
      if (e.detail?.type) applyAction(e.detail.type);
    };
    const onHash = () => {
      const hash = window.location.hash.replace(/^#/, "");
      if (hash) applyAction(hash);
    };
    window.addEventListener("atfarm-test-action", onCustom);
    window.addEventListener("hashchange", onHash);
    onHash();
    return () => {
      window.removeEventListener("atfarm-test-action", onCustom);
      window.removeEventListener("hashchange", onHash);
    };
  }, []);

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

  // ATF-V5-20: Mixed indeterminate state for header checkbox
  useEffect(() => {
    if (headerCheckboxRef.current) {
      headerCheckboxRef.current.indeterminate =
        armedApprovedCount > 0 && armedApprovedCount < approvedDevices.length;
    }
  }, [armedApprovedCount, approvedDevices.length]);

  const counts = useMemo(() => {
    let online = 0;
    let offline = 0;
    let unverified = 0;
    for (const d of devices) {
      if (d.status === "online") online++;
      else if (d.status === "offline") offline++;
      else unverified++;
    }
    return { online, offline, unverified };
  }, [devices]);

  // ATF-V5-04 & ATF-V5-08: Filter and numeric sort preserve stable IDs and never mutate arm/priority
  const visibleDevices = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const filtered = q
      ? devices.filter(
          (d) =>
            d.label.toLowerCase().includes(q) ||
            d.endpoint.toLowerCase().includes(q)
        )
      : devices;
    return sortDevicesNumeric(filtered, characters, sortField, sortDirection);
  }, [devices, characters, searchQuery, sortField, sortDirection]);

  const handleSortToggle = (field: "level" | "gold") => {
    if (sortField === field) {
      setSortDirection((prev) => (prev === "asc" ? "desc" : "asc"));
    } else {
      setSortField(field);
      setSortDirection("desc");
    }
  };

  return (
    <section
      className="atf-device-region"
      style={{ height: `${heightDip}px`, minHeight: "120px" }}
      aria-label="Danh sách thiết bị"
    >
      {/* Device Toolbar 30 DIP */}
      <div className="atf-device-toolbar">
        <div className="atf-toolbar-counts">
          <strong>Thiết bị ({devices.length})</strong>
          <span className="atf-badge atf-badge-online">
            Online: {counts.online}
          </span>
          <span className="atf-badge atf-badge-offline">
            Offline: {counts.offline}
          </span>
          <span>Chưa kiểm tra: {counts.unverified}</span>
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
            title="Kiểm tra kết nối ADB"
            onClick={() => onRefreshProbe()}
          >
            ↻
          </button>
          <button
            type="button"
            className="atf-btn-icon"
            title="Thêm IP thiết bị"
            onClick={() => setShowAddForm((v) => !v)}
          >
            +
          </button>
        </div>
      </div>

      {showAddForm && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: "6px",
            padding: "4px 8px",
            borderBottom: "1px solid var(--atf-border)",
            background: "var(--atf-canvas-bg)",
          }}
        >
          <input
            type="text"
            className="atf-input-compact"
            placeholder="IP:Port (vd 192.168.1.168:5555)"
            value={newEndpoint}
            onChange={(e) => setNewEndpoint(e.target.value)}
            style={{ width: "165px" }}
          />
          <input
            type="text"
            className="atf-input-compact"
            placeholder="Alias (tùy chọn)"
            value={newAlias}
            onChange={(e) => setNewAlias(e.target.value)}
            style={{ width: "130px" }}
          />
          <button
            type="button"
            className="atf-btn-small atf-btn-primary"
            onClick={() => {
              onAddEndpoint(newEndpoint, newAlias || undefined);
              setShowAddForm(false);
            }}
          >
            Thêm
          </button>
          <button
            type="button"
            className="atf-btn-small"
            onClick={() => setShowAddForm(false)}
          >
            Đóng
          </button>
        </div>
      )}

      {/* Single-line Device Table (ATF-V5-02) */}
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
                  title="Chọn/Bỏ chọn tất cả thiết bị đủ điều kiện trong allowlist"
                  onChange={(e) =>
                    onToggleBulkApprovedArmed(e.target.checked)
                  }
                />
              </th>
              <th>Thiết bị / ADB</th>
              <th style={{ width: "86px" }}>Kết nối</th>
              <th
                style={{ width: "52px", cursor: "pointer" }}
                className="atf-num-center"
                onClick={() => handleSortToggle("level")}
                title="Sắp xếp theo Level (Unknown cuối)"
              >
                Lv. {sortField === "level" ? (sortDirection === "asc" ? "▲" : "▼") : ""}
              </th>
              <th
                style={{ width: "96px", cursor: "pointer" }}
                className="atf-num-gold"
                onClick={() => handleSortToggle("gold")}
                title="Sắp xếp theo Vàng (Unknown cuối)"
              >
                Vàng {sortField === "gold" ? (sortDirection === "asc" ? "▲" : "▼") : ""}
              </th>
              <th style={{ width: "100px" }}>Hoạt động</th>
              <th style={{ width: "40px", textAlign: "center" }}>⋯</th>
            </tr>
          </thead>
          <tbody>
            {visibleDevices.length === 0 ? (
              <tr>
                <td colSpan={7} style={{ textAlign: "center", padding: "12px" }}>
                  Không có thiết bị phù hợp. Nhấn <strong>+</strong> để thêm IP ADB.
                </td>
              </tr>
            ) : (
              visibleDevices.map((dev) => {
                const snap = characters[dev.id];
                const run = activeRuns.find((r) => r.deviceId === dev.id);
                const isFocused = dev.id === focusedDeviceId;

                const lvDisplay =
                  snap && snap.level.quality === "verified" && snap.level.value !== null
                    ? String(snap.level.value)
                    : "—";

                const goldQuality = snap?.gold.quality ?? "unknown";
                const goldFormatted =
                  snap &&
                  (goldQuality === "verified" || goldQuality === "stale") &&
                  snap.gold.value
                    ? formatGoldViVn(snap.gold.value)
                    : "—";

                const workLabel =
                  dev.status === "offline"
                    ? "Chờ kết nối"
                    : run
                    ? (run.isMock || run.taskId?.includes("mock")
                        ? "Đang chạy (Mock)"
                        : runStatusLabelVi(run.status))
                    : dev.armed
                    ? "Chờ NV"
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
                        title={
                          dev.approved
                            ? "Tích để bật Auto Run cho thiết bị này"
                            : "Thiết bị ngoài allowlist MVP (chỉ đọc/không điều khiển)"
                        }
                        onChange={(e) =>
                          onToggleDeviceArmed(dev.id, e.target.checked)
                        }
                      />
                    </td>
                    <td title={`${dev.label} (${dev.endpoint})`}>
                      <strong>{dev.label}</strong>{" "}
                      <span style={{ color: "var(--atf-text-muted)", fontSize: "12px" }}>
                        {dev.endpoint}
                      </span>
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
                    <td
                      className="atf-num-center"
                      title={
                        snap?.level.reason ??
                        `Nguồn: ${snap?.level.source ?? "unknown"} (${
                          snap?.level.observedAt ?? "—"
                        })`
                      }
                    >
                      {lvDisplay}
                    </td>
                    <td
                      className={`atf-num-gold ${
                        goldQuality === "verified"
                          ? "atf-gold-verified"
                          : goldQuality === "stale"
                          ? "atf-gold-stale"
                          : ""
                      }`}
                      title={
                        goldQuality === "stale"
                          ? `Giá trị cũ (Stale) từ ${snap?.gold.observedAt} — không cộng vào Tổng vàng online`
                          : goldQuality === "verified"
                          ? `Đã xác minh lúc ${snap?.gold.observedAt}`
                          : snap?.gold.reason ?? "Chưa xác minh số vàng"
                      }
                    >
                      {goldFormatted}
                    </td>
                    <td title={run?.errorCode ? `Mã lỗi: ${run.errorCode}` : workLabel}>
                      {workLabel}
                    </td>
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
              })
            )}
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
                style={{
                  position: "fixed",
                  inset: 0,
                  zIndex: 999,
                }}
                onClick={() => setOpenMenu(null)}
              />
              <div
                className="atf-dropdown-menu"
                role="menu"
                aria-label={`Menu thiết bị ${menuDev.label}`}
                style={{
                  top: `${openMenu.top}px`,
                  right: `${openMenu.right}px`,
                }}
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
                  title={
                    isOnline
                      ? "Chụp ảnh màn hình hiện tại"
                      : "Thiết bị đang Offline"
                  }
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
                  title={
                    isOnline
                      ? "Xem màn hình qua Preview riêng"
                      : "Cần kết nối Online để mở Preview"
                  }
                  onClick={() => {
                    onFocusDevice(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Xem màn hình</span>
                  <span>▣</span>
                </button>
                <button
                  type="button"
                  className="atf-dropdown-item"
                  onClick={() => {
                    onFocusDevice(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Lịch sử & Thông tin</span>
                  <span>◷</span>
                </button>
                <div className="atf-dropdown-divider" />
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled
                  title="Đổi alias trực tiếp sẽ mở trong bản cập nhật kế tiếp"
                >
                  <span>Đổi alias</span>
                  <span style={{ fontSize: "10px" }}>Sắp mở</span>
                </button>
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled
                  title="Cấu hình riêng từng máy mở ở giai đoạn Multi-Device (G6)"
                >
                  <span>Cấu hình riêng</span>
                  <span style={{ fontSize: "10px" }}>G6</span>
                </button>
                <div className="atf-dropdown-divider" />
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled={!isOnline}
                  title={
                    isOnline
                      ? "Ngắt kết nối ADB phiên hiện tại"
                      : "Thiết bị chưa kết nối"
                  }
                  onClick={() => {
                    onDisconnectDevice(menuDev.id);
                    setOpenMenu(null);
                  }}
                >
                  <span>Ngắt kết nối</span>
                  <span>✕</span>
                </button>
                <button
                  type="button"
                  className="atf-dropdown-item"
                  disabled={menuDev.approved}
                  title={
                    menuDev.approved
                      ? "Không thể xóa thiết bị mặc định trong allowlist MVP"
                      : "Chưa hỗ trợ xóa trong MVP"
                  }
                >
                  <span>Xóa thiết bị</span>
                  <span style={{ fontSize: "10px" }}>Khóa MVP</span>
                </button>
              </div>
            </>
          );
        })()}

      {/* Summary Bar */}
      <div className="atf-device-summary-bar">
        <span>
          {totalArmedCount}/{devices.length} đã chọn
        </span>
        <span
          className={
            goldAggregate.verifiedCount > 0 ? "atf-gold-verified" : ""
          }
          title="Chỉ cộng dữ liệu vàng đã xác minh (Verified) còn tươi từ thiết bị Online, cùng đơn vị tiền tệ và không trùng nhân vật"
        >
          {goldAggregate.coverageLabel}
        </span>
      </div>
    </section>
  );
};
