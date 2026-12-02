import React, { useEffect, useRef, useState } from "react";
import {
  AccountDetails,
  AccountsConfig,
  AppProfile,
  CoordEntry,
  DEFAULT_NV_BATNHA_LON_CONFIG,
  DEFAULT_NV_BNCT_CONFIG,
  DEFAULT_NV_CHINHTUYEN_CONFIG,
  DEFAULT_NV_PHU_CONFIG,
  DEFAULT_NV_SUMON_CONFIG,
  DEFAULT_SECT_REGISTRY,
  DEFAULT_SUMON_MONSTERS,
  DEFAULT_UTILITIES_CONFIG,
  EmulatorDevice,
  FactionManifest,
  LdPlayerSettings,
  NvBatNhaLonConfig,
  NvBnctConfig,
  NvChinhTuyenConfig,
  NvPhuConfig,
  NvSuMonConfig,
  RunnerLogEvent,
  ScenarioManifest,
  SectDefinition,
  TaskCustomOptions,
  UtilitiesConfig,
  tauriClient,
} from "../api/tauriClient";
import { WindowControls } from "../shell/WindowControls";
import { UtilitiesTab, UtilSubPanel } from "./UtilitiesTab";

interface DashboardProps {
  appId: string;
  onBackToLauncher: () => void;
  currentTheme: "light" | "dark";
  onToggleTheme: () => void;
}

type TabType = "control" | "utilities" | "info";

