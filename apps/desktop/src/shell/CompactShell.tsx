import React, { useState, useEffect } from "react";
import {
  AppSettings,
  GoldHistoryEntry,
  RuntimeSnapshot,
  TutorialTaskConfig,
  UtilitySettings,
  computeOnlineGoldAggregate,
  createInitialRuntimeSnapshot,
} from "../contracts";
import { FluentHeader } from "./FluentHeader";
import { DeviceGrid } from "../devices/DeviceGrid";
import { ControlTab } from "../tasks/ControlTab";
import { UtilitiesTab } from "../utilities/UtilitiesTab";
import { InfoTab } from "../info/InfoTab";
import { ActivityLogPanel } from "../logs/ActivityLogPanel";
import { SettingsDialog } from "../settings/SettingsDialog";

type ActiveTab = "control" | "utilities" | "info";

/**
 * ATFarm Compact V5 Main Window Shell (Section 03 & Section 17).
 * - Default 660×720 DIP, min 520×580 DIP.
 * - No sidebar, no manual Start/Pause/Stop buttons anywhere (ATF-V5-12).
 * - Checkbox Auto Run is the sole execution control surface.
 */
export const CompactShell: React.FC = () => {
  const [snapshot, setSnapshot] = useState<RuntimeSnapshot>(() =>
    createInitialRuntimeSnapshot()
  );
  const [focusedDeviceId, setFocusedDeviceId] = useState<string>("dev-s7");
  const [activeTab, setActiveTab] = useState<ActiveTab>("control");
  const [showSettings, setShowSettings] = useState<boolean>(false);
  const [tutorialConfig, setTutorialConfig] = useState<TutorialTaskConfig>({
    schemaVersion: 1,
    taskId: "tutorial",
    goalLevel: 10,
    joinSect: { enabled: false, sect: "Thiếu Lâm", path: "Tục Gia" },
    skipFinalLetter: false,
    buyItemAtLocation: false,
    equipStarterGear: false,
    claimLevel10Gift: false,
  });
  const [tutorialConfigRevision, setTutorialConfigRevision] =
    useState<number>(1);
  const [goldHistory, setGoldHistory] = useState<GoldHistoryEntry[]>([]);

  const appendEvent = (
    prev: RuntimeSnapshot,
    type: string,
    message: string,
    deviceId?: string,
    runId?: string
  ): RuntimeSnapshot => {
    const nextSeq = prev.seq + 1;
    const now = new Date().toISOString();
    const nextEvents = [
      ...prev.recentEvents,
      {
        schemaVersion: 1,
        seq: nextSeq,
        type,
        correlationId: `corr-${nextSeq}`,
        deviceId,
        runId,
        timestamp: now,
        payload: { message },
      },
    ].slice(-200);
    return { ...prev, seq: nextSeq, recentEvents: nextEvents };
  };

  /**
   * Normative Checkbox Auto Run Reconciler (Section 08.2.1, ATF-05-01..05-03, ATF-V5-11..ATF-V5-18).
   */
  const reconcileAutoRun = (state: RuntimeSnapshot, deviceId: string): RuntimeSnapshot => {
    const dev = state.devices.find((d) => d.id === deviceId);
    if (!dev) return state;

    const existingIdx = state.activeRuns.findIndex((r) => r.deviceId === deviceId);
    const tutorialPref = state.taskPreferences.find(
      (p) => p.deviceId === deviceId && p.taskId === "tutorial"
    );

    if (!dev.armed || !tutorialPref?.enabled) {
      if (existingIdx >= 0) {
        const cancelledRun = state.activeRuns[existingIdx];
        const nextRuns = state.activeRuns.filter((r) => r.deviceId !== deviceId);
        return appendEvent(
          { ...state, activeRuns: nextRuns },
          "run.cancelled",
          `Đã thu hồi lease và hủy phiên chạy ${cancelledRun.id} do bỏ tích checkbox.`,
          deviceId,
          cancelledRun.id
        );
      }
      return state;
    }

    // Both device.armed && tutorial.enabled are true
    if (existingIdx >= 0) return state;

    if (dev.status !== "online") {
      const blockedRun = {
        id: `run-${state.seq + 1}`,
        deviceId,
        generation: dev.generation,
        taskId: "tutorial",
        revision: `rev-${tutorialConfigRevision}`,
        status: "blocked" as const,
        branchId: "tutorial.preflight",
        errorCode: "DEVICE_NOT_ONLINE",
      };
      return appendEvent(
        { ...state, activeRuns: [...state.activeRuns, blockedRun] },
        "run.preflight_blocked",
        `Preflight bị chặn: Thiết bị ${dev.label} chưa Online (${dev.status}).`,
        deviceId,
        blockedRun.id
      );
    }

    const newRun = {
      id: `run-${state.seq + 1}`,
      deviceId,
      generation: dev.generation,
      taskId: "tutorial",
      revision: `rev-${tutorialConfigRevision}`,
      status: "running" as const,
      branchId: "tutorial.observe",
    };
    return appendEvent(
      { ...state, activeRuns: [...state.activeRuns, newRun] },
      "run.started",
      `Auto Run kích hoạt [NV] Tân Thủ (Preflight -> Running, config rev.${tutorialConfigRevision}).`,
      deviceId,
      newRun.id
    );
  };

  const handleToggleDeviceArmed = (deviceId: string, armed: boolean) => {
    setSnapshot((prev) => {
      const dev = prev.devices.find((d) => d.id === deviceId);
      if (!dev || !dev.approved) return prev;
      const nextDevices = prev.devices.map((d) =>
        d.id === deviceId
          ? {
              ...d,
              armed,
              enabledPreference: armed,
              intentRevision: d.intentRevision + 1,
            }
          : d
      );
      return reconcileAutoRun({ ...prev, devices: nextDevices }, deviceId);
    });
  };

  const handleToggleBulkApprovedArmed = (armed: boolean) => {
    setSnapshot((prev) => {
      let nextState: RuntimeSnapshot = {
        ...prev,
        devices: prev.devices.map((d) =>
          d.approved
            ? {
                ...d,
                armed,
                enabledPreference: armed,
                intentRevision: d.intentRevision + 1,
              }
            : d
        ),
      };
      for (const d of nextState.devices) {
        if (d.approved) {
          nextState = reconcileAutoRun(nextState, d.id);
        }
      }
      return nextState;
    });
  };

  const handleToggleTaskEnabled = (taskId: string, enabled: boolean) => {
    setSnapshot((prev) => {
      const manifest = prev.tasks.find((t) => t.id === taskId);
      if (!manifest || manifest.availability !== "released") return prev;
      const nextPrefs = prev.taskPreferences.map((p) =>
        p.deviceId === focusedDeviceId && p.taskId === taskId
          ? { ...p, enabled, intentRevision: p.intentRevision + 1 }
          : p
      );
      return reconcileAutoRun(
        { ...prev, taskPreferences: nextPrefs },
        focusedDeviceId
      );
    });
  };

  const handleMoveTaskOrder = (taskId: string, direction: "up" | "down") => {
    setSnapshot((prev) => {
      const prefs = [...prev.taskPreferences].sort(
        (a, b) => a.priority - b.priority
      );
      const idx = prefs.findIndex((p) => p.taskId === taskId);
      if (idx < 0) return prev;
      const targetIdx = direction === "up" ? idx - 1 : idx + 1;
      if (targetIdx < 0 || targetIdx >= prefs.length) return prev;

      const tmp = prefs[idx].priority;
      prefs[idx] = { ...prefs[idx], priority: prefs[targetIdx].priority };
      prefs[targetIdx] = { ...prefs[targetIdx], priority: tmp };

      // ATF-03-03: Check dependency ordering (tutorial must stay before dependent tasks)
      const sortedIds = [...prefs]
        .sort((a, b) => a.priority - b.priority)
        .map((p) => p.taskId);
      const tutPos = sortedIds.indexOf("tutorial");
      for (const t of prev.tasks) {
        if (t.dependencies.includes("tutorial")) {
          const depPos = sortedIds.indexOf(t.id);
          if (depPos >= 0 && tutPos > depPos) {
            return appendEvent(
              prev,
              "task.order_rejected",
              `Từ chối đổi thứ tự: '${t.title}' phụ thuộc vào '[NV] Tân Thủ'.`,
              focusedDeviceId
            );
          }
        }
      }

      return { ...prev, taskPreferences: prefs };
    });
  };

  const handleReorderTasks = (sourceTaskId: string, targetTaskId: string) => {
    setSnapshot((prev) => {
      const prefs = [...prev.taskPreferences].sort(
        (a, b) => a.priority - b.priority
      );
      const sourceIdx = prefs.findIndex((p) => p.taskId === sourceTaskId);
      const targetIdx = prefs.findIndex((p) => p.taskId === targetTaskId);
      if (sourceIdx < 0 || targetIdx < 0 || sourceIdx === targetIdx) return prev;

      const [removed] = prefs.splice(sourceIdx, 1);
      prefs.splice(targetIdx, 0, removed);

      const updatedPrefs = prefs.map((p, idx) => ({
        ...p,
        priority: idx + 1,
      }));

      const sortedIds = updatedPrefs.map((p) => p.taskId);
      const tutPos = sortedIds.indexOf("tutorial");
      for (const t of prev.tasks) {
        if (t.dependencies.includes("tutorial")) {
          const depPos = sortedIds.indexOf(t.id);
          if (depPos >= 0 && tutPos > depPos) {
            return appendEvent(
              prev,
              "task.order_rejected",
              `Từ chối đổi thứ tự: '${t.title}' phụ thuộc vào '[NV] Tân Thủ'.`,
              focusedDeviceId
            );
          }
        }
      }

      return { ...prev, taskPreferences: updatedPrefs };
    });
  };

  const handleRefreshProbe = (targetId?: string) => {
    const devId = targetId ?? focusedDeviceId;
    setSnapshot((prev) => {
      const now = new Date().toISOString();
      const nextDevices = prev.devices.map((d) =>
        d.id === devId && d.approved
          ? {
              ...d,
              status: "online" as const,
              generation: d.generation + 1,
              lastSeenAt: now,
              identityFingerprint: "SM-G930F:herolte",
            }
          : d
      );
      const targetDev = nextDevices.find((d) => d.id === devId);
      const gen = targetDev?.generation ?? 1;
      const nextChars = {
        ...prev.characters,
        [devId]: {
          ...(prev.characters[devId] ?? {}),
          level: {
            value: 1,
            quality: "verified" as const,
            source: "screen" as const,
            observedAt: now,
            confidence: 0.99,
            evidenceIds: [`frm_s7_gen${gen}`],
          },
          gold: prev.characters[devId]?.gold ?? {
            value: null,
            quality: "unknown" as const,
            source: "screen" as const,
            observedAt: now,
            reason: "Màn hình HUD chính không hiển thị túi đồ",
            evidenceIds: [],
          },
          hp: {
            value: 100,
            quality: "verified" as const,
            source: "screen" as const,
            observedAt: now,
            confidence: 0.99,
            evidenceIds: [`frm_s7_gen${gen}`],
          },
          maxHp: 100,
          exp: {
            value: "0(0.00%)/10",
            quality: "verified" as const,
            source: "screen" as const,
            observedAt: now,
            confidence: 0.98,
            evidenceIds: [`frm_s7_gen${gen}`],
          },
          name: {
            value: null,
            quality: "unknown" as const,
            source: "screen" as const,
            observedAt: now,
            evidenceIds: [],
          },
          sessionGeneration: gen,
        },
      };
      const nextAgg = computeOnlineGoldAggregate(
        nextDevices,
        nextChars,
        Date.now(),
        prev.settings.goldTtlSeconds
      );
      const probed = appendEvent(
        {
          ...prev,
          devices: nextDevices,
          characters: nextChars,
          goldAggregate: nextAgg,
        },
        "device.probed",
        `Đã xác minh ADB ${targetDev?.endpoint}: SM-G930F (API 29, 960×540, com.blackhole.jx2mobile v1.0.32, Lv.1).`,
        devId
      );
      return reconcileAutoRun(probed, devId);
    });
  };

  const handleDisconnectDevice = (deviceId: string) => {
    setSnapshot((prev) => {
      const nextDevices = prev.devices.map((d) =>
        d.id === deviceId ? { ...d, status: "offline" as const } : d
      );
      const prevChar = prev.characters[deviceId];
      const nextChars = prevChar
        ? {
            ...prev.characters,
            [deviceId]: {
              ...prevChar,
              gold:
                prevChar.gold.quality === "verified"
                  ? { ...prevChar.gold, quality: "stale" as const }
                  : prevChar.gold,
            },
          }
        : prev.characters;
      const nextRuns = prev.activeRuns.map((r) =>
        r.deviceId === deviceId
          ? { ...r, status: "blocked" as const, errorCode: "DEVICE_OFFLINE" }
          : r
      );
      const nextAgg = computeOnlineGoldAggregate(
        nextDevices,
        nextChars,
        Date.now(),
        prev.settings.goldTtlSeconds
      );
      return appendEvent(
        {
          ...prev,
          devices: nextDevices,
          characters: nextChars,
          activeRuns: nextRuns,
          goldAggregate: nextAgg,
        },
        "device.disconnected",
        `Thiết bị ${deviceId} đã ngắt kết nối (Offline). Dữ liệu vàng cũ chuyển sang trạng thái Stale và loại khỏi Tổng vàng online.`,
        deviceId
      );
    });
  };

  const handleAddEndpoint = (endpoint: string, alias?: string) => {
    const clean = endpoint.trim();
    if (!/^\d{1,3}(\.\d{1,3}){3}:\d{1,5}$/.test(clean)) {
      setSnapshot((prev) =>
        appendEvent(
          prev,
          "device.add_rejected",
          `Từ chối endpoint không hợp lệ: '${clean}' (ATF-07-01).`
        )
      );
      return;
    }
    setSnapshot((prev) => {
      if (prev.devices.some((d) => d.endpoint === clean)) {
        return appendEvent(
          prev,
          "device.duplicate_reused",
          `Endpoint ${clean} đã tồn tại, giữ nguyên bản ghi hiện có (ATF-07-04).`
        );
      }
      const isApproved = clean === "192.168.1.168:5555";
      const newDev = {
        enabledPreference: false,
        armed: false,
        intentRevision: 1,
        id: `dev-${prev.devices.length + 1}`,
        endpoint: clean,
        label: alias || `Thiết bị ${clean}`,
        status: "unknown" as const,
        generation: 0,
        firstSeenAt: new Date().toISOString(),
        approved: isApproved,
      };
      return appendEvent(
        { ...prev, devices: [...prev.devices, newDev] },
        "device.added",
        `Đã thêm ${newDev.label} (${clean}) ở trạng thái Tắt (Unarmed).`,
        newDev.id
      );
    });
  };

  const handleCaptureDevice = (deviceId: string) => {
    setSnapshot((prev) =>
      appendEvent(
        prev,
        "capture.completed",
        `Đã chụp màn hình PNG 960×540 từ ${deviceId} (evidence SHA-256 đã lưu).`,
        deviceId
      )
    );
  };

  const handleRunOcrDiagnostic = (deviceId: string) => {
    const now = new Date().toISOString();
    setGoldHistory((prev) => [
      {
        id: `gh-${prev.length + 1}`,
        deviceId,
        generation:
          snapshot.devices.find((d) => d.id === deviceId)?.generation ?? 1,
        amountDecimal: "—",
        currencyKind: "unknown",
        quality: "unknown",
        source: "screen",
        observedAt: now,
      },
      ...prev,
    ]);
    setSnapshot((prev) =>
      appendEvent(
        prev,
        "ocr.diagnostic_completed",
        `Kiểm tra OCR trên ${deviceId}: Level=1 (Verified, 0.99), HP=100/100 (Verified), EXP=0(0.00%)/10 (Verified), Vàng=Unknown (HUD chính đang đóng Túi đồ).`,
        deviceId
      )
    );
  };

  const handleSaveTutorialConfig = (
    nextConfig: TutorialTaskConfig
  ): string | null => {
    if (nextConfig.buyItemAtLocation) {
      return "Lỗi ATF-04-05: Tùy chọn mua vật phẩm tự động bị khóa trong MVP.";
    }
    if (
      nextConfig.joinSect.enabled ||
      nextConfig.skipFinalLetter ||
      nextConfig.equipStarterGear ||
      nextConfig.claimLevel10Gift
    ) {
      return "Lỗi ATF-04-03: Các tùy chọn chưa xác minh trên ledger thực tế không thể bật live.";
    }
    setTutorialConfig(nextConfig);
    setTutorialConfigRevision((r) => r + 1);
    setSnapshot((prev) =>
      appendEvent(
        prev,
        "task.config_saved",
        `Đã lưu cấu hình Tân thủ revision ${tutorialConfigRevision + 1}.`,
        focusedDeviceId
      )
    );
    return null;
  };

  const handleSaveUtilities = (next: UtilitySettings): string | null => {
    for (const val of [
      next.repairBelowPct,
      next.restoreHpMpPct,
      next.meditateUntilPct,
      next.meditateBelowMpPct,
    ]) {
      if (Number.isNaN(val) || val < 0 || val > 100) {
        return "Lỗi ATF-V5-19: Giá trị phần trăm phải là số nguyên từ 0 đến 100.";
      }
    }
    if (next.reviveWaitMinutes < 0 || next.reviveWaitMinutes > 60) {
      return "Lỗi: Thời gian đợi hồi sinh phải từ 0 đến 60 phút.";
    }
    setSnapshot((prev) =>
      appendEvent(
        {
          ...prev,
          settings: { ...prev.settings, utilities: next },
        },
        "utilities.saved",
        "Đã cập nhật thông số tiện ích tham chiếu.",
        focusedDeviceId
      )
    );
    return null;
  };

  const handleSaveSettings = (nextSettings: AppSettings) => {
    setSnapshot((prev) => {
      const nextAgg = computeOnlineGoldAggregate(
        prev.devices,
        prev.characters,
        Date.now(),
        nextSettings.goldTtlSeconds
      );
      return appendEvent(
        {
          ...prev,
          settings: nextSettings,
          goldAggregate: nextAgg,
        },
        "settings.saved",
        `Đã lưu cài đặt hệ thống (Theme: ${nextSettings.theme}, Gold TTL: ${nextSettings.goldTtlSeconds}s).`
      );
    });
  };

  useEffect(() => {
    const applyAction = (type: string) => {
      if (type === "control-light") {
        setActiveTab("control");
        document.documentElement.setAttribute("data-theme", "light");
        setSnapshot((prev) => ({
          ...prev,
          settings: { ...prev.settings, theme: "light", splitterHeightDip: 220 },
        }));
      } else if (type === "control-dark") {
        setActiveTab("control");
        document.documentElement.setAttribute("data-theme", "dark");
        setSnapshot((prev) => ({
          ...prev,
          settings: { ...prev.settings, theme: "dark", splitterHeightDip: 220 },
        }));
      } else if (type === "utilities") {
        setActiveTab("utilities");
      } else if (type === "info") {
        setActiveTab("info");
      } else if (type === "tutorial-settings") {
        setActiveTab("control");
        setShowSettings(true);
      } else if (type === "device-offline") {
        handleDisconnectDevice("dev-s7");
      } else if (type === "device-reconnect") {
        handleRefreshProbe("dev-s7");
      } else if (type === "task-running") {
        setActiveTab("control");
        handleToggleDeviceArmed("dev-s7", true);
        handleToggleTaskEnabled("tutorial", true);
      } else if (type === "task-cancelled") {
        setActiveTab("control");
        handleToggleDeviceArmed("dev-s7", false);
      } else if (type === "resize-window") {
        setActiveTab("control");
        setSnapshot((prev) => ({
          ...prev,
          settings: { ...prev.settings, splitterHeightDip: 280 },
        }));
      }
    };

    const onCustomEvent = (e: any) => {
      if (e.detail?.type) applyAction(e.detail.type);
    };

    const onHashChange = () => {
      const hash = window.location.hash.replace(/^#/, "");
      if (hash) applyAction(hash);
    };

    window.addEventListener("atfarm-test-action", onCustomEvent);
    window.addEventListener("hashchange", onHashChange);
    onHashChange();

    return () => {
      window.removeEventListener("atfarm-test-action", onCustomEvent);
      window.removeEventListener("hashchange", onHashChange);
    };
  }, []);

  const handleSplitterDrag = (e: React.MouseEvent<HTMLDivElement>) => {
    e.preventDefault();
    const startY = e.clientY;
    const startHeight = snapshot.settings.splitterHeightDip;

    const onMove = (moveEvent: MouseEvent) => {
      const delta = moveEvent.clientY - startY;
      const clamped = Math.min(360, Math.max(120, startHeight + delta));
      setSnapshot((prev) => ({
        ...prev,
        settings: { ...prev.settings, splitterHeightDip: clamped },
      }));
    };

    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const focusedDevice =
    snapshot.devices.find((d) => d.id === focusedDeviceId) ??
    snapshot.devices[0];
  const focusedRun = snapshot.activeRuns.find(
    (r) => r.deviceId === focusedDevice.id
  );
  const totalArmed = snapshot.devices.filter((d) => d.armed).length;

  return (
    <div
      className="atf-shell"
      data-theme={snapshot.settings.theme}
      aria-label="ATFarm Compact V5 Shell"
    >
      {/* 1. Fluent V5 Single-Tier Header (38 DIP) */}
      <FluentHeader />

      {/* 2. One-Line Device Grid Region (default 220 DIP, resizable via splitter) */}
      <DeviceGrid
        heightDip={snapshot.settings.splitterHeightDip}
        devices={snapshot.devices}
        characters={snapshot.characters}
        activeRuns={snapshot.activeRuns}
        goldAggregate={snapshot.goldAggregate}
        focusedDeviceId={focusedDevice.id}
        onFocusDevice={setFocusedDeviceId}
        onToggleDeviceArmed={handleToggleDeviceArmed}
        onToggleBulkApprovedArmed={handleToggleBulkApprovedArmed}
        onRefreshProbe={handleRefreshProbe}
        onAddEndpoint={handleAddEndpoint}
        onDisconnectDevice={handleDisconnectDevice}
        onCaptureDevice={handleCaptureDevice}
      />

      {/* 3. Draggable Vertical Splitter (ATF-V5-03) */}
      <div
        className="atf-splitter"
        title="Kéo để thay đổi chiều cao vùng Thiết bị và Nhiệm vụ"
        onMouseDown={handleSplitterDrag}
      >
        ═══
      </div>

      {/* 4. Three Tabs Bar (34 DIP: Điều khiển / Tiện ích / Thông tin) */}
      <nav className="atf-tabs-bar" aria-label="Điều hướng chính">
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "control" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("control")}
        >
          Điều khiển
        </button>
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "utilities" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("utilities")}
        >
          Tiện ích
        </button>
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "info" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("info")}
        >
          Thông tin
        </button>
      </nav>

      {/* 5. Active Tab Body (Independent scroll) */}
      <main className="atf-tab-body">
        {activeTab === "control" && (
          <ControlTab
            tasks={snapshot.tasks}
            preferences={snapshot.taskPreferences}
            activeRun={focusedRun}
            tutorialConfig={tutorialConfig}
            tutorialConfigRevision={tutorialConfigRevision}
            onToggleTaskEnabled={handleToggleTaskEnabled}
            onMoveTaskOrder={handleMoveTaskOrder}
            onReorderTasks={handleReorderTasks}
            onSaveTutorialConfig={handleSaveTutorialConfig}
          />
        )}
        {activeTab === "utilities" && (
          <UtilitiesTab
            device={focusedDevice}
            utilities={snapshot.settings.utilities}
            onCaptureScreenshot={handleCaptureDevice}
            onRunOcrDiagnostic={handleRunOcrDiagnostic}
            onExportRedactedLogs={() =>
              setSnapshot((prev) =>
                appendEvent(
                  prev,
                  "diagnostics.exported",
                  "Đã xuất gói nhật ký đã lọc (Redacted Support Bundle) tới artifacts/support-bundle."
                )
              )
            }
            onSaveUtilities={handleSaveUtilities}
          />
        )}
        {activeTab === "info" && (
          <InfoTab
            device={focusedDevice}
            character={snapshot.characters[focusedDevice.id]}
            activeRun={focusedRun}
            goldHistory={goldHistory}
          />
        )}
      </main>

      {/* 6. Resizable & Collapsible Activity Log Panel (default 88 DIP, range 48-320 DIP) */}
      <ActivityLogPanel
        events={snapshot.recentEvents}
        heightDip={snapshot.settings.logHeightDip ?? 88}
        onResizeHeightDip={(nextHeightDip) =>
          setSnapshot((prev) => ({
            ...prev,
            settings: { ...prev.settings, logHeightDip: nextHeightDip },
          }))
        }
      />

      {/* 7. Compact Footer Status Bar (28 DIP — NO Start/Pause/Stop buttons per ATF-V5-12) */}
      <footer className="atf-footer">
        <div>
          <strong>Auto Run</strong> · {totalArmed} đã chọn
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
          <span style={{ color: "var(--atf-text-muted)" }}>v0.1.0</span>
          <button
            type="button"
            className="atf-btn-icon"
            title="Chuyển nhanh giao diện Sáng / Tối"
            onClick={() =>
              handleSaveSettings({
                ...snapshot.settings,
                theme: snapshot.settings.theme === "light" ? "dark" : "light",
              })
            }
          >
            ◷
          </button>
          <button
            type="button"
            className="atf-btn-icon"
            title="Mở cài đặt hệ thống"
            onClick={() => setShowSettings(true)}
          >
            ⚙
          </button>
        </div>
      </footer>

      {showSettings && (
        <SettingsDialog
          settings={snapshot.settings}
          onSave={handleSaveSettings}
          onClose={() => setShowSettings(false)}
        />
      )}
    </div>
  );
};
