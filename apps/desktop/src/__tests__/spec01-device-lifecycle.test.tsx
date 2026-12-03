import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import {
  DeviceLogEntry,
  DeviceRuntimeView,
  createInitialRuntimeSnapshot,
} from "../contracts";
import {
  DeviceGrid,
  Spec01DeviceGrid,
  Spec01DeviceRow,
} from "../devices/DeviceGrid";
import {
  ActivityLogPanel,
  filterDeviceLogs,
  logEntryReactKey,
} from "../logs/ActivityLogPanel";
import { Dashboard } from "../dashboard/Dashboard";

function findElementByTestId(
  node: React.ReactNode,
  testId: string
): React.ReactElement | null {
  if (!node || typeof node !== "object") return null;
  if (Array.isArray(node)) {
    for (const item of node) {
      const found = findElementByTestId(item, testId);
      if (found) return found;
    }
    return null;
  }
  if (React.isValidElement(node)) {
    const props = node.props as Record<string, any>;
    if (props["data-testid"] === testId) {
      return node;
    }
    if (props.children) {
      return findElementByTestId(props.children, testId);
    }
  }
  return null;
}

function extractButtonTextsFromHtml(html: string): string[] {
  const matches: string[] = [];
  const regex = /<button\b[^>]*>([\s\S]*?)<\/button>/gi;
  let m: RegExpExecArray | null;
  while ((m = regex.exec(html)) !== null) {
    const plain = m[1].replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
    matches.push(plain);
  }
  return matches;
}

const sampleRuntimeDevices: DeviceRuntimeView[] = [
  {
    device_id: "ld-0",
    ld_index: 0,
    display_name: "LDPlayer",
    enabled: false,
    state: "OFFLINE",
    powered_on: false,
    status_text: "OFFLINE",
    latest_log_line: null,
    active_task_id: null,
    updated_at_ms: 1700000000000,
  },
  {
    device_id: "ld-1",
    ld_index: 1,
    display_name: "LDPlayer-1",
    enabled: false,
    state: "READY_MONITORING",
    powered_on: true,
    status_text: "Sẵn sàng",
    latest_log_line: "Thiết bị sẵn sàng (ADB + Root + Game APK OK)",
    active_task_id: "nv-chinhtuyen",
    updated_at_ms: 1700000001000,
  },
];