export const Dashboard: React.FC<DashboardProps> = ({
  appId,
  onBackToLauncher,
  currentTheme,
  onToggleTheme,
}) => {
  const [profile, setProfile] = useState<AppProfile | null>(null);
  const [emulators, setEmulators] = useState<EmulatorDevice[]>([]);
  const [selectedSerial, setSelectedSerial] = useState<string>("");
  const [activeTab, setActiveTab] = useState<TabType>("control");

  // Scenarios state
  const [scenarios, setScenarios] = useState<
    (ScenarioManifest & { runStatus: string })[]
  >([]);
  const [scenarioConfigs, setScenarioConfigs] = useState<TaskCustomOptions>({
    autoJoinFaction: true,
    targetFaction: "Võ Đang",
    targetRoute: "Tục Gia",
    equipStarterGear: true,
    claimLevel10Gift: true,
    skipFinalLetter: true,
  });

  // Factions list loaded dynamically from factions/
  const [factionsList, setFactionsList] = useState<FactionManifest[]>([]);

  // Accounts state
  const [accounts, setAccounts] = useState<AccountsConfig | null>(null);
  const [editingAccountModal, setEditingAccountModal] = useState<{
    serial: string;
    account: AccountDetails;
  } | null>(null);

  // Scenario config modal & inline panel
  const [editingScenarioModal, setEditingScenarioModal] = useState<string | null>(
    null
  );
  const [inlineConfigScenario, setInlineConfigScenario] = useState<string | null>(
    null
  );
  const [sectRegistry, setSectRegistry] = useState<SectDefinition[]>(
    DEFAULT_SECT_REGISTRY
  );
  const [nvChinhTuyenConfig, setNvChinhTuyenConfig] = useState<NvChinhTuyenConfig>(
    DEFAULT_NV_CHINHTUYEN_CONFIG
  );
  const [sumonMonsters, setSumonMonsters] = useState<string[]>(
    DEFAULT_SUMON_MONSTERS
  );
  const [nvSuMonConfig, setNvSuMonConfig] = useState<NvSuMonConfig>(
    DEFAULT_NV_SUMON_CONFIG
  );
  const [nvBatNhaLonConfig, setNvBatNhaLonConfig] = useState<NvBatNhaLonConfig>(
    DEFAULT_NV_BATNHA_LON_CONFIG
  );
  const [nvBnctConfig, setNvBnctConfig] = useState<NvBnctConfig>(
    DEFAULT_NV_BNCT_CONFIG
  );
  const [nvPhuConfig, setNvPhuConfig] = useState<NvPhuConfig>(
    DEFAULT_NV_PHU_CONFIG
  );
  const [draggedSideQuestIdx, setDraggedSideQuestIdx] = useState<number | null>(
    null
  );
  const [dragOverSideQuestIdx, setDragOverSideQuestIdx] = useState<number | null>(
    null
  );
  const [utilitiesConfig, setUtilitiesConfig] = useState<UtilitiesConfig>(
    DEFAULT_UTILITIES_CONFIG
  );
  const [utilTestAction, setUtilTestAction] = useState<{
    page?: 1 | 2 | 3;
    panel?: UtilSubPanel;
  } | null>(null);

  const updateUtilitiesConfig = (
    updater: (prev: UtilitiesConfig) => UtilitiesConfig
  ) => {
    setUtilitiesConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveUtilitiesConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình Tiện ích: ${err}`, "error");
      });
      return next;
    });
  };
  const [selectedMonsterToAdd, setSelectedMonsterToAdd] = useState<string>(
    DEFAULT_SUMON_MONSTERS[0]
  );
  const [coordModalTarget, setCoordModalTarget] = useState<
    null | "wolf_coords" | "custom_coords" | "gather_coords"
  >(null);
  const [newCoordMap, setNewCoordMap] = useState<string>("Tây Thành Đô");
  const [newCoordX, setNewCoordX] = useState<number>(180);
  const [newCoordY, setNewCoordY] = useState<number>(195);

  // Multi-level Context Menu (⋯) & Sub-modals
  const [contextMenu, setContextMenu] = useState<{
    dev: EmulatorDevice;
    top: number;
    right: number;
  } | null>(null);
  const [activeSubmenu, setActiveSubmenu] = useState<
    null | "all" | "setup" | "control" | "tools"
  >(null);
  const [hiddenSerials, setHiddenSerials] = useState<string[]>([]);
  const [syncModeEnabled, setSyncModeEnabled] = useState<boolean>(false);
  const [rangeModal, setRangeModal] = useState<{
    mode: "start" | "quit";
    fromIdx: number;
    toIdx: number;
  } | null>(null);
  const [copyConfigModal, setCopyConfigModal] = useState<{
    sourceSerial: string;
    selectedTargets: string[];
  } | null>(null);
  const [deviceSettingsModal, setDeviceSettingsModal] = useState<{
    dev: EmulatorDevice;
    width: number;
    height: number;
    dpi: number;
    root: boolean;
  } | null>(null);
  const [confirmModal, setConfirmModal] = useState<{
    title: string;
    message: string;
    onConfirm: () => void;
  } | null>(null);

  const updateNvChinhTuyen = (
    updater: (prev: NvChinhTuyenConfig) => NvChinhTuyenConfig
  ) => {
    setNvChinhTuyenConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveNvChinhTuyenConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình [NV] Chính tuyến: ${err}`, "error");
      });
      return next;
    });
  };

  const updateNvSuMon = (updater: (prev: NvSuMonConfig) => NvSuMonConfig) => {
    setNvSuMonConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveNvSuMonConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình [NV] Sư Môn: ${err}`, "error");
      });
      return next;
    });
  };

  const updateNvBatNhaLon = (
    updater: (prev: NvBatNhaLonConfig) => NvBatNhaLonConfig
  ) => {
    setNvBatNhaLonConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveNvBatNhaLonConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình [NV] Trồng Cây Bát Nhã: ${err}`, "error");
      });
      return next;
    });
  };

  const updateNvBnct = (updater: (prev: NvBnctConfig) => NvBnctConfig) => {
    setNvBnctConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveNvBnctConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình BNCT: ${err}`, "error");
      });
      return next;
    });
  };

  const updateNvPhu = (updater: (prev: NvPhuConfig) => NvPhuConfig) => {
    setNvPhuConfig((prev) => {
      const next = updater(prev);
      tauriClient.saveNvPhuConfig(appId, next).catch((err) => {
        addLog(`Lỗi lưu cấu hình [NV] Nhiệm vụ phụ: ${err}`, "error");
      });
      return next;
    });
  };

  const handleSideQuestDrop = (targetIdx: number) => {
    if (draggedSideQuestIdx === null || draggedSideQuestIdx === targetIdx) {
      setDraggedSideQuestIdx(null);
      setDragOverSideQuestIdx(null);
      return;
    }
    updateNvPhu((prev) => {
      const nextQuests = [...prev.quests];
      const [moved] = nextQuests.splice(draggedSideQuestIdx, 1);
      nextQuests.splice(targetIdx, 0, moved);
      return { ...prev, quests: nextQuests };
    });
    setDraggedSideQuestIdx(null);
    setDragOverSideQuestIdx(null);
  };

  // LDPlayer Controller & Normalization settings
  const [ldSettings, setLdSettings] = useState<LdPlayerSettings>({
    fixedWidth: 1280,
    fixedHeight: 720,
    fixedDpi: 240,
    autoRoot: true,
    autoSortWnd: true,
    customPath: "",
  });
  const [detectedLdPath, setDetectedLdPath] = useState<string | null>(null);
  const [isLdAvailable, setIsLdAvailable] = useState<boolean>(false);

  // Runner & Logs
  const [isRunnerActive, setIsRunnerActive] = useState<boolean>(false);
  const [logs, setLogs] = useState<RunnerLogEvent[]>([]);
  const [logHeightDip, setLogHeightDip] = useState<number>(125);
  const [telemetry, setTelemetry] = useState<any>(null);
  const [deviceLiveStatus, setDeviceLiveStatus] = useState<Record<string, string>>({});
  const [draggedScenarioIdx, setDraggedScenarioIdx] = useState<number | null>(null);
  const [dragOverScenarioIdx, setDragOverScenarioIdx] = useState<number | null>(null);
  const logScrollRef = useRef<HTMLDivElement | null>(null);
  const isResizingLogRef = useRef(false);
  const resizeStartYRef = useRef(0);
  const resizeStartHeightRef = useRef(125);

  const handleLogResizeMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    isResizingLogRef.current = true;
    resizeStartYRef.current = e.clientY;
    resizeStartHeightRef.current = logHeightDip;

    const onMouseMove = (moveEv: MouseEvent) => {
      if (!isResizingLogRef.current) return;
      const deltaY = resizeStartYRef.current - moveEv.clientY;
      const nextHeight = Math.min(350, Math.max(80, resizeStartHeightRef.current + deltaY));
      setLogHeightDip(nextHeight);
    };

    const onMouseUp = () => {
      isResizingLogRef.current = false;
      window.removeEventListener("mousemove", onMouseMove);
      window.removeEventListener("mouseup", onMouseUp);
    };

    window.addEventListener("mousemove", onMouseMove);
    window.addEventListener("mouseup", onMouseUp);
  };

  const addLog = (
    message: string,
    level: "info" | "warn" | "error" | "success" = "info",
    serial?: string,
    scenarioId?: string,
    runStatus?: "running" | "paused" | "completed" | "stopped" | "failed"
  ) => {
    const timestamp = new Date().toTimeString().split(" ")[0];
    const logEv: RunnerLogEvent = {
      serial: serial || selectedSerial || "System",
      timestamp,
      message,
      level,
      scenarioId,
      runStatus,
    };
    setLogs((prev) => [...prev.slice(-300), logEv]);
  };

  // Load app data
  useEffect(() => {
    let mounted = true;

    async function loadData() {
      try {
        const p = await tauriClient.loadAppProfile(appId);
        if (!mounted) return;
        setProfile(p);
        setScenarios(
          p.scenarios.map((s) => ({
            ...s,
            runStatus: "Chưa làm",
          }))
        );

        const acc = await tauriClient.getAccountsConfig(appId);
        if (!mounted) return;
        setAccounts(acc);

        const facs = await tauriClient.getFactionsList(appId);
        if (!mounted) return;
        setFactionsList(facs);

        const sects = await tauriClient.getSectRegistry(appId);
        if (!mounted) return;
        if (sects.length > 0) setSectRegistry(sects);

        const nvct = await tauriClient.getNvChinhTuyenConfig(appId);
        if (!mounted) return;
        setNvChinhTuyenConfig(nvct);

        const monsters = await tauriClient.getSumonMonsters(appId);
        if (!mounted) return;
        if (monsters.length > 0) {
          setSumonMonsters(monsters);
          setSelectedMonsterToAdd(monsters[0]);
        }

        const nvsm = await tauriClient.getNvSuMonConfig(appId);
        if (!mounted) return;
        setNvSuMonConfig(nvsm);

        const nvbn = await tauriClient.getNvBatNhaLonConfig(appId);
        if (!mounted) return;
        setNvBatNhaLonConfig(nvbn);

        const bnct = await tauriClient.getNvBnctConfig(appId);
        if (!mounted) return;
        setNvBnctConfig(bnct);

        const nvp = await tauriClient.getNvPhuConfig(appId);
        if (!mounted) return;
        setNvPhuConfig(nvp);

        const utilCfg = await tauriClient.getUtilitiesConfig(appId);
        if (!mounted) return;
        setUtilitiesConfig(utilCfg);

        const telem = await tauriClient.getTelemetryData(appId);
        if (!mounted) return;
        setTelemetry(telem);

        // Scan emulators for this app package
        const emus = await tauriClient.scanEmulators(p.package);
        if (!mounted) return;
        setEmulators(emus);
        if (emus.length > 0) {
          const onlineOne = emus.find((e) => e.status === "online");
          setSelectedSerial(onlineOne ? onlineOne.serial : emus[0].serial);
        }

        const ld = await tauriClient.getLdPlayerSettings();
        if (!mounted) return;
        setLdSettings(ld.settings);
        setDetectedLdPath(ld.detectedPath);
        setIsLdAvailable(ld.isAvailable);
        if (ld.detectedPath) {
          addLog(`[LDPlayer] Đã nhận diện controller: ${ld.detectedPath}`, "info");
        }

        addLog(`Đã nạp hồ sơ ứng dụng '${p.name}' (${p.package})`, "info");
      } catch (err: any) {
        addLog(`Lỗi nạp hồ sơ: ${err}`, "error");
      }
    }

    loadData();

    // Listen to real-time runner logs from backend
    const unsub = tauriClient.onRunnerLog((ev) => {
      setLogs((prev) => [...prev.slice(-300), ev]);

      if (ev.serial && ev.serial !== "System") {
        setDeviceLiveStatus((prev) => ({ ...prev, [ev.serial]: ev.message }));
      }

      // Update scenario status if matching
      if (ev.scenarioId && ev.runStatus) {
        setScenarios((prev) =>
          prev.map((s) => {
            if (s.id === ev.scenarioId) {
              const statusVi =
                ev.runStatus === "running"
                  ? "Đang chạy"
                  : ev.runStatus === "completed"
                  ? "Xong"
                  : ev.runStatus === "failed"
                  ? "Thất bại"
                  : ev.runStatus === "stopped"
                  ? "Đã dừng"
                  : "Chưa làm";
              return { ...s, runStatus: statusVi };
            }
            return s;
          })
        );
      }

      if (ev.runStatus === "completed" || ev.runStatus === "stopped" || ev.runStatus === "failed") {
        setIsRunnerActive(false);
      }
    });

    // Periodic emulator scanning
    const scanTimer = setInterval(async () => {
      if (profile) {
        const emus = await tauriClient.scanEmulators(profile.package);
        if (mounted) {
          setEmulators(emus);
        }
      }
    }, 8000);

    return () => {
      mounted = false;
      unsub();
      clearInterval(scanTimer);
    };
  }, [appId]);

  useEffect(() => {
    const onTestAction = (e: any) => {
      if (e.detail?.type === "open-nv-chinhtuyen") {
        setActiveTab("control");
        setInlineConfigScenario("nv-chinhtuyen");
      } else if (e.detail?.type === "open-nv-sumon") {
        setActiveTab("control");
        setInlineConfigScenario("nv-sumon");
      } else if (e.detail?.type === "open-nv-batnha-lon") {
        setActiveTab("control");
        setInlineConfigScenario("nv-batnha-lon");
      } else if (e.detail?.type === "open-nv-bnct") {
        setActiveTab("control");
        setInlineConfigScenario("nv-bnct");
      } else if (e.detail?.type === "open-nv-phu") {
        setActiveTab("control");
        setInlineConfigScenario("nv-phu");
      } else if (e.detail?.type === "open-context-menu") {
        setEmulators((curr) => {
          if (curr.length > 0) {
            setContextMenu({ dev: curr[0], top: 112, right: 12 });
            setActiveSubmenu(null);
          }
          return curr;
        });
      } else if (e.detail?.type === "open-context-submenu-all") {
        setEmulators((curr) => {
          if (curr.length > 0) {
            setContextMenu({ dev: curr[0], top: 112, right: 12 });
            setActiveSubmenu("all");
          }
          return curr;
        });
      } else if (e.detail?.type === "open-util-p1") {
        setActiveTab("utilities");
        setUtilTestAction({ page: 1, panel: null });
      } else if (e.detail?.type === "open-util-p2") {
        setActiveTab("utilities");
        setUtilTestAction({ page: 2, panel: null });
      } else if (e.detail?.type === "open-util-p3") {
        setActiveTab("utilities");
        setUtilTestAction({ page: 3, panel: null });
      } else if (e.detail?.type === "open-util-character") {
        setActiveTab("utilities");
        setUtilTestAction({ page: 2, panel: "character" });
      } else if (e.detail?.type === "open-util-buy-gear") {
        setActiveTab("utilities");
        setUtilTestAction({ page: 1, panel: "buy-gear" });
      }
    };
    window.addEventListener("atfarm-test-action", onTestAction);
    return () => window.removeEventListener("atfarm-test-action", onTestAction);
  }, []);

  // Close context menu on outside click or Escape key
  useEffect(() => {
    if (!contextMenu) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setContextMenu(null);
        setActiveSubmenu(null);
      }
    };
    const onMouseDown = () => {
      setContextMenu(null);
      setActiveSubmenu(null);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onMouseDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onMouseDown);
    };
  }, [contextMenu]);

  // Auto scroll logs
  useEffect(() => {
    if (logScrollRef.current) {
      logScrollRef.current.scrollTop = logScrollRef.current.scrollHeight;
    }
  }, [logs]);

  // Handle clicking emulator item -> auto launch package via ADB or select offline
  const handleSelectEmulator = async (dev: EmulatorDevice) => {
    setSelectedSerial(dev.serial);
    if (dev.status === "online" && profile) {
      addLog(
        `Giả lập ${dev.serial} Online: Đang kiểm tra & khởi chạy ${profile.package}...`,
        "info",
        dev.serial
      );
      try {
        await tauriClient.ensureAppLaunched(
          dev.serial,
          profile.package,
          profile.mainActivity
        );
        addLog(
          `Ứng dụng ${profile.package} đã sẵn sàng trên ${dev.serial}`,
          "success",
          dev.serial
        );
      } catch (err: any) {
        addLog(`Lỗi khởi chạy ${profile.package}: ${err}`, "error", dev.serial);
      }
    } else if (dev.status === "offline") {
      addLog(
        `Đã chọn giả lập ${dev.label} (Offline). Bấm 'Chạy kịch bản' hệ thống sẽ tự động chuẩn hóa cấu hình, bật root và khởi chạy giả lập.`,
        "info",
        dev.serial
      );
    }
  };

  const handleToggleEmulatorArmed = async (dev: EmulatorDevice, armed: boolean) => {
    setEmulators((prev) =>
      prev.map((e) => (e.serial === dev.serial ? { ...e, armed } : e))
    );
    setSelectedSerial(dev.serial);

    if (armed) {
      const enabledScenarios = scenarios.filter((s) => s.enabled);
      if (enabledScenarios.length === 0) {
        addLog(`Đã chọn ${dev.label}, nhưng chưa tích nhiệm vụ nào trong tab ĐIỀU KHIỂN.`, "warn", dev.serial);
        return;
      }
      const scenarioIds = enabledScenarios.map((s) => s.id);
      const accountForDev = accounts?.devices[dev.serial] || accounts?.defaultAccount;
      addLog(
        `Tự động kích hoạt ${dev.label} chạy ${scenarioIds.length} nhiệm vụ đã chọn...`,
        "info",
        dev.serial
      );
      setDeviceLiveStatus((prev) => ({
        ...prev,
        [dev.serial]: dev.status === "offline" ? "Đang khởi động..." : "Đang chuẩn bị...",
      }));
      setIsRunnerActive(true);
      try {
        await tauriClient.startRunner(
          appId,
          dev.serial,
          scenarioIds,
          accountForDev,
          scenarioConfigs
        );
      } catch (e: any) {
        addLog(`Lỗi khởi động runner cho ${dev.label}: ${e}`, "error", dev.serial);
        setDeviceLiveStatus((prev) => ({ ...prev, [dev.serial]: `Lỗi: ${e}` }));
      }
    } else {
      addLog(`Đã tắt tự động cho ${dev.label}.`, "warn", dev.serial);
      setDeviceLiveStatus((prev) => {
        const next = { ...prev };
        delete next[dev.serial];
        return next;
      });
      try {
        await tauriClient.stopRunner(dev.serial);
      } catch (e: any) {
        addLog(`Lỗi dừng runner cho ${dev.label}: ${e}`, "error", dev.serial);
      }
    }
  };

  const handleScenarioDrop = (targetIdx: number) => {
    if (draggedScenarioIdx === null || draggedScenarioIdx === targetIdx) {
      setDraggedScenarioIdx(null);
      setDragOverScenarioIdx(null);
      return;
    }
    const next = [...scenarios];
    const [moved] = next.splice(draggedScenarioIdx, 1);
    next.splice(targetIdx, 0, moved);
    const reindexed = next.map((item, idx) => ({ ...item, priority: idx + 1 }));
    setScenarios(reindexed);
    setDraggedScenarioIdx(null);
    setDragOverScenarioIdx(null);
    addLog(`Đã đổi thứ tự ưu tiên '${moved.title}' sang vị trí #${targetIdx + 1}.`, "info");
  };

  const handleToggleScenario = (id: string, enabled: boolean) => {
    setScenarios((prev) =>
      prev.map((s) => (s.id === id ? { ...s, enabled } : s))
    );
  };

  // Open account modal for emulator
  const handleOpenAccountModal = (serial: string) => {
    const acc =
      accounts?.devices[serial] ||
      accounts?.defaultAccount || {
        accountType: "tpl_id",
        username: "tcandt123",
        password: "",
        serverGroup: "Kiếm Hiệp Tình 2",
        serverName: "S21. Kim Quy (07/11)",
        characterName: "AutoVipPro",
        characterSlot: 1,
      };
    setEditingAccountModal({ serial, account: { ...acc } });
  };

  const handleSaveAccountModal = async () => {
    if (!editingAccountModal || !accounts) return;
    const nextAccs: AccountsConfig = {
      ...accounts,
      devices: {
        ...accounts.devices,
        [editingAccountModal.serial]: editingAccountModal.account,
      },
    };
    setAccounts(nextAccs);
    try {
      await tauriClient.saveAccountsConfig(appId, nextAccs);
      addLog(
        `Đã lưu cấu hình tài khoản cho giả lập ${editingAccountModal.serial}`,
        "success",
        editingAccountModal.serial
      );
    } catch (e: any) {
      addLog(`Lỗi lưu tài khoản: ${e}`, "error");
    }
    setEditingAccountModal(null);
  };

  // Unique factions for dropdown
  const uniqueFactions = Array.from(new Set(factionsList.map((f) => f.faction)));
  const availableRoutes = factionsList
    .filter((f) => f.faction === scenarioConfigs.targetFaction)
    .map((f) => f.route);

  // Close dashboard handler: stop active runner, return to launcher without exiting app
  const handleCloseDashboard = async () => {
    if (selectedSerial && isRunnerActive) {
      try {
        await tauriClient.stopRunner(selectedSerial);
      } catch (e) {
        console.warn("Failed to stop runner on dashboard close:", e);
      }
      setIsRunnerActive(false);
    }
    onBackToLauncher();
  };

  return (
    <div
      className="atf-dashboard-container"
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100vh",
        background: "var(--atf-surface-bg, #ffffff)",
        color: "var(--atf-text)",
        userSelect: "none",
        fontSize: "12px",
      }}
    >
      {/* 1. Header with Draggable Region & Window Controls */}
      <header
        data-tauri-drag-region
        style={{
          height: "36px",
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          padding: "0 0 0 10px",
          borderBottom: "1px solid var(--atf-border)",
          background: "var(--atf-title-bg, #ffffff)",
          WebkitAppRegion: "drag",
          cursor: "default",
          userSelect: "none",
          flexShrink: 0,
        } as React.CSSProperties}
      >
        <div
          data-tauri-drag-region
          style={{
            display: "flex",
            alignItems: "center",
            gap: "6px",
            minWidth: 0,
            flex: 1,
          }}
        >
          <span
            style={{
              fontWeight: 700,
              fontSize: "13.5px",
              color: "var(--atf-text)",
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
            title={
              profile
                ? `Auto ${profile.name.replace(/\s+Mobile$/i, "")} - Ver ${
                    profile.version || "1.0.0"
                  }`
                : "ATFarm"
            }
          >
            {profile
              ? `Auto ${profile.name.replace(/\s+Mobile$/i, "")} - Ver ${
                  profile.version || "1.0.0"
                }`
              : "ATFarm"}
          </span>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            height: "100%",
            flexShrink: 0,
            WebkitAppRegion: "no-drag",
          } as React.CSSProperties}
        >
          <button
            type="button"
            className="atf-btn-icon"
            title="Đổi giao diện Sáng / Tối"
            onClick={onToggleTheme}
            style={{
              fontSize: "15px",
              width: "28px",
              height: "28px",
              marginRight: "4px",
              WebkitAppRegion: "no-drag",
            } as React.CSSProperties}
          >
            {currentTheme === "light" ? "🌙" : "☀️"}
          </button>

          {/* 3 Standard Window Controls: Minimize, Maximize, Close (returns to Launcher) */}
          <WindowControls
            onClose={handleCloseDashboard}
            isLauncher={false}
          />
        </div>
      </header>

      {/* 2. Top Region: Minimalist Emulator List */}
      <section
        style={{
          borderBottom: "1px solid var(--atf-border)",
          background: "var(--atf-canvas-bg)",
          padding: "4px 8px",
          flexShrink: 0,
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            marginBottom: "4px",
            padding: "0 6px",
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
              type="checkbox"
              className="atf-checkbox"
              checked={emulators.length > 0 && emulators.every((e) => e.armed)}
              onChange={(e) => {
                const checked = e.target.checked;
                for (const dev of emulators) {
                  if (dev.armed !== checked) {
                    handleToggleEmulatorArmed(dev, checked);
                  }
                }
              }}
            />
            <span>All</span>
          </label>
          <div style={{ display: "flex", alignItems: "center", gap: "4px" }}>
            <button
              type="button"
              className="atf-btn-small"
              onClick={async () => {
                addLog("[LDPlayer] Đang gửi lệnh ldconsole sortWnd sắp xếp cửa sổ...", "info");
                try {
                  await tauriClient.sortLdPlayerWindows();
                  addLog("[LDPlayer] Đã sắp xếp cửa sổ (sortWnd).", "success");
                } catch (e: any) {
                  addLog(`[LDPlayer] Lỗi sắp xếp cửa sổ: ${e}`, "error");
                }
              }}
              title="Sắp xếp lại vị trí các cửa sổ LDPlayer trên màn hình"
              style={{ fontWeight: 600, height: "22px", padding: "0 6px" }}
            >
              ⊞ Sắp xếp
            </button>
            <button
              type="button"
              className="atf-btn-small"
              onClick={async () => {
                addLog("Đang quét lại danh sách giả lập...", "info");
                setHiddenSerials([]);
                if (profile) {
                  try {
                    const emus = await tauriClient.scanEmulators(profile.package);
                    setEmulators(emus);
                    const onlines = emus.filter((e) => e.status === "online").length;
                    const offlines = emus.filter((e) => e.status === "offline").length;
                    addLog(
                      `Đã quét lại: ${emus.length} thiết bị (${onlines} Online, ${offlines} Offline).`,
                      "success"
                    );
                  } catch (err: any) {
                    addLog(`Lỗi quét giả lập: ${err}`, "error");
                  }
                }
              }}
              title="Quét lại danh sách giả lập ADB & LDPlayer"
              style={{ height: "22px", padding: "0 6px" }}
            >
              ↻ Quét lại
            </button>
          </div>
        </div>

        {/* Minimalist Emulators List (min 5 rows = 162px, max 10 rows = 322px before vertical scroll) */}
        <div
          style={{
            minHeight: "162px",
            maxHeight: "322px",
            overflowY: "auto",
            border: "1px solid var(--atf-border)",
            borderRadius: "4px",
            background: "var(--atf-surface-bg, #ffffff)",
          }}
        >
          {emulators.filter((e) => !hiddenSerials.includes(e.serial)).length === 0 ? (
            <div
              style={{
                textAlign: "center",
                padding: "10px",
                color: "var(--atf-text-muted)",
                fontSize: "11.5px",
              }}
            >
              Không tìm thấy giả lập LDPlayer nào.
            </div>
          ) : (
            emulators
              .filter((e) => !hiddenSerials.includes(e.serial))
              .map((dev) => {
              const isSelected = dev.serial === selectedSerial;
              const liveText =
                deviceLiveStatus[dev.serial] ||
                (dev.status === "online"
                  ? "Online"
                  : dev.status === "booting"
                  ? "Đang khởi động..."
                  : "OFFLINE");

              return (
                <div
                  key={dev.serial}
                  onClick={() => handleSelectEmulator(dev)}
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
                  {/* 1. Checkbox (Auto-run on check) */}
                  <div
                    onClick={(e) => e.stopPropagation()}
                    style={{ display: "flex", alignItems: "center", flexShrink: 0 }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={dev.armed}
                      onChange={(e) =>
                        handleToggleEmulatorArmed(dev, e.target.checked)
                      }
                      title="Tích để tự động chạy kịch bản trên giả lập này"
                    />
                  </div>

                  {/* 2. Icon LDPlayer + Tên giả lập */}
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "5px",
                      minWidth: "102px",
                      maxWidth: "120px",
                      flexShrink: 0,
                    }}
                  >
                    <span
                      style={{
                        width: "18px",
                        height: "18px",
                        borderRadius: "4px",
                        background:
                          dev.status === "online"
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
                      title="LDPlayer"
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
                      title={dev.label}
                    >
                      {dev.label.replace(/\s*\([^)]*\)$/, "")}
                    </span>
                  </div>

                  {/* 3. Trạng thái / Tiến độ nhiệm vụ live */}
                  <div
                    style={{
                      flex: 1,
                      minWidth: 0,
                      fontSize: "11.5px",
                      fontWeight: dev.status === "online" ? 600 : 500,
                      color: deviceLiveStatus[dev.serial]
                        ? "var(--atf-primary)"
                        : dev.status === "online"
                        ? "var(--atf-online)"
                        : dev.status === "booting"
                        ? "var(--atf-warn)"
                        : "var(--atf-text-muted)",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                    title={liveText}
                  >
                    {liveText}
                  </div>

                  {/* 4. Nút ⋯ (to rõ >= 28x28px) */}
                  <div
                    onClick={(e) => e.stopPropagation()}
                    style={{ flexShrink: 0 }}
                  >
                    <button
                      type="button"
                      className="atf-btn-icon-lg"
                      title="Mở menu thao tác giả lập"
                      onClick={(e) => {
                        e.stopPropagation();
                        const rect = e.currentTarget.getBoundingClientRect();
                        const top = Math.min(rect.bottom + 2, window.innerHeight - 280);
                        const right = Math.max(8, window.innerWidth - rect.right);
                        setContextMenu((prev) =>
                          prev?.dev.serial === dev.serial
                            ? null
                            : { dev, top, right }
                        );
                        setActiveSubmenu(null);
                      }}
                    >
                      ⋯
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </section>

      {/* 3. Middle Region: 3 Tabs (ĐIỀU KHIỂN | TIỆN ÍCH | THÔNG TIN) */}
      <nav className="atf-tabs-bar" style={{ height: "32px" }}>
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "control" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("control")}
        >
          ĐIỀU KHIỂN
        </button>
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "utilities" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("utilities")}
        >
          TIỆN ÍCH
        </button>
        <button
          type="button"
          className={`atf-tab-btn ${
            activeTab === "info" ? "atf-tab-btn-active" : ""
          }`}
          onClick={() => setActiveTab("info")}
        >
          THÔNG TIN
        </button>
      </nav>

      {/* Tab Body */}
      <main
        style={{
          flex: 1,
          minHeight: 0,
          display: "flex",
          flexDirection: "column",
          overflowY: "auto",
          background: "var(--atf-surface-bg, #ffffff)",
          padding: activeTab === "control" ? "4px 6px" : "8px 10px",
        }}
      >
        {/* TAB 1: ĐIỀU KHIỂN */}
        {activeTab === "control" &&
          (inlineConfigScenario === "nv-chinhtuyen" ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: "10px",
                padding: "4px 6px",
              }}
            >
              {/* Header Bar: Centered Title + Close × */}
              <div
                style={{
                  position: "relative",
                  height: "30px",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  background: "var(--atf-table-header-bg, #eaeff4)",
                  border: "1px solid var(--atf-border)",
                  borderRadius: "4px",
                  fontWeight: 700,
                  fontSize: "12.5px",
                  letterSpacing: "0.3px",
                  color: "var(--atf-text)",
                }}
              >
                <span>NHIỆM VỤ CHÍNH TUYẾN</span>
                <button
                  type="button"
                  className="atf-btn-icon"
                  title="Đóng cấu hình và quay lại danh sách nhiệm vụ"
                  onClick={() => setInlineConfigScenario(null)}
                  style={{
                    position: "absolute",
                    right: "4px",
                    width: "22px",
                    height: "22px",
                    fontSize: "13px",
                    fontWeight: 700,
                  }}
                >
                  ✕
                </button>
              </div>

              {/* Centered Form Container */}
              <div
                style={{
                  width: "100%",
                  maxWidth: "390px",
                  margin: "2px auto",
                  display: "flex",
                  flexDirection: "column",
                  gap: "12px",
                }}
              >
                {/* Nhóm 1: Gia nhập môn phái & Trang bị cơ bản */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "8px",
                    padding: "4px 6px",
                    fontSize: "12.5px",
                  }}
                >
                  {/* 1. Tự gia nhập môn phái */}
                  <label
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "8px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvChinhTuyenConfig.auto_join_sect}
                      onChange={(e) =>
                        updateNvChinhTuyen((prev) => ({
                          ...prev,
                          auto_join_sect: e.target.checked,
                        }))
                      }
                    />
                    <span>Tự gia nhập môn phái:</span>
                  </label>

                  {/* Dropdown Môn phái | Hệ */}
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "8px",
                      paddingLeft: "24px",
                    }}
                  >
                    <select
                      className="atf-input-compact"
                      style={{ height: "26px", flex: 1, minWidth: 0, fontSize: "12px" }}
                      disabled={!nvChinhTuyenConfig.auto_join_sect}
                      value={nvChinhTuyenConfig.sect}
                      onChange={(e) => {
                        const nextSect = e.target.value;
                        const found = sectRegistry.find((s) => s.sect === nextSect);
                        const firstBranch = found?.branches[0] || "Tục Gia";
                        updateNvChinhTuyen((prev) => ({
                          ...prev,
                          sect: nextSect,
                          branch: firstBranch,
                        }));
                      }}
                    >
                      {sectRegistry.map((s) => (
                        <option key={s.sect} value={s.sect}>
                          {s.sect}
                        </option>
                      ))}
                    </select>

                    <span style={{ color: "var(--atf-text)", flexShrink: 0 }}>Hệ:</span>

                    <select
                      className="atf-input-compact"
                      style={{ height: "26px", flex: 1, minWidth: 0, fontSize: "12px" }}
                      disabled={!nvChinhTuyenConfig.auto_join_sect}
                      value={nvChinhTuyenConfig.branch}
                      onChange={(e) =>
                        updateNvChinhTuyen((prev) => ({
                          ...prev,
                          branch: e.target.value,
                        }))
                      }
                    >
                      {(
                        sectRegistry.find((s) => s.sect === nvChinhTuyenConfig.sect)
                          ?.branches || ["Tục Gia"]
                      ).map((b) => (
                        <option key={b} value={b}>
                          {b}
                        </option>
                      ))}
                    </select>
                  </div>

                {/* 2. Mặc trang bị hỗ trợ tân thủ */}
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    cursor: "pointer",
                    marginTop: "2px",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvChinhTuyenConfig.equip_newbie_gear}
                    onChange={(e) =>
                      updateNvChinhTuyen((prev) => ({
                        ...prev,
                        equip_newbie_gear: e.target.checked,
                      }))
                    }
                  />
                  <span>Mặc trang bị hỗ trợ tân thủ</span>
                </label>

                {/* 3. Nhận quà cấp 10 (bản 7 phái) */}
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvChinhTuyenConfig.claim_lv10_gift_7sect}
                    onChange={(e) =>
                      updateNvChinhTuyen((prev) => ({
                        ...prev,
                        claim_lv10_gift_7sect: e.target.checked,
                      }))
                    }
                  />
                  <span>Nhận quà cấp 10 (bản 7 phái)</span>
                </label>
              </div>

              {/* Nhóm 2: Hỗ trợ phiên bản 10 phái */}
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: "8px",
                  padding: "4px 6px",
                  fontSize: "12.5px",
                }}
              >
                <div style={{ fontWeight: 600, color: "var(--atf-text)" }}>
                  Hỗ trợ phiên bản 10 phái:
                </div>

                {/* Nhóm con 4: Nhận thưởng hỗ trợ tân thủ */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "7px",
                    paddingLeft: "14px",
                  }}
                >
                  <div style={{ color: "var(--atf-text)" }}>
                    Nhận thưởng hỗ trợ tân thủ (Nhận miễn phí):
                  </div>

                  <div
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      gap: "7px",
                      paddingLeft: "22px",
                    }}
                  >
                    <label
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "8px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvChinhTuyenConfig.ten_sect_support.claim_after_join_sect}
                        onChange={(e) =>
                          updateNvChinhTuyen((prev) => ({
                            ...prev,
                            ten_sect_support: {
                              ...prev.ten_sect_support,
                              claim_after_join_sect: e.target.checked,
                            },
                          }))
                        }
                      />
                      <span>Nhận sau khi gia nhập môn phái</span>
                    </label>

                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "24px",
                      }}
                    >
                      <label
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: "6px",
                          cursor: "pointer",
                        }}
                      >
                        <input
                          type="checkbox"
                          className="atf-checkbox"
                          checked={nvChinhTuyenConfig.ten_sect_support.claim_lv1}
                          onChange={(e) =>
                            updateNvChinhTuyen((prev) => ({
                              ...prev,
                              ten_sect_support: {
                                ...prev.ten_sect_support,
                                claim_lv1: e.target.checked,
                              },
                            }))
                          }
                        />
                        <span>Cấp 1</span>
                      </label>

                      <label
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: "6px",
                          cursor: "pointer",
                        }}
                      >
                        <input
                          type="checkbox"
                          className="atf-checkbox"
                          checked={nvChinhTuyenConfig.ten_sect_support.claim_lv10}
                          onChange={(e) =>
                            updateNvChinhTuyen((prev) => ({
                              ...prev,
                              ten_sect_support: {
                                ...prev.ten_sect_support,
                                claim_lv10: e.target.checked,
                              },
                            }))
                          }
                        />
                        <span>Cấp 10</span>
                      </label>

                      <label
                        style={{
                          display: "inline-flex",
                          alignItems: "center",
                          gap: "6px",
                          cursor: "pointer",
                        }}
                      >
                        <input
                          type="checkbox"
                          className="atf-checkbox"
                          checked={nvChinhTuyenConfig.ten_sect_support.claim_lv70}
                          onChange={(e) =>
                            updateNvChinhTuyen((prev) => ({
                              ...prev,
                              ten_sect_support: {
                                ...prev.ten_sect_support,
                                claim_lv70: e.target.checked,
                              },
                            }))
                          }
                        />
                        <span>Cấp 70</span>
                      </label>
                    </div>
                  </div>
                </div>

                {/* Nhóm con 5: Hỗ trợ khi đạt cấp 10 */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "7px",
                    paddingLeft: "14px",
                    marginTop: "2px",
                  }}
                >
                  <div style={{ color: "var(--atf-text)" }}>
                    Hỗ trợ khi đạt cấp 10:
                  </div>

                  <div
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      gap: "7px",
                      paddingLeft: "22px",
                    }}
                  >
                    <label
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "8px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvChinhTuyenConfig.ten_sect_support.boost_lv73_cuu_thien}
                        onChange={(e) =>
                          updateNvChinhTuyen((prev) => ({
                            ...prev,
                            ten_sect_support: {
                              ...prev.ten_sect_support,
                              boost_lv73_cuu_thien: e.target.checked,
                            },
                          }))
                        }
                      />
                      <span>Tăng cấp 73 (Dùng Cửu Thiên Vô Cực Đơn)</span>
                    </label>

                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "10px",
                      }}
                    >
                      <span>Chọn phe:</span>
                      <select
                        className="atf-input-compact"
                        style={{ height: "26px", flex: 1, maxWidth: "210px", fontSize: "12px" }}
                        value={nvChinhTuyenConfig.ten_sect_support.faction_side}
                        onChange={(e) =>
                          updateNvChinhTuyen((prev) => ({
                            ...prev,
                            ten_sect_support: {
                              ...prev.ten_sect_support,
                              faction_side: e.target.value,
                            },
                          }))
                        }
                      >
                        <option value="Ngẫu nhiên">Ngẫu nhiên</option>
                        <option value="Phe Tống">Phe Tống</option>
                        <option value="Phe Liêu">Phe Liêu</option>
                      </select>
                    </div>
                  </div>
                </div>
              </div>
              </div>
            </div>
          ) : inlineConfigScenario === "nv-sumon" ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: "8px",
                padding: "4px 6px",
              }}
            >
              {/* Header Bar: Centered Title + Close × */}
              <div
                style={{
                  position: "relative",
                  height: "30px",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  background: "var(--atf-table-header-bg, #eaeff4)",
                  border: "1px solid var(--atf-border)",
                  borderRadius: "4px",
                  fontWeight: 700,
                  fontSize: "12.5px",
                  letterSpacing: "0.3px",
                  color: "var(--atf-text)",
                }}
              >
                <span>NHIỆM VỤ SƯ MÔN</span>
                <button
                  type="button"
                  className="atf-btn-icon"
                  title="Đóng cấu hình và quay lại danh sách nhiệm vụ"
                  onClick={() => setInlineConfigScenario(null)}
                  style={{
                    position: "absolute",
                    right: "4px",
                    width: "22px",
                    height: "22px",
                    fontSize: "13px",
                    fontWeight: 700,
                  }}
                >
                  ✕
                </button>
              </div>

              {/* Centered Form */}
              <div
                style={{
                  width: "100%",
                  maxWidth: "430px",
                  margin: "2px auto",
                  display: "flex",
                  flexDirection: "column",
                  gap: "7px",
                  fontSize: "12px",
                }}
              >
                {/* 1. Khi bị chết quá N lần tự Hủy / Dừng */}
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "6px",
                    flexWrap: "wrap",
                  }}
                >
                  <label
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "6px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvSuMonConfig.on_death_enabled}
                      onChange={(e) =>
                        updateNvSuMon((p) => ({
                          ...p,
                          on_death_enabled: e.target.checked,
                        }))
                      }
                    />
                    <span>Khi bị chết quá</span>
                  </label>
                  <input
                    type="number"
                    min={1}
                    max={99}
                    className="atf-input-compact"
                    style={{ width: "44px", textAlign: "center", height: "23px" }}
                    value={nvSuMonConfig.max_deaths}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        max_deaths: parseInt(e.target.value, 10) || 1,
                      }))
                    }
                  />
                  <span>lần tự</span>
                  <select
                    className="atf-input-compact"
                    style={{ height: "24px", flex: 1, minWidth: "120px" }}
                    value={nvSuMonConfig.on_death_action}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        on_death_action: e.target.value,
                      }))
                    }
                  >
                    <option value="Hủy nhiệm vụ">Hủy nhiệm vụ</option>
                    <option value="Dừng chức năng">Dừng chức năng</option>
                  </select>
                </div>

                {/* 2. Hủy nhiệm vụ khi lỗi task */}
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "6px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvSuMonConfig.cancel_on_task_error}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        cancel_on_task_error: e.target.checked,
                      }))
                    }
                  />
                  <span>Hủy nhiệm vụ khi lỗi task (không thể thực hiện)</span>
                </label>

                {/* 3. Dùng Sư môn lệnh kỳ */}
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "6px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvSuMonConfig.use_sect_flag}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        use_sect_flag: e.target.checked,
                      }))
                    }
                  />
                  <span>Dùng Sư môn lệnh kỳ (nếu có)</span>
                </label>

                {/* 4. Dùng Sư môn lệnh thư */}
                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "6px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvSuMonConfig.use_sect_letter}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        use_sect_letter: e.target.checked,
                      }))
                    }
                  />
                  <span>Dùng Sư môn lệnh thư (nếu có)</span>
                </label>

                {/* 5. Dừng chức năng khi đủ N cống hiến sư môn */}
                <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                  <label
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "6px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvSuMonConfig.stop_on_contribution_enabled}
                      onChange={(e) =>
                        updateNvSuMon((p) => ({
                          ...p,
                          stop_on_contribution_enabled: e.target.checked,
                        }))
                      }
                    />
                    <span>Dừng chức năng khi đủ</span>
                  </label>
                  <input
                    type="number"
                    min={1}
                    className="atf-input-compact"
                    style={{ width: "50px", textAlign: "center", height: "23px" }}
                    value={nvSuMonConfig.target_contribution}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        target_contribution: parseInt(e.target.value, 10) || 1,
                      }))
                    }
                  />
                  <span>cống hiến sư môn</span>
                </div>

                {/* 6. Dừng chức năng khi đủ N cấp */}
                <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                  <label
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "6px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvSuMonConfig.stop_on_level_enabled}
                      onChange={(e) =>
                        updateNvSuMon((p) => ({
                          ...p,
                          stop_on_level_enabled: e.target.checked,
                        }))
                      }
                    />
                    <span>Dừng chức năng khi đủ</span>
                  </label>
                  <input
                    type="number"
                    min={1}
                    max={99}
                    className="atf-input-compact"
                    style={{ width: "50px", textAlign: "center", height: "23px" }}
                    value={nvSuMonConfig.target_level}
                    onChange={(e) =>
                      updateNvSuMon((p) => ({
                        ...p,
                        target_level: parseInt(e.target.value, 10) || 1,
                      }))
                    }
                  />
                  <span>cấp</span>
                </div>

                {/* 7. Cài đặt vị trí quái Sói xanh, Sói xám */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "5px",
                    marginTop: "2px",
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                    }}
                  >
                    <span>
                      Cài đặt vị trí quái Sói xanh, Sói xám:
                      {nvSuMonConfig.wolf_coords.length > 0 && (
                        <strong style={{ marginLeft: "6px", color: "var(--atf-primary)" }}>
                          ({nvSuMonConfig.wolf_coords.length} tọa độ)
                        </strong>
                      )}
                    </span>
                    <button
                      type="button"
                      className="atf-btn-icon-lg"
                      title="Thêm/xóa danh sách tọa độ Sói xanh, Sói xám"
                      onClick={() => setCoordModalTarget("wolf_coords")}
                    >
                      ⚙
                    </button>
                  </div>

                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "6px",
                      paddingLeft: "22px",
                    }}
                  >
                    <label
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: "6px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvSuMonConfig.change_wolf_coord_enabled}
                        onChange={(e) =>
                          updateNvSuMon((p) => ({
                            ...p,
                            change_wolf_coord_enabled: e.target.checked,
                          }))
                        }
                      />
                      <span>Đổi tọa độ sau</span>
                    </label>
                    <input
                      type="number"
                      min={5}
                      className="atf-input-compact"
                      style={{ width: "48px", textAlign: "center", height: "23px" }}
                      value={nvSuMonConfig.change_wolf_coord_sec}
                      onChange={(e) =>
                        updateNvSuMon((p) => ({
                          ...p,
                          change_wolf_coord_sec: parseInt(e.target.value, 10) || 45,
                        }))
                      }
                    />
                    <span>giây</span>
                  </div>
                </div>

                {/* 8. Hủy NV khi gặp quái */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "6px",
                    marginTop: "2px",
                  }}
                >
                  <label
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "6px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvSuMonConfig.cancel_on_monster_enabled}
                      onChange={(e) =>
                        updateNvSuMon((p) => ({
                          ...p,
                          cancel_on_monster_enabled: e.target.checked,
                        }))
                      }
                    />
                    <span>Hủy NV khi gặp quái</span>
                  </label>

                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "6px",
                      paddingLeft: "22px",
                    }}
                  >
                    <select
                      className="atf-input-compact"
                      style={{ flex: 1, height: "25px", fontSize: "12px" }}
                      value={selectedMonsterToAdd}
                      onChange={(e) => setSelectedMonsterToAdd(e.target.value)}
                    >
                      {sumonMonsters.map((m) => (
                        <option key={m} value={m}>
                          {m}
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      className="atf-btn-small"
                      style={{ height: "25px", padding: "0 12px", fontWeight: 600 }}
                      onClick={() => {
                        if (
                          selectedMonsterToAdd &&
                          !nvSuMonConfig.blacklist_monsters.includes(
                            selectedMonsterToAdd
                          )
                        ) {
                          updateNvSuMon((p) => ({
                            ...p,
                            blacklist_monsters: [
                              ...p.blacklist_monsters,
                              selectedMonsterToAdd,
                            ],
                          }));
                        }
                      }}
                    >
                      Thêm
                    </button>
                  </div>

                  {/* Bảng danh sách Tên quái */}
                  <div
                    style={{
                      marginLeft: "22px",
                      border: "1px solid var(--atf-border)",
                      borderRadius: "4px",
                      background: "var(--atf-canvas-bg)",
                      maxHeight: "105px",
                      overflowY: "auto",
                    }}
                  >
                    <div
                      style={{
                        padding: "3px 8px",
                        fontWeight: 600,
                        fontSize: "11.5px",
                        borderBottom: "1px solid var(--atf-border)",
                        background: "var(--atf-table-header-bg)",
                      }}
                    >
                      Tên quái
                    </div>
                    {nvSuMonConfig.blacklist_monsters.length === 0 ? (
                      <div
                        style={{
                          padding: "6px 8px",
                          color: "var(--atf-text-muted)",
                          fontSize: "11px",
                        }}
                      >
                        Chưa có quái nào trong danh sách.
                      </div>
                    ) : (
                      nvSuMonConfig.blacklist_monsters.map((mob) => (
                        <div
                          key={mob}
                          style={{
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "space-between",
                            padding: "3px 8px",
                            borderBottom: "1px solid var(--atf-border)",
                            fontSize: "12px",
                          }}
                        >
                          <span>{mob}</span>
                          <button
                            type="button"
                            className="atf-btn-icon"
                            title={`Xóa ${mob}`}
                            style={{ width: "20px", height: "20px", fontSize: "12px" }}
                            onClick={() =>
                              updateNvSuMon((p) => ({
                                ...p,
                                blacklist_monsters: p.blacklist_monsters.filter(
                                  (x) => x !== mob
                                ),
                              }))
                            }
                          >
                            ✕
                          </button>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </div>
            </div>
          ) : inlineConfigScenario === "nv-batnha-lon" ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: "8px",
                padding: "4px 6px",
              }}
            >
              {/* Header Bar: Centered Title + Close × */}
              <div
                style={{
                  position: "relative",
                  height: "30px",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  background: "var(--atf-table-header-bg, #eaeff4)",
                  border: "1px solid var(--atf-border)",
                  borderRadius: "4px",
                  fontWeight: 700,
                  fontSize: "12.5px",
                  letterSpacing: "0.3px",
                  color: "var(--atf-text)",
                }}
              >
                <span>TRỒNG CÂY BÁT NHÃ</span>
                <button
                  type="button"
                  className="atf-btn-icon"
                  title="Đóng cấu hình và quay lại danh sách nhiệm vụ"
                  onClick={() => setInlineConfigScenario(null)}
                  style={{
                    position: "absolute",
                    right: "4px",
                    width: "22px",
                    height: "22px",
                    fontSize: "13px",
                    fontWeight: 700,
                  }}
                >
                  ✕
                </button>
              </div>

              {/* Centered Form */}
              <div
                style={{
                  width: "100%",
                  maxWidth: "430px",
                  margin: "2px auto",
                  display: "flex",
                  flexDirection: "column",
                  gap: "7px",
                  fontSize: "12px",
                }}
              >
                {/* Radio 1: Bản đồ + Dropdown */}
                <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <label
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: "6px",
                      cursor: "pointer",
                      minWidth: "72px",
                    }}
                  >
                    <input
                      type="radio"
                      name="batnha-location-mode"
                      checked={nvBatNhaLonConfig.location_mode === "map"}
                      onChange={() =>
                        updateNvBatNhaLon((p) => ({ ...p, location_mode: "map" }))
                      }
                    />
                    <span>Bản đồ</span>
                  </label>
                  <select
                    className="atf-input-compact"
                    style={{ flex: 1, maxWidth: "220px", height: "25px", fontSize: "12px" }}
                    disabled={nvBatNhaLonConfig.location_mode !== "map"}
                    value={nvBatNhaLonConfig.selected_map}
                    onChange={(e) =>
                      updateNvBatNhaLon((p) => ({
                        ...p,
                        selected_map: e.target.value,
                      }))
                    }
                  >
                    <option value="Ngẫu nhiên">Ngẫu nhiên</option>
                    <option value="Tây Thành Đô">Tây Thành Đô</option>
                    <option value="Bắc Tuyền Châu">Bắc Tuyền Châu</option>
                  </select>
                </div>

                {/* Radio 2: Tọa độ trồng cây */}
                <div style={{ display: "flex", flexDirection: "column", gap: "5px" }}>
                  <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                    <input
                      type="radio"
                      name="batnha-location-mode"
                      checked={nvBatNhaLonConfig.location_mode === "coords"}
                      onChange={() =>
                        updateNvBatNhaLon((p) => ({ ...p, location_mode: "coords" }))
                      }
                      style={{ cursor: "pointer" }}
                    />
                    <div
                      style={{
                        flex: 1,
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        borderBottom: "1px solid var(--atf-border)",
                        paddingBottom: "3px",
                      }}
                    >
                      <span style={{ fontWeight: 600 }}>
                        # &nbsp; Tọa độ trồng cây ({nvBatNhaLonConfig.custom_coords.length})
                      </span>
                      <button
                        type="button"
                        className="atf-btn-small atf-btn-primary"
                        style={{ height: "24px", padding: "0 12px", fontWeight: 600 }}
                        onClick={() => setCoordModalTarget("custom_coords")}
                      >
                        Thêm
                      </button>
                    </div>
                  </div>

                  {nvBatNhaLonConfig.custom_coords.length > 0 && (
                    <div
                      style={{
                        marginLeft: "22px",
                        border: "1px solid var(--atf-border)",
                        borderRadius: "4px",
                        maxHeight: "74px",
                        overflowY: "auto",
                        background: "var(--atf-canvas-bg)",
                      }}
                    >
                      {nvBatNhaLonConfig.custom_coords.map((c, idx) => (
                        <div
                          key={idx}
                          style={{
                            display: "flex",
                            alignItems: "center",
                            justifyContent: "space-between",
                            padding: "2px 8px",
                            borderBottom: "1px solid var(--atf-border)",
                            fontSize: "11.5px",
                          }}
                        >
                          <span>
                            {idx + 1}. {c.map} ({c.x}, {c.y})
                          </span>
                          <button
                            type="button"
                            className="atf-btn-icon"
                            style={{ width: "18px", height: "18px", fontSize: "11px" }}
                            onClick={() =>
                              updateNvBatNhaLon((p) => ({
                                ...p,
                                custom_coords: p.custom_coords.filter((_, i) => i !== idx),
                              }))
                            }
                          >
                            ✕
                          </button>
                        </div>
                      ))}
                    </div>
                  )}

                  {/* Nhánh phụ thụt lề: Đến tọa độ tập trung khi chờ tưới hoặc thu hoạch */}
                  <div
                    style={{
                      marginLeft: "22px",
                      paddingLeft: "10px",
                      borderLeft: "1.5px solid var(--atf-border)",
                      display: "flex",
                      flexDirection: "column",
                      gap: "4px",
                      marginTop: "2px",
                    }}
                  >
                    <label
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: "6px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvBatNhaLonConfig.gather_while_waiting_enabled}
                        onChange={(e) =>
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            gather_while_waiting_enabled: e.target.checked,
                          }))
                        }
                      />
                      <span>Đến tọa độ tập trung khi chờ tưới hoặc thu hoạch</span>
                    </label>
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                      <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                        {nvBatNhaLonConfig.gather_coords.length > 0
                          ? `Đã thêm ${nvBatNhaLonConfig.gather_coords.length} tọa độ tập trung`
                          : ""}
                      </span>
                      <button
                        type="button"
                        className="atf-btn-small"
                        disabled={!nvBatNhaLonConfig.gather_while_waiting_enabled}
                        style={{ height: "23px", padding: "0 12px" }}
                        onClick={() => setCoordModalTarget("gather_coords")}
                      >
                        Thêm
                      </button>
                    </div>
                  </div>
                </div>

                {/* Danh sách 8 tùy chọn hành vi */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "6px",
                    marginTop: "4px",
                    borderTop: "1px solid var(--atf-border)",
                    paddingTop: "6px",
                  }}
                >
                  {/* 1. Di chuyển xung quanh cây */}
                  <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                    <label
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: "6px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvBatNhaLonConfig.move_around_tree}
                        onChange={(e) =>
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            move_around_tree: e.target.checked,
                          }))
                        }
                      />
                      <span>Di chuyển xung quanh cây</span>
                    </label>
                    <select
                      className="atf-input-compact"
                      style={{ flex: 1, maxWidth: "170px", height: "24px", fontSize: "12px" }}
                      value={nvBatNhaLonConfig.move_around_mode}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          move_around_mode: e.target.value,
                        }))
                      }
                    >
                      <option value="Ngẫu nhiên">Ngẫu nhiên</option>
                    </select>
                  </div>

                  {/* 2. Bật tự động đánh */}
                  <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvBatNhaLonConfig.enable_auto_attack}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          enable_auto_attack: e.target.checked,
                        }))
                      }
                    />
                    <span>Bật tự động đánh</span>
                  </label>

                  {/* 3. Đổi tọa độ trồng cây khi bị về thành */}
                  <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvBatNhaLonConfig.change_coord_on_return_city}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          change_coord_on_return_city: e.target.checked,
                        }))
                      }
                    />
                    <span>Đổi tọa độ trồng cây khi bị về thành</span>
                  </label>

                  {/* 4. Di chuyển tránh người chơi đang bật PK */}
                  <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvBatNhaLonConfig.avoid_pk_players}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          avoid_pk_players: e.target.checked,
                        }))
                      }
                    />
                    <span>Di chuyển tránh người chơi đang bật PK</span>
                  </label>

                  {/* 5. Về thành sau khi hoàn thành */}
                  <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvBatNhaLonConfig.return_city_when_done}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          return_city_when_done: e.target.checked,
                        }))
                      }
                    />
                    <span>Về thành sau khi hoàn thành</span>
                  </label>

                  {/* 6. Trồng sau N giây khi đến vị trí */}
                  <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                    <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvBatNhaLonConfig.plant_delay_enabled}
                        onChange={(e) =>
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            plant_delay_enabled: e.target.checked,
                          }))
                        }
                      />
                      <span>Trồng sau</span>
                    </label>
                    <input
                      type="number"
                      min={0}
                      className="atf-input-compact"
                      style={{ width: "44px", textAlign: "center", height: "23px" }}
                      value={nvBatNhaLonConfig.plant_delay_sec}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          plant_delay_sec: parseInt(e.target.value, 10) || 0,
                        }))
                      }
                    />
                    <span>giây khi đến vị trí</span>
                  </div>

                  {/* 7. Chuyển vị trí ngẫu nhiên khi không thể trồng */}
                  <label style={{ display: "flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvBatNhaLonConfig.random_pos_if_blocked}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          random_pos_if_blocked: e.target.checked,
                        }))
                      }
                    />
                    <span>Chuyển vị trí ngẫu nhiên khi không thể trồng</span>
                  </label>

                  {/* 8. Về thành mua N bình Lộ Thủy khi hết */}
                  <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                    <label style={{ display: "inline-flex", alignItems: "center", gap: "6px", cursor: "pointer" }}>
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvBatNhaLonConfig.buy_lo_thuy_when_empty}
                        onChange={(e) =>
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            buy_lo_thuy_when_empty: e.target.checked,
                          }))
                        }
                      />
                      <span>Về thành mua</span>
                    </label>
                    <input
                      type="number"
                      min={1}
                      className="atf-input-compact"
                      style={{ width: "40px", textAlign: "center", height: "23px" }}
                      value={nvBatNhaLonConfig.buy_lo_thuy_qty}
                      onChange={(e) =>
                        updateNvBatNhaLon((p) => ({
                          ...p,
                          buy_lo_thuy_qty: parseInt(e.target.value, 10) || 1,
                        }))
                      }
                    />
                    <span>bình Lộ Thủy khi hết</span>
                  </div>
                </div>
              </div>
            </div>
          ) : inlineConfigScenario === "nv-bnct" ? (
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: "12px",
                padding: "4px 6px",
              }}
            >
              {/* Header Bar: Centered Title + Close × */}
              <div
                style={{
                  position: "relative",
                  height: "30px",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  background: "var(--atf-table-header-bg, #eaeff4)",
                  border: "1px solid var(--atf-border)",
                  borderRadius: "4px",
                  fontWeight: 700,
                  fontSize: "12.5px",
                  letterSpacing: "0.3px",
                  color: "var(--atf-text)",
                }}
              >
                <span>BNCT-HẠT GIỐNG-BÁT NHÃ NHỎ</span>
                <button
                  type="button"
                  className="atf-btn-icon"
                  title="Đóng cấu hình và quay lại danh sách nhiệm vụ"
                  onClick={() => setInlineConfigScenario(null)}
                  style={{
                    position: "absolute",
                    right: "4px",
                    width: "22px",
                    height: "22px",
                    fontSize: "13px",
                    fontWeight: 700,
                  }}
                >
                  ✕
                </button>
              </div>

              {/* Centered Form */}
              <div
                style={{
                  width: "100%",
                  maxWidth: "360px",
                  margin: "12px auto",
                  display: "flex",
                  flexDirection: "column",
                  gap: "14px",
                  fontSize: "12.5px",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: "12px" }}>
                  <span style={{ minWidth: "80px", color: "var(--atf-text)" }}>
                    Chọn thành:
                  </span>
                  <select
                    className="atf-input-compact"
                    style={{ flex: 1, height: "28px", fontSize: "12.5px" }}
                    value={nvBnctConfig.selected_city}
                    onChange={(e) =>
                      updateNvBnct((p) => ({
                        ...p,
                        selected_city: e.target.value,
                      }))
                    }
                  >
                    <option value="Thành hiện tại">Thành hiện tại</option>
                    <option value="Tuyền Châu">Tuyền Châu</option>
                    <option value="Biện Kinh">Biện Kinh</option>
                    <option value="Thành Đô">Thành Đô</option>
                  </select>
                </div>

                <label
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    cursor: "pointer",
                  }}
                >
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={nvBnctConfig.wait_for_bnct_reward}
                    onChange={(e) =>
                      updateNvBnct((p) => ({
                        ...p,
                        wait_for_bnct_reward: e.target.checked,
                      }))
                    }
                  />
                  <span>Đợi nhận phần thưởng BNCT</span>
                </label>
              </div>
            </div>
          ) : inlineConfigScenario === "nv-phu" ? (
            <div
              style={{
                flex: 1,
                minHeight: 0,
                display: "flex",
                flexDirection: "column",
                gap: "8px",
                padding: "4px 6px",
              }}
            >
              {/* Header Bar: Centered Title + Close × */}
              <div
                style={{
                  position: "relative",
                  height: "30px",
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  background: "var(--atf-table-header-bg, #eaeff4)",
                  border: "1px solid var(--atf-border)",
                  borderRadius: "4px",
                  fontWeight: 700,
                  fontSize: "12.5px",
                  letterSpacing: "0.3px",
                  color: "var(--atf-text)",
                }}
              >
                <span>NHIỆM VỤ PHỤ</span>
                <button
                  type="button"
                  className="atf-btn-icon"
                  title="Đóng cấu hình và quay lại danh sách nhiệm vụ"
                  onClick={() => setInlineConfigScenario(null)}
                  style={{
                    position: "absolute",
                    right: "4px",
                    width: "22px",
                    height: "22px",
                    fontSize: "13px",
                    fontWeight: 700,
                  }}
                >
                  ✕
                </button>
              </div>

              {/* Centered Form */}
              <div
                style={{
                  width: "100%",
                  maxWidth: "420px",
                  margin: "2px auto",
                  flex: 1,
                  minHeight: 0,
                  display: "flex",
                  flexDirection: "column",
                  gap: "8px",
                  fontSize: "12px",
                }}
              >
                {/* Bảng danh sách 20 nhiệm vụ phụ (kéo thả sắp xếp thứ tự) */}
                <div
                  style={{
                    flex: 1,
                    minHeight: "180px",
                    display: "flex",
                    flexDirection: "column",
                    border: "1px solid var(--atf-border)",
                    borderRadius: "4px",
                    background: "var(--atf-surface-bg, #ffffff)",
                    overflow: "hidden",
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "8px",
                      padding: "4px 8px",
                      background: "var(--atf-table-header-bg)",
                      borderBottom: "1px solid var(--atf-border)",
                      fontWeight: 600,
                      fontSize: "12px",
                      flexShrink: 0,
                    }}
                  >
                    <span style={{ width: "20px", textAlign: "center" }}>#</span>
                    <span style={{ flex: 1 }}>Tên nhiệm vụ</span>
                  </div>

                  <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
                    {nvPhuConfig.quests.map((q, idx) => {
                      const isDragging = draggedSideQuestIdx === idx;
                      const isDragOver =
                        dragOverSideQuestIdx === idx && draggedSideQuestIdx !== idx;

                      return (
                        <div
                          key={q.id}
                          draggable
                          onDoubleClick={() =>
                            updateNvPhu((prev) => ({
                              ...prev,
                              quests: prev.quests.map((item) =>
                                item.id === q.id
                                  ? { ...item, enabled: !item.enabled }
                                  : item
                              ),
                            }))
                          }
                          onDragStart={() => setDraggedSideQuestIdx(idx)}
                          onDragOver={(e) => {
                            e.preventDefault();
                            if (dragOverSideQuestIdx !== idx) {
                              setDragOverSideQuestIdx(idx);
                            }
                          }}
                          onDrop={(e) => {
                            e.preventDefault();
                            handleSideQuestDrop(idx);
                          }}
                          onDragEnd={() => {
                            setDraggedSideQuestIdx(null);
                            setDragOverSideQuestIdx(null);
                          }}
                          className={`${isDragging ? "atf-row-dragging" : ""} ${
                            isDragOver ? "atf-row-drag-over" : ""
                          }`}
                          style={{
                            display: "flex",
                            alignItems: "center",
                            gap: "8px",
                            height: "28px",
                            padding: "0 8px",
                            borderBottom: "1px solid var(--atf-border)",
                            cursor: "grab",
                            userSelect: "none",
                          }}
                          title="Click đúp để bật/tắt · Kéo thả để sắp xếp thứ tự"
                        >
                          <input
                            type="checkbox"
                            className="atf-checkbox"
                            checked={q.enabled}
                            onChange={(e) =>
                              updateNvPhu((prev) => ({
                                ...prev,
                                quests: prev.quests.map((item) =>
                                  item.id === q.id
                                    ? { ...item, enabled: e.target.checked }
                                    : item
                                ),
                              }))
                            }
                          />
                          <span
                            style={{
                              flex: 1,
                              minWidth: 0,
                              fontSize: "12.5px",
                              overflow: "hidden",
                              textOverflow: "ellipsis",
                              whiteSpace: "nowrap",
                            }}
                          >
                            {q.name}
                          </span>
                          <span
                            className="atf-drag-handle"
                            title="Kéo thả sắp xếp thứ tự"
                            style={{ fontSize: "15px", color: "var(--atf-text-muted)" }}
                          >
                            ≡
                          </span>
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* 3 tùy chọn điều kiện phía dưới */}
                <div
                  style={{
                    display: "flex",
                    flexDirection: "column",
                    gap: "7px",
                    padding: "4px 2px",
                  }}
                >
                  <label
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "8px",
                      cursor: "pointer",
                    }}
                  >
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={nvPhuConfig.unlock_storage_quest}
                      onChange={(e) =>
                        updateNvPhu((p) => ({
                          ...p,
                          unlock_storage_quest: e.target.checked,
                        }))
                      }
                    />
                    <span>Nhiệm vụ mở rương chứa đồ</span>
                  </label>

                  <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                    <label
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: "8px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvPhuConfig.stop_at_level_enabled}
                        onChange={(e) =>
                          updateNvPhu((p) => ({
                            ...p,
                            stop_at_level_enabled: e.target.checked,
                          }))
                        }
                      />
                      <span>Dừng khi nhân vật đạt</span>
                    </label>
                    <input
                      type="number"
                      min={1}
                      max={99}
                      className="atf-input-compact"
                      style={{ width: "48px", textAlign: "center", height: "23px" }}
                      value={nvPhuConfig.stop_at_level}
                      onChange={(e) =>
                        updateNvPhu((p) => ({
                          ...p,
                          stop_at_level: parseInt(e.target.value, 10) || 1,
                        }))
                      }
                    />
                    <span>cấp</span>
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                    <label
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: "8px",
                        cursor: "pointer",
                      }}
                    >
                      <input
                        type="checkbox"
                        className="atf-checkbox"
                        checked={nvPhuConfig.stop_at_reputation_enabled}
                        onChange={(e) =>
                          updateNvPhu((p) => ({
                            ...p,
                            stop_at_reputation_enabled: e.target.checked,
                          }))
                        }
                      />
                      <span>Dừng khi nhân vật đạt</span>
                    </label>
                    <input
                      type="number"
                      min={1}
                      className="atf-input-compact"
                      style={{ width: "54px", textAlign: "center", height: "23px" }}
                      value={nvPhuConfig.stop_at_reputation}
                      onChange={(e) =>
                        updateNvPhu((p) => ({
                          ...p,
                          stop_at_reputation: parseInt(e.target.value, 10) || 1,
                        }))
                      }
                    />
                    <span>danh vọng</span>
                  </div>
                </div>
              </div>
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column" }}>
              {scenarios.map((sc, idx) => {
                const isRunning = sc.runStatus === "Đang chạy";
                const isDone = sc.runStatus === "Xong" || sc.runStatus === "Hoàn tất";
                const isDragging = draggedScenarioIdx === idx;
                const isDragOver = dragOverScenarioIdx === idx && draggedScenarioIdx !== idx;
                const showSettings = sc.hasConfig !== false;

                return (
                  <div
                    key={sc.id}
                    draggable
                    onDoubleClick={() =>
                      handleToggleScenario(sc.id, !sc.enabled)
                    }
                    onDragStart={() => setDraggedScenarioIdx(idx)}
                    onDragOver={(e) => {
                      e.preventDefault();
                      if (dragOverScenarioIdx !== idx) {
                        setDragOverScenarioIdx(idx);
                      }
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      handleScenarioDrop(idx);
                    }}
                    onDragEnd={() => {
                      setDraggedScenarioIdx(null);
                      setDragOverScenarioIdx(null);
                    }}
                    className={`${isDragging ? "atf-row-dragging" : ""} ${
                      isDragOver ? "atf-row-drag-over" : ""
                    }`}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: "8px",
                      height: "32px",
                      padding: "0 6px",
                      borderBottom: "1px solid var(--atf-border)",
                      cursor: "grab",
                      userSelect: "none",
                    }}
                    title="Click đúp để bật/tắt · Kéo thả để sắp xếp thứ tự ưu tiên"
                  >
                    {/* 1. Checkbox */}
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={sc.enabled}
                      onChange={(e) =>
                        handleToggleScenario(sc.id, e.target.checked)
                      }
                      style={{ flexShrink: 0 }}
                    />

                    {/* 2. Tên nhiệm vụ */}
                    <span
                      style={{
                        flex: 1,
                        minWidth: 0,
                        fontSize: "12.5px",
                        fontWeight: 500,
                        color: "var(--atf-text)",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                      title={sc.title}
                    >
                      {sc.title}
                    </span>

                    {/* 3. Trạng thái */}
                    <span
                      style={{
                        minWidth: "74px",
                        textAlign: "center",
                        fontSize: "11.5px",
                        padding: "2px 8px",
                        borderRadius: "4px",
                        background: isRunning
                          ? "rgba(37, 99, 235, 0.12)"
                          : isDone
                          ? "rgba(21, 128, 61, 0.12)"
                          : "var(--atf-canvas-bg)",
                        color: isRunning
                          ? "var(--atf-primary)"
                          : isDone
                          ? "var(--atf-online)"
                          : "var(--atf-text-muted)",
                        fontWeight: isRunning || isDone ? 600 : 500,
                        flexShrink: 0,
                      }}
                    >
                      {sc.runStatus}
                    </span>

                    {/* 4. Icon ⚙ to rõ (28x28px) */}
                    {showSettings ? (
                      <button
                        type="button"
                        className="atf-btn-icon-lg"
                        title={`Cấu hình ${sc.title}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (
                            sc.id === "nv-chinhtuyen" ||
                            sc.id === "nv-sumon" ||
                            sc.id === "nv-batnha-lon" ||
                            sc.id === "nv-phu"
                          ) {
                            setInlineConfigScenario(sc.id);
                          } else if (
                            sc.id === "nv-nop-chungthu" ||
                            sc.id === "nv-trong-hatgiong"
                          ) {
                            setInlineConfigScenario("nv-bnct");
                          } else {
                            setEditingScenarioModal(sc.id);
                          }
                        }}
                      >
                        ⚙
                      </button>
                    ) : (
                      <span style={{ width: "28px", height: "28px", flexShrink: 0 }} />
                    )}
                  </div>
                );
              })}
            </div>
          ))}

        {/* TAB 2: TIỆN ÍCH */}
        {activeTab === "utilities" && (
          <UtilitiesTab
            appId={appId}
            config={utilitiesConfig}
            onChange={updateUtilitiesConfig}
            emulators={emulators}
            selectedSerial={selectedSerial}
            ldSettings={ldSettings}
            setLdSettings={setLdSettings}
            detectedLdPath={detectedLdPath}
            isLdAvailable={isLdAvailable}
            setDetectedLdPath={setDetectedLdPath}
            setIsLdAvailable={setIsLdAvailable}
            setEmulators={setEmulators}
            profilePackage={profile?.package}
            addLog={addLog}
            testAction={utilTestAction}
          />
        )}

        {/* TAB 3: THÔNG TIN */}
        {activeTab === "info" && (
          <div style={{ display: "flex", flexDirection: "column", gap: "10px" }}>
            <div
              style={{
                border: "1px solid var(--atf-border)",
                borderRadius: "6px",
                padding: "10px",
                background: "var(--atf-canvas-bg)",
              }}
            >
              <h4 style={{ margin: "0 0 8px 0" }}>Thông Số Hồ Sơ Ứng Dụng</h4>
              <div
                style={{
                  display: "grid",
                  gridTemplateColumns: "140px 1fr",
                  gap: "6px",
                  fontSize: "12px",
                }}
              >
                <span style={{ color: "var(--atf-text-muted)" }}>ID:</span>
                <strong>{profile?.id}</strong>

                <span style={{ color: "var(--atf-text-muted)" }}>Tên ứng dụng:</span>
                <strong>{profile?.name}</strong>

                <span style={{ color: "var(--atf-text-muted)" }}>Package:</span>
                <code style={{ fontSize: "11px" }}>{profile?.package}</code>

                <span style={{ color: "var(--atf-text-muted)" }}>Activity:</span>
                <code style={{ fontSize: "11px" }}>{profile?.mainActivity}</code>

                <span style={{ color: "var(--atf-text-muted)" }}>Kiến trúc (Arch):</span>
                <span>{profile?.arch}</span>

                <span style={{ color: "var(--atf-text-muted)" }}>Game Engine:</span>
                <span>{profile?.runtime.engine}</span>

                <span style={{ color: "var(--atf-text-muted)" }}>Thư viện Native:</span>
                <span>{profile?.runtime.nativeLibrary || "—"}</span>

                <span style={{ color: "var(--atf-text-muted)" }}>Địa chỉ Base (MCP):</span>
                <code>{telemetry?.inspection?.baseAddress || profile?.runtime.baseAddress || "—"}</code>
              </div>
            </div>

            {/* Verified Telemetry Box */}
            <div
              style={{
                border: "1px solid var(--atf-border)",
                borderRadius: "6px",
                padding: "10px",
                background: "var(--atf-canvas-bg)",
              }}
            >
              <h4 style={{ margin: "0 0 6px 0" }}>
                Điểm Neo Trạng Thái (MCP game_inspector Telemetry)
              </h4>
              <p
                style={{
                  fontSize: "11px",
                  color: "var(--atf-text-muted)",
                  margin: "0 0 8px 0",
                }}
              >
                Các symbol và offset được xác minh thực tế qua MCP game_inspector trên thiết bị
                127.0.0.1:5557 (libMyGame.so):
              </p>

              <div style={{ maxHeight: "130px", overflowY: "auto" }}>
                <table className="atf-grid-table">
                  <thead>
                    <tr>
                      <th>Symbol / Component</th>
                      <th>Nhóm</th>
                      <th>Offset</th>
                      <th>Xác minh</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <td>KUiLogin</td>
                      <td>ui</td>
                      <td>3017098</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>KLogin::SendUserLoginRequest</td>
                      <td>network</td>
                      <td>3223697</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>KUiSelServer</td>
                      <td>ui</td>
                      <td>2833900</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>SelRole</td>
                      <td>player</td>
                      <td>2942728</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>KUiTaskNote</td>
                      <td>ui</td>
                      <td>2862516</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>15KUiNewTaskInfos</td>
                      <td>ui</td>
                      <td>3207926</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>KUiNewTaskFace</td>
                      <td>ui</td>
                      <td>2648431</td>
                      <td><span className="atf-badge atf-badge-online">Verified</span></td>
                    </tr>
                    <tr>
                      <td>HUD Character pointers</td>
                      <td>runtime</td>
                      <td>—</td>
                      <td><span className="atf-badge atf-badge-warn">pending_capture</span></td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </main>

      {/* 4. Bottom Region: Resizable High-Contrast Dark Live Log */}
      <section
        style={{
          height: `${logHeightDip}px`,
          minHeight: "80px",
          maxHeight: "350px",
          background: "#1e222a",
          color: "#e2e8f0",
          display: "flex",
          flexDirection: "column",
          flexShrink: 0,
        }}
      >
        {/* Vertical Resize Handle */}
        <div
          className="atf-log-resize-handle"
          onMouseDown={handleLogResizeMouseDown}
          title="Kéo lên / xuống để thay đổi chiều cao khung Nhật ký (80px - 350px)"
        />

        <div
          style={{
            height: "24px",
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            padding: "0 8px",
            borderBottom: "1px solid #334155",
            fontSize: "11px",
            fontWeight: 700,
            color: "#cbd5e1",
            flexShrink: 0,
          }}
        >
          <span>Nhật ký thời gian thực ({logs.length})</span>
          <div style={{ display: "flex", gap: "4px", alignItems: "center" }}>
            <button
              type="button"
              className="atf-btn-icon"
              title="Phóng to / Thu nhỏ vùng log"
              onClick={() => setLogHeightDip((h) => (h > 150 ? 110 : 240))}
              style={{
                height: "20px",
                width: "20px",
                fontSize: "12px",
                background: "transparent",
                borderColor: "#475569",
                color: "#cbd5e1",
              }}
            >
              ⇕
            </button>
            <button
              type="button"
              className="atf-btn-icon"
              title="Xóa sạch log"
              onClick={() => setLogs([])}
              style={{
                height: "20px",
                width: "20px",
                fontSize: "12px",
                background: "transparent",
                borderColor: "#475569",
                color: "#cbd5e1",
              }}
            >
              ✕
            </button>
          </div>
        </div>

        <div
          ref={logScrollRef}
          style={{
            flex: 1,
            padding: "5px 8px",
            overflowY: "auto",
            fontFamily: "Consolas, monospace",
            fontSize: "11px",
            lineHeight: "1.45",
          }}
        >
          {logs.length === 0 ? (
            <span style={{ color: "#94a3b8" }}>
              Chức năng được thực hiện từ trên xuống dưới. Kéo thả để sắp xếp thứ tự. Tích chọn giả lập để tự động chạy.
            </span>
          ) : (
            logs.map((l, idx) => {
              const color =
                l.level === "error"
                  ? "#f87171"
                  : l.level === "success"
                  ? "#4ade80"
                  : l.level === "warn"
                  ? "#fbbf24"
                  : "#e2e8f0";

              return (
                <div key={idx} style={{ color, marginBottom: "2px" }}>
                  <span style={{ color: "#94a3b8" }}>[{l.timestamp}]</span>{" "}
                  {l.serial && l.serial !== "System" && (
                    <span style={{ color: "#60a5fa", fontWeight: 600 }}>
                      [{l.serial}]{" "}
                    </span>
                  )}
                  {l.message}
                </div>
              );
            })
          )}
        </div>
      </section>

      {/* MODAL 1: CẤU HÌNH TÀI KHOẢN THEO TỪNG GIẢ LẬP */}
      {editingAccountModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1000,
          }}
        >
          <div
            style={{
              width: "360px",
              maxWidth: "calc(100vw - 24px)",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border, #dce2ea)",
              borderRadius: "8px",
              padding: "16px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0, 0, 0, 0.5)",
              zIndex: 1001,
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                borderBottom: "1px solid var(--atf-border)",
                paddingBottom: "6px",
              }}
            >
              <strong>Cấu hình tài khoản ({editingAccountModal.serial})</strong>
              <button
                type="button"
                className="atf-btn-icon"
                onClick={() => setEditingAccountModal(null)}
              >
                ✕
              </button>
            </div>

            <label style={{ display: "flex", flexDirection: "column", gap: "2px" }}>
              <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                Loại tài khoản:
              </span>
              <select
                className="atf-input-compact"
                value={editingAccountModal.account.accountType}
                onChange={(e) =>
                  setEditingAccountModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          account: {
                            ...prev.account,
                            accountType: e.target.value,
                          },
                        }
                      : null
                  )
                }
              >
                <option value="tpl_id">TPL ID (Tepaylink)</option>
                <option value="normal">Tài khoản thường</option>
                <option value="quick">Chơi nhanh (Quick Play)</option>
              </select>
            </label>

            <label style={{ display: "flex", flexDirection: "column", gap: "2px" }}>
              <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                Tài khoản (Username):
              </span>
              <input
                type="text"
                className="atf-input-compact"
                value={editingAccountModal.account.username}
                onChange={(e) =>
                  setEditingAccountModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          account: { ...prev.account, username: e.target.value },
                        }
                      : null
                  )
                }
              />
            </label>

            <label style={{ display: "flex", flexDirection: "column", gap: "2px" }}>
              <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                Mật khẩu:
              </span>
              <input
                type="password"
                className="atf-input-compact"
                placeholder="Để trống nếu đã lưu trong game"
                value={editingAccountModal.account.password || ""}
                onChange={(e) =>
                  setEditingAccountModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          account: { ...prev.account, password: e.target.value },
                        }
                      : null
                  )
                }
              />
            </label>

            <label style={{ display: "flex", flexDirection: "column", gap: "2px" }}>
              <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                Máy chủ (Nhóm server):
              </span>
              <input
                type="text"
                className="atf-input-compact"
                value={editingAccountModal.account.serverGroup}
                onChange={(e) =>
                  setEditingAccountModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          account: {
                            ...prev.account,
                            serverGroup: e.target.value,
                          },
                        }
                      : null
                  )
                }
              />
            </label>

            <label style={{ display: "flex", flexDirection: "column", gap: "2px" }}>
              <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                Tên máy chủ (Ưu tiên nếu khác rỗng):
              </span>
              <input
                type="text"
                className="atf-input-compact"
                placeholder="Ví dụ: S21. Kim Quy (07/11)"
                value={editingAccountModal.account.serverName}
                onChange={(e) =>
                  setEditingAccountModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          account: {
                            ...prev.account,
                            serverName: e.target.value,
                          },
                        }
                      : null
                  )
                }
              />
            </label>

            <div style={{ display: "flex", gap: "8px" }}>
              <label
                style={{
                  flex: 1,
                  display: "flex",
                  flexDirection: "column",
                  gap: "2px",
                }}
              >
                <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                  Tên nhân vật:
                </span>
                <input
                  type="text"
                  className="atf-input-compact"
                  value={editingAccountModal.account.characterName}
                  onChange={(e) =>
                    setEditingAccountModal((prev) =>
                      prev
                        ? {
                            ...prev,
                            account: {
                              ...prev.account,
                              characterName: e.target.value,
                            },
                          }
                        : null
                    )
                  }
                />
              </label>

              <label
                style={{
                  width: "70px",
                  display: "flex",
                  flexDirection: "column",
                  gap: "2px",
                }}
              >
                <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                  Slot:
                </span>
                <input
                  type="number"
                  min={1}
                  max={3}
                  className="atf-input-compact"
                  value={editingAccountModal.account.characterSlot}
                  onChange={(e) =>
                    setEditingAccountModal((prev) =>
                      prev
                        ? {
                            ...prev,
                            account: {
                              ...prev.account,
                              characterSlot: parseInt(e.target.value, 10) || 1,
                            },
                          }
                        : null
                    )
                  }
                />
              </label>
            </div>

            <div
              style={{
                display: "flex",
                justifyContent: "flex-end",
                gap: "6px",
                marginTop: "6px",
                borderTop: "1px solid var(--atf-border)",
                paddingTop: "8px",
              }}
            >
              <button
                type="button"
                className="atf-btn-small"
                onClick={() => setEditingAccountModal(null)}
              >
                Hủy
              </button>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={handleSaveAccountModal}
              >
                Lưu cấu hình
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL 2: CẤU HÌNH KỊCH BẢN (TÂN THỦ / MÔN PHÁI) */}
      {editingScenarioModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1000,
          }}
        >
          <div
            style={{
              width: "360px",
              maxWidth: "calc(100vw - 24px)",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border, #dce2ea)",
              borderRadius: "8px",
              padding: "16px",
              display: "flex",
              flexDirection: "column",
              gap: "12px",
              boxShadow: "0 20px 50px rgba(0, 0, 0, 0.5)",
              zIndex: 1001,
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                borderBottom: "1px solid var(--atf-border)",
                paddingBottom: "6px",
              }}
            >
              <strong>
                Cấu hình:{" "}
                {scenarios.find((s) => s.id === editingScenarioModal)?.title ||
                  editingScenarioModal}
              </strong>
              <button
                type="button"
                className="atf-btn-icon"
                onClick={() => setEditingScenarioModal(null)}
              >
                ✕
              </button>
            </div>

            {editingScenarioModal === "auth-flow" ? (
              <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
                <p style={{ margin: 0, color: "var(--atf-text-muted)" }}>
                  Cấu hình đăng nhập chi tiết có thể chỉnh trực tiếp trên từng giả lập qua nút
                  <strong> ... </strong> ở danh sách trên.
                </p>
                <div style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                  Tài khoản mặc định: <strong>{accounts?.defaultAccount.username}</strong> |
                  Máy chủ: <strong>{accounts?.defaultAccount.serverName}</strong> |
                  Nhân vật: <strong>{accounts?.defaultAccount.characterName}</strong>
                </div>
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: "9px" }}>
                {/* Checkbox Tự gia nhập môn phái */}
                <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={scenarioConfigs.autoJoinFaction}
                    onChange={(e) =>
                      setScenarioConfigs((prev) => ({
                        ...prev,
                        autoJoinFaction: e.target.checked,
                      }))
                    }
                  />
                  <strong>Tự gia nhập môn phái</strong>
                </label>

                {/* 2 Dropdown Môn phái & Hệ */}
                <div
                  style={{
                    display: "flex",
                    gap: "8px",
                    paddingLeft: "22px",
                    opacity: scenarioConfigs.autoJoinFaction ? 1 : 0.6,
                  }}
                >
                  <label style={{ flex: 1, display: "flex", flexDirection: "column", gap: "2px" }}>
                    <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                      Môn phái:
                    </span>
                    <select
                      className="atf-input-compact"
                      value={scenarioConfigs.targetFaction}
                      disabled={!scenarioConfigs.autoJoinFaction}
                      onChange={(e) => {
                        const nextFac = e.target.value;
                        const routes = factionsList
                          .filter((f) => f.faction === nextFac)
                          .map((f) => f.route);
                        setScenarioConfigs((prev) => ({
                          ...prev,
                          targetFaction: nextFac,
                          targetRoute: routes[0] || "Tục Gia",
                        }));
                      }}
                    >
                      {uniqueFactions.map((fac) => (
                        <option key={fac} value={fac}>
                          {fac}
                        </option>
                      ))}
                    </select>
                  </label>

                  <label style={{ flex: 1, display: "flex", flexDirection: "column", gap: "2px" }}>
                    <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
                      Hệ:
                    </span>
                    <select
                      className="atf-input-compact"
                      value={scenarioConfigs.targetRoute}
                      disabled={!scenarioConfigs.autoJoinFaction}
                      onChange={(e) =>
                        setScenarioConfigs((prev) => ({
                          ...prev,
                          targetRoute: e.target.value,
                        }))
                      }
                    >
                      {availableRoutes.map((r) => (
                        <option key={r} value={r}>
                          {r}
                        </option>
                      ))}
                    </select>
                  </label>
                </div>

                <div className="atf-dropdown-divider" />

                {/* Sub-checkboxes */}
                <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={scenarioConfigs.equipStarterGear}
                    onChange={(e) =>
                      setScenarioConfigs((prev) => ({
                        ...prev,
                        equipStarterGear: e.target.checked,
                      }))
                    }
                  />
                  <span>Mặc trang bị tân thủ</span>
                </label>

                <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={scenarioConfigs.claimLevel10Gift}
                    onChange={(e) =>
                      setScenarioConfigs((prev) => ({
                        ...prev,
                        claimLevel10Gift: e.target.checked,
                      }))
                    }
                  />
                  <span>Nhận quà cấp 10</span>
                </label>

                <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                  <input
                    type="checkbox"
                    className="atf-checkbox"
                    checked={scenarioConfigs.skipFinalLetter}
                    onChange={(e) =>
                      setScenarioConfigs((prev) => ({
                        ...prev,
                        skipFinalLetter: e.target.checked,
                      }))
                    }
                  />
                  <span>Bỏ qua nhiệm vụ chuyển thư</span>
                </label>
              </div>
            )}

            <div
              style={{
                display: "flex",
                justifyContent: "flex-end",
                gap: "6px",
                borderTop: "1px solid var(--atf-border)",
                paddingTop: "8px",
              }}
            >
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={() => {
                  setEditingScenarioModal(null);
                  addLog("Đã lưu tùy chọn kịch bản.", "info");
                }}
              >
                Đóng & Áp dụng
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL 3: QUẢN LÝ TỌA ĐỘ (SÓI XANH/XÁM, BÁT NHÃ, TẬP TRUNG) */}
      {coordModalTarget && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1000,
          }}
        >
          <div
            style={{
              width: "360px",
              maxWidth: "calc(100vw - 24px)",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border, #dce2ea)",
              borderRadius: "8px",
              padding: "14px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0, 0, 0, 0.5)",
              zIndex: 1001,
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                borderBottom: "1px solid var(--atf-border)",
                paddingBottom: "6px",
              }}
            >
              <strong>
                {coordModalTarget === "wolf_coords"
                  ? "Tọa độ Sói xanh, Sói xám"
                  : coordModalTarget === "custom_coords"
                  ? "Tọa độ trồng cây Bát Nhã"
                  : "Tọa độ tập trung"}
              </strong>
              <button
                type="button"
                className="atf-btn-icon"
                onClick={() => setCoordModalTarget(null)}
              >
                ✕
              </button>
            </div>

            {/* Form thêm tọa độ Map / X / Y */}
            <div style={{ display: "flex", gap: "6px", alignItems: "center" }}>
              <input
                type="text"
                className="atf-input-compact"
                placeholder="Tên bản đồ"
                style={{ flex: 1, height: "26px" }}
                value={newCoordMap}
                onChange={(e) => setNewCoordMap(e.target.value)}
              />
              <input
                type="number"
                className="atf-input-compact"
                placeholder="X"
                style={{ width: "54px", height: "26px", textAlign: "center" }}
                value={newCoordX}
                onChange={(e) => setNewCoordX(parseInt(e.target.value, 10) || 0)}
              />
              <input
                type="number"
                className="atf-input-compact"
                placeholder="Y"
                style={{ width: "54px", height: "26px", textAlign: "center" }}
                value={newCoordY}
                onChange={(e) => setNewCoordY(parseInt(e.target.value, 10) || 0)}
              />
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                style={{ height: "26px", padding: "0 10px" }}
                onClick={() => {
                  const entry: CoordEntry = {
                    map: newCoordMap.trim() || "Bản đồ",
                    x: newCoordX,
                    y: newCoordY,
                  };
                  if (coordModalTarget === "wolf_coords") {
                    updateNvSuMon((p) => ({
                      ...p,
                      wolf_coords: [...p.wolf_coords, entry],
                    }));
                  } else if (coordModalTarget === "custom_coords") {
                    updateNvBatNhaLon((p) => ({
                      ...p,
                      custom_coords: [...p.custom_coords, entry],
                    }));
                  } else {
                    updateNvBatNhaLon((p) => ({
                      ...p,
                      gather_coords: [...p.gather_coords, entry],
                    }));
                  }
                }}
              >
                Thêm
              </button>
            </div>

            {/* Danh sách tọa độ đã thêm */}
            <div
              style={{
                border: "1px solid var(--atf-border)",
                borderRadius: "4px",
                maxHeight: "160px",
                overflowY: "auto",
                background: "var(--atf-canvas-bg)",
              }}
            >
              {(coordModalTarget === "wolf_coords"
                ? nvSuMonConfig.wolf_coords
                : coordModalTarget === "custom_coords"
                ? nvBatNhaLonConfig.custom_coords
                : nvBatNhaLonConfig.gather_coords
              ).length === 0 ? (
                <div style={{ padding: "10px", textAlign: "center", color: "var(--atf-text-muted)", fontSize: "11.5px" }}>
                  Chưa có tọa độ nào.
                </div>
              ) : (
                (coordModalTarget === "wolf_coords"
                  ? nvSuMonConfig.wolf_coords
                  : coordModalTarget === "custom_coords"
                  ? nvBatNhaLonConfig.custom_coords
                  : nvBatNhaLonConfig.gather_coords
                ).map((c, idx) => (
                  <div
                    key={idx}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      padding: "4px 8px",
                      borderBottom: "1px solid var(--atf-border)",
                      fontSize: "12px",
                    }}
                  >
                    <span>
                      #{idx + 1} · {c.map} ({c.x}, {c.y})
                    </span>
                    <button
                      type="button"
                      className="atf-btn-icon"
                      style={{ width: "20px", height: "20px", fontSize: "11px" }}
                      onClick={() => {
                        if (coordModalTarget === "wolf_coords") {
                          updateNvSuMon((p) => ({
                            ...p,
                            wolf_coords: p.wolf_coords.filter((_, i) => i !== idx),
                          }));
                        } else if (coordModalTarget === "custom_coords") {
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            custom_coords: p.custom_coords.filter((_, i) => i !== idx),
                          }));
                        } else {
                          updateNvBatNhaLon((p) => ({
                            ...p,
                            gather_coords: p.gather_coords.filter((_, i) => i !== idx),
                          }));
                        }
                      }}
                    >
                      ✕
                    </button>
                  </div>
                ))
              )}
            </div>

            <div style={{ display: "flex", justifyContent: "flex-end" }}>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={() => setCoordModalTarget(null)}
              >
                Xong
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MULTI-LEVEL CONTEXT MENU (⋯) — Main menu + Left-opening Submenus */}
      {contextMenu && (
        <div
          onMouseDown={(e) => e.stopPropagation()}
          style={{
            position: "fixed",
            top: `${contextMenu.top}px`,
            right: `${contextMenu.right}px`,
            width: "168px",
            background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
            color: currentTheme === "dark" ? "#e8edf5" : "#172033",
            border: "1px solid var(--atf-border, #cbd5e1)",
            borderRadius: "6px",
            boxShadow: "0 10px 28px rgba(0, 0, 0, 0.25)",
            padding: "4px 0",
            zIndex: 1000,
            fontSize: "12.5px",
            userSelect: "none",
          }}
        >
          {/* 1. Đăng nhập */}
          <div
            onMouseEnter={() => setActiveSubmenu(null)}
            onClick={() => {
              const serial = contextMenu.dev.serial;
              setContextMenu(null);
              handleOpenAccountModal(serial);
            }}
            style={{
              display: "flex",
              alignItems: "center",
              gap: "8px",
              padding: "6px 12px",
              cursor: "pointer",
            }}
            className="atf-menu-item"
          >
            <span style={{ width: "16px", textAlign: "center" }}>👤</span>
            <span style={{ flex: 1 }}>Đăng nhập</span>
          </div>

          {/* 2. Toàn bộ ▸ */}
          <div
            style={{ position: "relative" }}
            onMouseEnter={() => setActiveSubmenu("all")}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: "8px",
                padding: "6px 12px",
                cursor: "pointer",
                background:
                  activeSubmenu === "all"
                    ? "var(--atf-row-focus, #e0e7ff)"
                    : "transparent",
              }}
            >
              <span style={{ width: "16px" }} />
              <span style={{ flex: 1 }}>Toàn bộ</span>
              <span style={{ fontSize: "10px", color: "var(--atf-text-muted)" }}>
                ▸
              </span>
            </div>

            {activeSubmenu === "all" && (
              <div
                style={{
                  position: "absolute",
                  right: "100%",
                  top: 0,
                  marginRight: "3px",
                  width: "172px",
                  background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
                  color: currentTheme === "dark" ? "#e8edf5" : "#172033",
                  border: "1px solid var(--atf-border, #cbd5e1)",
                  borderRadius: "6px",
                  boxShadow: "0 10px 28px rgba(0, 0, 0, 0.25)",
                  padding: "4px 0",
                  zIndex: 1001,
                }}
              >
                {/* Nhóm chạy/dừng */}
                <div
                  onClick={() => {
                    setContextMenu(null);
                    const targets = emulators.filter(
                      (e) => !hiddenSerials.includes(e.serial)
                    );
                    addLog(
                      `[Toàn bộ] Bật tất cả (${targets.length} giả lập)...`,
                      "info"
                    );
                    for (const d of targets) {
                      if (!d.armed) handleToggleEmulatorArmed(d, true);
                    }
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px", textAlign: "center" }}>✓</span>
                  <span>Bật tất cả</span>
                </div>
                <div
                  onClick={() => {
                    setContextMenu(null);
                    setRangeModal({
                      mode: "start",
                      fromIdx: 0,
                      toIdx: Math.max(0, emulators.length - 1),
                    });
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px", textAlign: "center" }}>✓</span>
                  <span>Bật từ...</span>
                </div>
                <div
                  onClick={async () => {
                    setContextMenu(null);
                    addLog("[Toàn bộ] Đang dừng tất cả kịch bản...", "warn");
                    for (const d of emulators) {
                      if (d.armed) await handleToggleEmulatorArmed(d, false);
                    }
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px" }} />
                  <span>Dừng tất cả</span>
                </div>

                <div style={{ height: "1px", background: "var(--atf-border)", margin: "4px 0" }} />

                {/* Nhóm cửa sổ */}
                <div
                  onClick={async () => {
                    setContextMenu(null);
                    let count = 0;
                    for (const d of emulators) {
                      if (d.topHwnd && d.topHwnd > 0) {
                        await tauriClient.ldShowWindow(d.topHwnd).catch(() => {});
                        count++;
                      }
                    }
                    addLog(`[Toàn bộ] Đã hiện ${count} cửa sổ LDPlayer.`, "info");
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px", textAlign: "center" }}>👁</span>
                  <span>Hiện tất cả</span>
                </div>
                <div
                  onClick={async () => {
                    setContextMenu(null);
                    let count = 0;
                    for (const d of emulators) {
                      if (d.topHwnd && d.topHwnd > 0) {
                        await tauriClient.ldHideWindow(d.topHwnd).catch(() => {});
                        count++;
                      }
                    }
                    addLog(`[Toàn bộ] Đã ẩn ${count} cửa sổ LDPlayer.`, "info");
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px", textAlign: "center" }}>🚫</span>
                  <span>Ẩn tất cả</span>
                </div>
                <div
                  onClick={async () => {
                    setContextMenu(null);
                    try {
                      await tauriClient.sortLdPlayerWindows();
                      addLog("[Toàn bộ] Đã sắp xếp toàn bộ cửa sổ LDPlayer.", "success");
                    } catch (e: any) {
                      addLog(`[Toàn bộ] Lỗi sắp xếp cửa sổ: ${e}`, "error");
                    }
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px" }} />
                  <span>Sắp xếp cửa sổ</span>
                </div>

                <div style={{ height: "1px", background: "var(--atf-border)", margin: "4px 0" }} />

                {/* Nhóm tắt/dọn */}
                <div
                  onClick={() => {
                    setContextMenu(null);
                    const offlines = emulators
                      .filter((e) => e.status === "offline")
                      .map((e) => e.serial);
                    setHiddenSerials((prev) =>
                      Array.from(new Set([...prev, ...offlines]))
                    );
                    addLog(
                      `[Toàn bộ] Đã ẩn ${offlines.length} giả lập OFFLINE khỏi danh sách (bấm 'Quét lại' để hiện lại).`,
                      "info"
                    );
                  }}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: "8px",
                    padding: "6px 12px",
                    cursor: "pointer",
                    color: "#EF4444",
                  }}
                >
                  <span style={{ width: "16px", textAlign: "center" }}>🗑</span>
                  <span>Xoá OFFLINE</span>
                </div>
                <div
                  onClick={() => {
                    setContextMenu(null);
                    setRangeModal({
                      mode: "quit",
                      fromIdx: 0,
                      toIdx: Math.max(0, emulators.length - 1),
                    });
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px" }} />
                  <span>Tắt từ ...</span>
                </div>
                <div
                  onClick={async () => {
                    setContextMenu(null);
                    addLog("[Toàn bộ] Đang tắt tất cả giả lập (ldconsole quitall)...", "warn");
                    try {
                      await tauriClient.ldQuitAll();
                      addLog("[Toàn bộ] Đã gửi lệnh tắt toàn bộ giả lập.", "success");
                      if (profile) {
                        const emus = await tauriClient.scanEmulators(profile.package);
                        setEmulators(emus);
                      }
                    } catch (e: any) {
                      addLog(`[Toàn bộ] Lỗi quitall: ${e}`, "error");
                    }
                  }}
                  style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
                >
                  <span style={{ width: "16px" }} />
                  <span>Tắt tất cả</span>
                </div>
              </div>
            )}
          </div>

          {/* 3. Thiết lập ▸ */}
          <div
            style={{ position: "relative" }}
            onMouseEnter={() => setActiveSubmenu("setup")}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: "8px",
                padding: "6px 12px",
                cursor: "pointer",
                background:
                  activeSubmenu === "setup"
                    ? "var(--atf-row-focus, #e0e7ff)"
                    : "transparent",
              }}
            >
              <span style={{ width: "16px" }} />
              <span style={{ flex: 1 }}>Thiết lập</span>
              <span style={{ fontSize: "10px", color: "var(--atf-text-muted)" }}>
                ▸
              </span>
            </div>

            {activeSubmenu === "setup" && (
              <div
                style={{
                  position: "absolute",
                  right: "100%",
                  top: 0,
                  marginRight: "3px",
                  width: "145px",
                  background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
                  color: currentTheme === "dark" ? "#e8edf5" : "#172033",
                  border: "1px solid var(--atf-border, #cbd5e1)",
                  borderRadius: "6px",
                  boxShadow: "0 10px 28px rgba(0, 0, 0, 0.25)",
                  padding: "4px 0",
                  zIndex: 1001,
                }}
              >
                <div
                  onClick={() => {
                    const src = contextMenu.dev.serial;
                    setContextMenu(null);
                    setCopyConfigModal({
                      sourceSerial: src,
                      selectedTargets: emulators
                        .filter((e) => e.serial !== src)
                        .map((e) => e.serial),
                    });
                  }}
                  style={{ padding: "6px 14px", cursor: "pointer" }}
                >
                  Sao chép
                </div>
                <div
                  onClick={() => {
                    const targetDev = contextMenu.dev;
                    setContextMenu(null);
                    setConfirmModal({
                      title: "Khôi phục cấu hình mặc định",
                      message: `Bạn có chắc muốn Reset toàn bộ cấu hình nhiệm vụ của ${targetDev.label} về mặc định?`,
                      onConfirm: async () => {
                        try {
                          const msg = await tauriClient.profileResetConfig(
                            appId,
                            targetDev.serial
                          );
                          addLog(`[Reset] ${msg}`, "success", targetDev.serial);
                          setNvChinhTuyenConfig(
                            await tauriClient.getNvChinhTuyenConfig(appId)
                          );
                          setNvSuMonConfig(
                            await tauriClient.getNvSuMonConfig(appId)
                          );
                          setNvBatNhaLonConfig(
                            await tauriClient.getNvBatNhaLonConfig(appId)
                          );
                          setNvBnctConfig(await tauriClient.getNvBnctConfig(appId));
                          setNvPhuConfig(await tauriClient.getNvPhuConfig(appId));
                        } catch (e: any) {
                          addLog(`Lỗi Reset cấu hình: ${e}`, "error");
                        }
                      },
                    });
                  }}
                  style={{ padding: "6px 14px", cursor: "pointer" }}
                >
                  Reset
                </div>
              </div>
            )}
          </div>

          {/* 4. Điều khiển ▸ */}
          <div
            style={{ position: "relative" }}
            onMouseEnter={() => setActiveSubmenu("control")}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: "8px",
                padding: "6px 12px",
                cursor: "pointer",
                background:
                  activeSubmenu === "control"
                    ? "var(--atf-row-focus, #e0e7ff)"
                    : "transparent",
              }}
            >
              <span style={{ width: "16px" }} />
              <span style={{ flex: 1 }}>Điều khiển</span>
              <span style={{ fontSize: "10px", color: "var(--atf-text-muted)" }}>
                ▸
              </span>
            </div>

            {activeSubmenu === "control" && (
              <div
                style={{
                  position: "absolute",
                  right: "100%",
                  top: 0,
                  marginRight: "3px",
                  width: "145px",
                  background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
                  color: currentTheme === "dark" ? "#e8edf5" : "#172033",
                  border: "1px solid var(--atf-border, #cbd5e1)",
                  borderRadius: "6px",
                  boxShadow: "0 10px 28px rgba(0, 0, 0, 0.25)",
                  padding: "4px 0",
                  zIndex: 1001,
                }}
              >
                <div
                  onClick={() => {
                    const targetDev = contextMenu.dev;
                    const nextSync = !syncModeEnabled;
                    setSyncModeEnabled(nextSync);
                    setContextMenu(null);
                    addLog(
                      `[Điều khiển] ${
                        nextSync ? "Đã BẬT" : "Đã TẮT"
                      } chế độ Đồng bộ thao tác theo giả lập ${targetDev.label} (sẵn sàng tích hợp core).`,
                      "info",
                      targetDev.serial
                    );
                  }}
                  style={{ padding: "6px 14px", cursor: "pointer" }}
                >
                  {syncModeEnabled ? "✓ Đồng bộ (Đang bật)" : "Đồng bộ"}
                </div>
                <div
                  onClick={() => {
                    const targetDev = contextMenu.dev;
                    setContextMenu(null);
                    setDeviceSettingsModal({
                      dev: targetDev,
                      width: targetDev.width || 1280,
                      height: targetDev.height || 720,
                      dpi: targetDev.dpi || 240,
                      root: ldSettings.autoRoot,
                    });
                  }}
                  style={{ padding: "6px 14px", cursor: "pointer" }}
                >
                  Cài đặt
                </div>
              </div>
            )}
          </div>

          {/* 5. Công cụ ▸ */}
          <div
            style={{ position: "relative" }}
            onMouseEnter={() => setActiveSubmenu("tools")}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: "8px",
                padding: "6px 12px",
                cursor: "pointer",
                background:
                  activeSubmenu === "tools"
                    ? "var(--atf-row-focus, #e0e7ff)"
                    : "transparent",
              }}
            >
              <span style={{ width: "16px" }} />
              <span style={{ flex: 1 }}>Công cụ</span>
              <span style={{ fontSize: "10px", color: "var(--atf-text-muted)" }}>
                ▸
              </span>
            </div>

            {activeSubmenu === "tools" && (
              <div
                style={{
                  position: "absolute",
                  right: "100%",
                  top: 0,
                  marginRight: "3px",
                  width: "160px",
                  background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
                  color: currentTheme === "dark" ? "#e8edf5" : "#172033",
                  border: "1px solid var(--atf-border, #cbd5e1)",
                  borderRadius: "6px",
                  boxShadow: "0 10px 28px rgba(0, 0, 0, 0.25)",
                  padding: "4px 0",
                  zIndex: 1001,
                }}
              >
                <div
                  onClick={async () => {
                    const targetDev = contextMenu.dev;
                    setContextMenu(null);
                    addLog(
                      `[APK] Đang mở hộp thoại chọn file APK để cài vào ${targetDev.label}...`,
                      "info",
                      targetDev.serial
                    );
                    const apkPath = await tauriClient.pickApkFile();
                    if (!apkPath) {
                      addLog("[APK] Đã hủy chọn file APK.", "warn");
                      return;
                    }
                    addLog(
                      `[APK] Đang cài đặt '${apkPath}' vào ${targetDev.label}...`,
                      "info",
                      targetDev.serial
                    );
                    try {
                      const res = await tauriClient.ldInstallApk(
                        targetDev.ldIndex ?? null,
                        targetDev.serial,
                        apkPath
                      );
                      addLog(`[APK] ${res}`, "success", targetDev.serial);
                    } catch (e: any) {
                      addLog(`[APK] Lỗi cài đặt APK: ${e}`, "error", targetDev.serial);
                    }
                  }}
                  style={{ padding: "6px 14px", cursor: "pointer" }}
                >
                  Cài đặt APK X86
                </div>
              </div>
            )}
          </div>

          <div style={{ height: "1px", background: "var(--atf-border)", margin: "4px 0" }} />

          {/* 6. Hiện giả lập */}
          <div
            onMouseEnter={() => setActiveSubmenu(null)}
            onClick={async () => {
              const targetDev = contextMenu.dev;
              setContextMenu(null);
              try {
                await tauriClient.ldShowWindow(targetDev.topHwnd || 0);
                addLog(
                  `[Cửa sổ] Đã đưa cửa sổ ${targetDev.label} lên trước màn hình.`,
                  "success",
                  targetDev.serial
                );
              } catch (e: any) {
                addLog(
                  `[Cửa sổ] Không thể hiện ${targetDev.label}: ${e}`,
                  "warn",
                  targetDev.serial
                );
              }
            }}
            style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
          >
            <span style={{ width: "16px", textAlign: "center" }}>👁</span>
            <span>Hiện giả lập</span>
          </div>

          {/* 7. Tắt giả lập */}
          <div
            onMouseEnter={() => setActiveSubmenu(null)}
            onClick={async () => {
              const targetDev = contextMenu.dev;
              setContextMenu(null);
              if (targetDev.ldIndex === undefined || targetDev.ldIndex === null) {
                addLog("Không xác định được index LDPlayer để tắt.", "error");
                return;
              }
              addLog(
                `[LDPlayer] Đang tắt giả lập ${targetDev.label} (#${targetDev.ldIndex})...`,
                "warn",
                targetDev.serial
              );
              try {
                await tauriClient.ldQuitOne(targetDev.ldIndex);
                addLog(
                  `[LDPlayer] Đã tắt ${targetDev.label}.`,
                  "success",
                  targetDev.serial
                );
                if (profile) {
                  const emus = await tauriClient.scanEmulators(profile.package);
                  setEmulators(emus);
                }
              } catch (e: any) {
                addLog(`[LDPlayer] Lỗi tắt giả lập: ${e}`, "error", targetDev.serial);
              }
            }}
            style={{ display: "flex", alignItems: "center", gap: "8px", padding: "6px 12px", cursor: "pointer" }}
          >
            <span style={{ width: "16px", textAlign: "center" }}>✖</span>
            <span>Tắt giả lập</span>
          </div>

          <div style={{ height: "1px", background: "var(--atf-border)", margin: "4px 0" }} />

          {/* 8. Xóa */}
          <div
            onMouseEnter={() => setActiveSubmenu(null)}
            onClick={() => {
              const targetDev = contextMenu.dev;
              setContextMenu(null);
              setConfirmModal({
                title: "Xác nhận xóa giả lập",
                message: `Bạn có chắc muốn xóa ${targetDev.label} khỏi danh sách hiển thị hiện tại?`,
                onConfirm: () => {
                  setHiddenSerials((prev) => [...prev, targetDev.serial]);
                  addLog(
                    `Đã xóa ${targetDev.label} khỏi danh sách hiển thị.`,
                    "info",
                    targetDev.serial
                  );
                },
              });
            }}
            style={{
              display: "flex",
              alignItems: "center",
              gap: "8px",
              padding: "6px 12px",
              cursor: "pointer",
              color: "#EF4444",
              fontWeight: 600,
            }}
          >
            <span style={{ width: "16px", textAlign: "center" }}>🗑</span>
            <span>Xóa</span>
          </div>
        </div>
      )}

      {/* MODAL: BẬT TỪ / TẮT TỪ KHOẢNG INDEX */}
      {rangeModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1005,
          }}
        >
          <div
            style={{
              width: "320px",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border)",
              borderRadius: "8px",
              padding: "14px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0,0,0,0.45)",
            }}
          >
            <strong>
              {rangeModal.mode === "start"
                ? "Bật giả lập theo khoảng Index"
                : "Tắt giả lập theo khoảng Index"}
            </strong>
            <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
              <span>Từ index:</span>
              <input
                type="number"
                className="atf-input-compact"
                style={{ width: "60px", textAlign: "center" }}
                value={rangeModal.fromIdx}
                onChange={(e) =>
                  setRangeModal((p) =>
                    p ? { ...p, fromIdx: parseInt(e.target.value, 10) || 0 } : null
                  )
                }
              />
              <span>đến:</span>
              <input
                type="number"
                className="atf-input-compact"
                style={{ width: "60px", textAlign: "center" }}
                value={rangeModal.toIdx}
                onChange={(e) =>
                  setRangeModal((p) =>
                    p ? { ...p, toIdx: parseInt(e.target.value, 10) || 0 } : null
                  )
                }
              />
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "6px" }}>
              <button
                type="button"
                className="atf-btn-small"
                onClick={() => setRangeModal(null)}
              >
                Hủy
              </button>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={async () => {
                  const { mode, fromIdx, toIdx } = rangeModal;
                  setRangeModal(null);
                  const targets = emulators.filter(
                    (e) =>
                      e.ldIndex !== undefined &&
                      e.ldIndex !== null &&
                      e.ldIndex >= fromIdx &&
                      e.ldIndex <= toIdx
                  );
                  if (mode === "start") {
                    addLog(
                      `[Toàn bộ] Bật ${targets.length} giả lập từ #${fromIdx} đến #${toIdx}...`,
                      "info"
                    );
                    for (const d of targets) {
                      handleToggleEmulatorArmed(d, true);
                    }
                  } else {
                    addLog(
                      `[Toàn bộ] Tắt ${targets.length} giả lập từ #${fromIdx} đến #${toIdx}...`,
                      "warn"
                    );
                    for (const d of targets) {
                      if (d.ldIndex !== undefined && d.ldIndex !== null) {
                        await tauriClient.ldQuitOne(d.ldIndex).catch(() => {});
                      }
                    }
                  }
                }}
              >
                Thực hiện
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: SAO CHÉP CẤU HÌNH SANG GIẢ LẬP KHÁC */}
      {copyConfigModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1005,
          }}
        >
          <div
            style={{
              width: "340px",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border)",
              borderRadius: "8px",
              padding: "14px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0,0,0,0.45)",
            }}
          >
            <strong>Sao chép cấu hình từ {copyConfigModal.sourceSerial}</strong>
            <div style={{ maxHeight: "160px", overflowY: "auto", display: "flex", flexDirection: "column", gap: "5px" }}>
              {emulators
                .filter((e) => e.serial !== copyConfigModal.sourceSerial)
                .map((e) => (
                  <label key={e.serial} style={{ display: "flex", alignItems: "center", gap: "8px" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={copyConfigModal.selectedTargets.includes(e.serial)}
                      onChange={(ev) =>
                        setCopyConfigModal((p) =>
                          p
                            ? {
                                ...p,
                                selectedTargets: ev.target.checked
                                  ? [...p.selectedTargets, e.serial]
                                  : p.selectedTargets.filter((s) => s !== e.serial),
                              }
                            : null
                        )
                      }
                    />
                    <span>{e.label}</span>
                  </label>
                ))}
            </div>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "6px" }}>
              <button type="button" className="atf-btn-small" onClick={() => setCopyConfigModal(null)}>
                Hủy
              </button>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={async () => {
                  const { sourceSerial, selectedTargets } = copyConfigModal;
                  setCopyConfigModal(null);
                  try {
                    const msg = await tauriClient.profileCopyConfig(
                      appId,
                      sourceSerial,
                      selectedTargets
                    );
                    addLog(`[Sao chép] ${msg}`, "success", sourceSerial);
                  } catch (e: any) {
                    addLog(`[Sao chép] Lỗi: ${e}`, "error");
                  }
                }}
              >
                Sao chép ngay
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: CÀI ĐẶT NHANH RIÊNG GIẢ LẬP */}
      {deviceSettingsModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1005,
          }}
        >
          <div
            style={{
              width: "340px",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border)",
              borderRadius: "8px",
              padding: "14px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0,0,0,0.45)",
            }}
          >
            <strong>Cài đặt LDPlayer: {deviceSettingsModal.dev.label}</strong>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: "8px" }}>
              <label style={{ display: "flex", flexDirection: "column", gap: "2px", fontSize: "11px" }}>
                <span>Width:</span>
                <input
                  type="number"
                  className="atf-input-compact"
                  value={deviceSettingsModal.width}
                  onChange={(e) =>
                    setDeviceSettingsModal((p) =>
                      p ? { ...p, width: parseInt(e.target.value, 10) || 1280 } : null
                    )
                  }
                />
              </label>
              <label style={{ display: "flex", flexDirection: "column", gap: "2px", fontSize: "11px" }}>
                <span>Height:</span>
                <input
                  type="number"
                  className="atf-input-compact"
                  value={deviceSettingsModal.height}
                  onChange={(e) =>
                    setDeviceSettingsModal((p) =>
                      p ? { ...p, height: parseInt(e.target.value, 10) || 720 } : null
                    )
                  }
                />
              </label>
              <label style={{ display: "flex", flexDirection: "column", gap: "2px", fontSize: "11px" }}>
                <span>DPI:</span>
                <input
                  type="number"
                  className="atf-input-compact"
                  value={deviceSettingsModal.dpi}
                  onChange={(e) =>
                    setDeviceSettingsModal((p) =>
                      p ? { ...p, dpi: parseInt(e.target.value, 10) || 240 } : null
                    )
                  }
                />
              </label>
            </div>
            <label style={{ display: "flex", alignItems: "center", gap: "8px" }}>
              <input
                type="checkbox"
                className="atf-checkbox"
                checked={deviceSettingsModal.root}
                onChange={(e) =>
                  setDeviceSettingsModal((p) =>
                    p ? { ...p, root: e.target.checked } : null
                  )
                }
              />
              <span>Bật quyền Root</span>
            </label>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "6px" }}>
              <button type="button" className="atf-btn-small" onClick={() => setDeviceSettingsModal(null)}>
                Hủy
              </button>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={async () => {
                  const { dev, width, height, dpi, root } = deviceSettingsModal;
                  setDeviceSettingsModal(null);
                  if (dev.ldIndex !== undefined && dev.ldIndex !== null) {
                    try {
                      await tauriClient.modifyLdPlayerDevice(
                        dev.ldIndex,
                        width,
                        height,
                        dpi,
                        root
                      );
                      addLog(
                        `[Cài đặt] Đã cập nhật ${dev.label}: ${width}x${height} (${dpi}dpi), Root=${root}`,
                        "success",
                        dev.serial
                      );
                    } catch (e: any) {
                      addLog(`[Cài đặt] Lỗi: ${e}`, "error");
                    }
                  }
                }}
              >
                Áp dụng
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: XÁC NHẬN HÀNH ĐỘNG (RESET / XÓA) */}
      {confirmModal && (
        <div
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0, 0, 0, 0.6)",
            backdropFilter: "blur(2px)",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            zIndex: 1005,
          }}
        >
          <div
            style={{
              width: "320px",
              background: currentTheme === "dark" ? "#1b2029" : "#ffffff",
              color: currentTheme === "dark" ? "#e8edf5" : "#172033",
              border: "1px solid var(--atf-border)",
              borderRadius: "8px",
              padding: "14px",
              display: "flex",
              flexDirection: "column",
              gap: "10px",
              boxShadow: "0 20px 50px rgba(0,0,0,0.45)",
            }}
          >
            <strong>{confirmModal.title}</strong>
            <p style={{ margin: 0, fontSize: "12px", color: "var(--atf-text-muted)" }}>
              {confirmModal.message}
            </p>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: "6px" }}>
              <button type="button" className="atf-btn-small" onClick={() => setConfirmModal(null)}>
                Hủy
              </button>
              <button
                type="button"
                className="atf-btn-small"
                style={{ background: "#EF4444", color: "#fff", borderColor: "#EF4444" }}
                onClick={() => {
                  const fn = confirmModal.onConfirm;
                  setConfirmModal(null);
                  fn();
                }}
              >
                Xác nhận
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