describe("SPEC_01 Frontend & Contract Verification (F01..F04)", () => {
  it("F01: Strictly separates Row Focus click from Checkbox toggle_device_enabled", () => {
    const onSelectDevice = vi.fn();
    const onToggleDeviceEnabled = vi.fn();
    const stopPropagation = vi.fn();

    const rowTree = Spec01DeviceRow({
      dev: sampleRuntimeDevices[1], // ld-1 (LDPlayer-1)
      isSelected: false,
      onSelectDevice,
      onToggleDeviceEnabled,
    } as any);

    const rowLd1 = findElementByTestId(rowTree, "device-row-ld-1");
    expect(rowLd1).not.toBeNull();

    // Clicking LDPlayer-1 row MUST only call onSelectDevice("ld-1") and NEVER toggleDeviceEnabled
    (rowLd1!.props as any).onClick();
    expect(onSelectDevice).toHaveBeenCalledTimes(1);
    expect(onSelectDevice).toHaveBeenCalledWith("ld-1");
    expect(onToggleDeviceEnabled).not.toHaveBeenCalled();

    // Clicking checkbox cell MUST stop propagation so row focus is not re-triggered
    const checkboxCell = findElementByTestId(rowTree, "device-checkbox-cell-ld-1");
    expect(checkboxCell).not.toBeNull();
    (checkboxCell!.props as any).onClick({ stopPropagation });
    expect(stopPropagation).toHaveBeenCalledTimes(1);

    // Toggling checkbox MUST call onToggleDeviceEnabled("ld-1", true)
    const checkboxLd1 = findElementByTestId(rowTree, "device-checkbox-ld-1");
    expect(checkboxLd1).not.toBeNull();
    (checkboxLd1!.props as any).onChange({ target: { checked: true } });
    expect(onToggleDeviceEnabled).toHaveBeenCalledTimes(1);
    expect(onToggleDeviceEnabled).toHaveBeenCalledWith("ld-1", true);
    expect(onSelectDevice).toHaveBeenCalledTimes(1);
  });

  it("F02: Renders NO manual Start / Pause / Stop buttons in Dashboard or DeviceGrid (ADR-0001)", () => {
    const forbiddenPattern =
      /\b(start|pause|stop|bắt đầu|tạm dừng)\b/i;

    const specGridHtml = renderToStaticMarkup(
      <Spec01DeviceGrid
        devices={sampleRuntimeDevices}
        selectedDeviceId="ld-0"
        onSelectDevice={() => {}}
        onToggleDeviceEnabled={() => {}}
        onToggleAllDevices={() => {}}
        onArrangeWindows={() => {}}
        onRescanDevices={() => {}}
      />
    );
    const dashboardHtml = renderToStaticMarkup(
      <Dashboard
        appId="kht2"
        onBackToLauncher={() => {}}
        currentTheme="light"
        onToggleTheme={() => {}}
      />
    );

    const allButtonLabels = [
      ...extractButtonTextsFromHtml(specGridHtml),
      ...extractButtonTextsFromHtml(dashboardHtml),
    ];

    expect(allButtonLabels.length).toBeGreaterThan(0);
    for (const label of allButtonLabels) {
      expect(
        forbiddenPattern.test(label),
        `Forbidden manual run button found: "${label}"`
      ).toBe(false);
    }
  });

  it("F03: Compact Columns Policy hides resolution (960x540/1280x720) and IP (127.0.0.1/192.168.1.168) from main columns", () => {
    const specHtml = renderToStaticMarkup(
      <Spec01DeviceGrid
        devices={sampleRuntimeDevices}
        selectedDeviceId="ld-0"
        onSelectDevice={() => {}}
        onToggleDeviceEnabled={() => {}}
        onToggleAllDevices={() => {}}
      />
    );
    expect(specHtml).toContain("LDPlayer");
    expect(specHtml).toContain("LDPlayer-1");
    expect(specHtml).not.toContain("960x540");
    expect(specHtml).not.toContain("1280x720");
    expect(specHtml).not.toContain("127.0.0.1");

    const snap = createInitialRuntimeSnapshot();
    const legacyHtml = renderToStaticMarkup(
      <DeviceGrid
        heightDip={220}
        devices={snap.devices}
        characters={snap.characters}
        activeRuns={snap.activeRuns}
        goldAggregate={snap.goldAggregate}
        focusedDeviceId="dev-s7"
        onFocusDevice={() => {}}
        onToggleDeviceArmed={() => {}}
        onToggleBulkApprovedArmed={() => {}}
        onRefreshProbe={() => {}}
        onAddEndpoint={() => {}}
        onDisconnectDevice={() => {}}
        onCaptureDevice={() => {}}
      />
    );
    expect(legacyHtml).not.toContain("960x540");
    expect(legacyHtml).not.toContain("127.0.0.1");
    expect(legacyHtml).not.toContain("192.168.1.168");
  });

  it("F04: ActivityLogPanel filters [Tất cả] <-> [Riêng: LDPlayer-1] <-> [Chỉ lỗi] and renders (x5) dedup badge", () => {
    const sampleLogs: DeviceLogEntry[] = [
      {
        id: 1,
        timestamp_ms: 1700000000000,
        last_timestamp_ms: 1700000000000,
        device_id: "ld-0",
        device_name: "LDPlayer",
        level: "INFO",
        category: "EMULATOR",
        message: "Log riêng của LDPlayer 0",
        repeat_count: 1,
      },
      {
        id: 2,
        timestamp_ms: 1700000001000,
        last_timestamp_ms: 1700000009000,
        device_id: "ld-1",
        device_name: "LDPlayer-1",
        level: "INFO",
        category: "ADB",
        message: "Đang chờ Android khởi động xong...",
        repeat_count: 5,
      },
      {
        id: 3,
        timestamp_ms: 1700000010000,
        last_timestamp_ms: 1700000010000,
        device_id: "ld-1",
        device_name: "LDPlayer-1",
        level: "ERROR",
        category: "ADB",
        message: "Thiếu quyền Root — mở Cài đặt LDPlayer > Khác > Bật Root.",
        repeat_count: 1,
      },
    ];

    // Pure filter assertions
    expect(filterDeviceLogs(sampleLogs, "all", "ld-1", false)).toHaveLength(3);
    expect(filterDeviceLogs(sampleLogs, "selected", "ld-1", false)).toHaveLength(2);
    expect(
      filterDeviceLogs(sampleLogs, "selected", "ld-1", false).every(
        (e) => e.device_id === "ld-1"
      )
    ).toBe(true);
    expect(filterDeviceLogs(sampleLogs, "selected", "ld-1", true)).toHaveLength(1);

    // Render in [Tất cả] mode
    const allHtml = renderToStaticMarkup(
      <ActivityLogPanel
        deviceLogs={sampleLogs}
        selectedDeviceId="ld-1"
        selectedDeviceName="LDPlayer-1"
        filterScope="all"
      />
    );
    expect(allHtml).toContain("Log riêng của LDPlayer 0");
    expect(allHtml).toContain("Đang chờ Android khởi động xong...");
    expect(allHtml).toContain("(x5)");
    expect(allHtml).toContain("Riêng: LDPlayer-1");

    // Render in [Riêng: LDPlayer-1] mode -> ld-0 MUST be hidden, (x5) MUST be visible
    const selectedHtml = renderToStaticMarkup(
      <ActivityLogPanel
        deviceLogs={sampleLogs}
        selectedDeviceId="ld-1"
        selectedDeviceName="LDPlayer-1"
        filterScope="selected"
      />
    );
    expect(selectedHtml).not.toContain("Log riêng của LDPlayer 0");
    expect(selectedHtml).toContain("Đang chờ Android khởi động xong...");
    expect(selectedHtml).toContain("(x5)");
    expect(selectedHtml).toContain("Thiếu quyền Root");

    // Render in [Chỉ lỗi] mode -> only ERROR entry visible
    const errorHtml = renderToStaticMarkup(
      <ActivityLogPanel
        deviceLogs={sampleLogs}
        selectedDeviceId="ld-1"
        selectedDeviceName="LDPlayer-1"
        filterScope="selected"
        errorsOnly={true}
      />
    );
    expect(errorHtml).not.toContain("Đang chờ Android khởi động xong...");
    expect(errorHtml).toContain("Thiếu quyền Root");
  });

  it("F05 (Fix 5): Spec01DeviceRow hides duplicate OFFLINE summary text and shows non-duplicate summary", () => {
    // 1. OFFLINE with null latest_log_line -> badge shows OFFLINE once, progress cell is empty
    const htmlNull = renderToStaticMarkup(
      <Spec01DeviceRow
        dev={sampleRuntimeDevices[0]}
        isSelected={false}
        onSelectDevice={() => {}}
        onToggleDeviceEnabled={() => {}}
      />
    );
    const offlineMatchesNull = htmlNull.match(/OFFLINE/g) ?? [];
    expect(offlineMatchesNull).toHaveLength(1);

    // 2. OFFLINE with case-insensitive matching latest_log_line ("offline") -> still only 1 OFFLINE in badge
    const htmlDup = renderToStaticMarkup(
      <Spec01DeviceRow
        dev={{ ...sampleRuntimeDevices[0], latest_log_line: "offline" }}
        isSelected={false}
        onSelectDevice={() => {}}
        onToggleDeviceEnabled={() => {}}
      />
    );
    const offlineMatchesDup = htmlDup.match(/offline/gi) ?? [];
    expect(offlineMatchesDup).toHaveLength(1);

    // 3. READY_MONITORING with full summary -> badge shows "Sẵn sàng" and progress shows ready message
    const htmlReady = renderToStaticMarkup(
      <Spec01DeviceRow
        dev={sampleRuntimeDevices[1]}
        isSelected={true}
        onSelectDevice={() => {}}
        onToggleDeviceEnabled={() => {}}
      />
    );
    expect(htmlReady).toContain("Sẵn sàng");
    expect(htmlReady).toContain("Thiết bị sẵn sàng (ADB + Root + Game APK OK)");
  });

  it("F06 (Fix 6): ActivityLogPanel uses stable `${timestamp_ms}-${id}` React keys across restarts", () => {
    const restartLogs: DeviceLogEntry[] = [
      {
        id: 1,
        timestamp_ms: 1700000001000,
        last_timestamp_ms: 1700000001000,
        device_id: null,
        device_name: "Hệ thống",
        level: "INFO",
        category: "SYSTEM",
        message: "Phiên trước",
        repeat_count: 1,
      },
      {
        id: 1,
        timestamp_ms: 1700000099000,
        last_timestamp_ms: 1700000099000,
        device_id: null,
        device_name: "Hệ thống",
        level: "INFO",
        category: "SYSTEM",
        message: "Phiên mới",
        repeat_count: 1,
      },
    ];

    expect(logEntryReactKey(restartLogs[0])).toBe("1700000001000-1");
    expect(logEntryReactKey(restartLogs[1])).toBe("1700000099000-1");
    expect(logEntryReactKey(restartLogs[0])).not.toBe(
      logEntryReactKey(restartLogs[1])
    );

    const html = renderToStaticMarkup(
      <ActivityLogPanel deviceLogs={restartLogs} filterScope="all" />
    );
    expect(html).toContain('data-log-key="1700000001000-1"');
    expect(html).toContain('data-log-key="1700000099000-1"');
  });
});
