// Domain contracts & deterministic local service adapter for ATFarm Compact V5 (Section 05 & Section 17)
// Synchronized 1-1 with crates/contracts/src/{device.rs, logging.rs} (SPEC_01)

export type DeviceState =
  | "OFFLINE"
  | "WAITING_FOR_TASK"
  | "WAITING_LAUNCH_SLOT"
  | "LAUNCHING_EMULATOR"
  | "CHECKING_ADB"
  | "WAITING_ANDROID_BOOT"
  | "CHECKING_ROOT_AND_APP"
  | "READY_MONITORING"
  | "RUNNING"
  | "PAUSING"
  | "PAUSED"
  | "NEEDS_ATTENTION"
  | "ERROR";

export interface EmulatorRecord {
  device_id: string;
  ld_index: number;
  display_name: string;
  powered_on: boolean;
  pid: number | null;
  top_hwnd: number | null;
  adb_serial: string | null;
}

export interface DeviceRuntimeView {
  device_id: string;
  ld_index: number;
  display_name: string;
  enabled: boolean;
  state: DeviceState;
  powered_on: boolean;
  status_text: string;
  latest_log_line: string | null;
  active_task_id: string | null;
  updated_at_ms: number;
}

export interface InstanceTaskToggle {
  task_id: string;
  enabled: boolean;
  status: string; // "NOT_STARTED" | "RUNNING" | "DONE" | "PAUSED"
}

export interface InstanceProfile {
  schema_version: number;
  app_id: string;
  device_id: string;
  ld_index: number;
  display_name: string;
  enabled: boolean;
  tasks: InstanceTaskToggle[];
  extensions: Record<string, unknown>;
}

export type LogLevel = "DEBUG" | "INFO" | "SUCCESS" | "WARN" | "ERROR";

export type LogCategory =
  | "SYSTEM"
  | "EMULATOR"
  | "ADB"
  | "RECONCILER"
  | "SESSION"
  | "UI";

export interface DeviceLogEntry {
  id: number;
  timestamp_ms: number;
  last_timestamp_ms: number;
  device_id: string | null;
  device_name: string;
  level: LogLevel;
  category: LogCategory;
  message: string;
  repeat_count: number;
}

export function deviceStateLabelVi(state: DeviceState): string {
  switch (state) {
    case "OFFLINE":
      return "OFFLINE";
    case "WAITING_FOR_TASK":
      return "Chờ chọn NV";
    case "WAITING_LAUNCH_SLOT":
      return "Chờ lượt mở";
    case "LAUNCHING_EMULATOR":
      return "Đang mở LD...";
    case "CHECKING_ADB":
      return "Đang kết nối ADB";
    case "WAITING_ANDROID_BOOT":
      return "Đang khởi động Android...";
    case "CHECKING_ROOT_AND_APP":
      return "Kiểm tra Root & APK";
    case "READY_MONITORING":
      return "Sẵn sàng";
    case "RUNNING":
      return "Đang chạy";
    case "PAUSING":
      return "Đang tạm dừng";
    case "PAUSED":
      return "Tạm dừng";
    case "NEEDS_ATTENTION":
      return "Cần chú ý";
    case "ERROR":
      return "Lỗi";
  }
}

export function formatEpochTimeHHMMSS(epochMs: number): string {
  const d = new Date(epochMs);
  if (Number.isNaN(d.getTime())) return "--:--:--";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function formatDeviceLogLine(entry: DeviceLogEntry): string {
  const ts = formatEpochTimeHHMMSS(entry.last_timestamp_ms || entry.timestamp_ms);
  const suffix = entry.repeat_count > 1 ? ` (x${entry.repeat_count})` : "";
  return `[${ts}] [${entry.device_name}] ${entry.message}${suffix}`;
}

export type DeviceStatus =
  | "unknown"
  | "connecting"
  | "online"
  | "offline"
  | "unauthorized"
  | "error";

export type RunStatus =
  | "idle"
  | "preflight"
  | "running"
  | "pausing"
  | "paused"
  | "blocked"
  | "stopping"
  | "completed"
  | "failed"
  | "cancelled";

export type ObservationQuality = "verified" | "uncertain" | "unknown" | "stale";
export type ObservationSource = "screen" | "accessibility" | "authorized_api" | "manual";
export type TaskAvailability = "draft" | "tested" | "released" | "unsupported";

export interface DeviceCapabilities {
  apiLevel?: number;
  width?: number;
  height?: number;
  physicalWidth?: number;
  physicalHeight?: number;
  overrideWidth?: number;
  overrideHeight?: number;
  rotation?: number;
  model?: string;
  abi?: string;
  foregroundPackage?: string;
  gameVersion?: string;
}

export interface DeviceRecord {
  enabledPreference: boolean;
  armed: boolean;
  intentRevision: number;
  id: string;
  endpoint: string;
  label: string;
  status: DeviceStatus;
  generation: number;
  firstSeenAt: string;
  lastSeenAt?: string;
  identityFingerprint?: string;
  approved: boolean;
  capabilities?: DeviceCapabilities;
}

export interface Observation<T> {
  value: T | null;
  quality: ObservationQuality;
  source: ObservationSource;
  frameId?: string;
  observedAt: string;
  confidence?: number;
  reason?: string;
  evidenceIds: string[];
}

export interface CharacterSnapshot {
  level: Observation<number>;
  gold: Observation<string>;
  hp: Observation<number>;
  maxHp?: number;
  mp?: Observation<number>;
  maxMp?: number;
  exp: Observation<string>;
  name: Observation<string>;
  silver?: Observation<string>;
  map?: Observation<string>;
  currentQuest?: Observation<string>;
  questProgress?: Observation<string>;
  inventorySummary?: Observation<string>;
  currencyKind?: string;
  characterKey?: string;
  sessionGeneration: number;
}

export interface GoldHistoryEntry {
  id: string;
  deviceId: string;
  generation: number;
  amountDecimal: string;
  currencyKind: string;
  characterKey?: string;
  quality: ObservationQuality;
  source: ObservationSource;
  observedAt: string;
  frameId?: string;
  comparableDelta?: string;
}

export interface GoldAggregateSummary {
  totalDecimal: string | null;
  formattedViVn: string;
  verifiedCount: number;
  eligibleOnlineCount: number;
  currencyKind: string | null;
  coverageLabel: string;
}

export interface TaskManifest {
  id: string;
  version: string;
  title: string;
  enabled: boolean;
  availability: TaskAvailability;
  dependencies: string[];
  configSchemaVersion: number;
  revisionHash?: string;
  oneShot?: boolean;
  sensitiveScope?: boolean;
}

export interface JoinSectConfig {
  enabled: boolean;
  sect: string | null;
  path: string | null;
}

export interface TutorialTaskConfig {
  schemaVersion: number;
  taskId: string;
  goalLevel: number;
  joinSect: JoinSectConfig;
  skipFinalLetter: boolean;
  buyItemAtLocation: boolean;
  equipStarterGear: boolean;
  claimLevel10Gift: boolean;
}

export interface TaskPreferenceRecord {
  deviceId: string;
  taskId: string;
  enabled: boolean;
  priority: number;
  intentRevision: number;
}

export interface TaskRun {
  id: string;
  deviceId: string;
  generation: number;
  taskId: string;
  revision: string;
  configRevision?: number;
  status: RunStatus;
  branchId?: string;
  checkpointId?: string;
  errorCode?: string;
  startedAt?: string;
  endedAt?: string;
  isMock?: boolean;
}

export interface EventEnvelope {
  schemaVersion: number;
  seq: number;
  type: string;
  correlationId: string;
  deviceId?: string;
  runId?: string;
  timestamp: string;
  payload: unknown;
  severity?: "info" | "warn" | "error" | "success";
}

export interface UtilitySettings {
  repairBelowPct: number;
  reviveWaitMinutes: number;
  restoreHpMpPct: number;
  normalAttackSkill: boolean;
  pkPeaceMode: boolean;
  meditateUntilPct: number;
  meditateBelowMpPct: number;
  autoTradeEnabled: boolean;
}

export interface AppSettings {
  theme: "light" | "dark" | "system";
  splitterHeightDip: number;
  logHeightDip?: number;
  windowWidthDip: number;
  windowHeightDip: number;
  windowX?: number;
  windowY?: number;
  goldTtlSeconds: number;
  levelTtlSeconds: number;
  retentionFailureImageDays: number;
  retentionLogDays: number;
  storageQuotaMb: number;
  utilities: UtilitySettings;
}

export interface RuntimeSnapshot {
  seq: number;
  devices: DeviceRecord[];
  characters: Record<string, CharacterSnapshot>;
  goldAggregate: GoldAggregateSummary;
  tasks: TaskManifest[];
  taskPreferences: TaskPreferenceRecord[];
  activeRuns: TaskRun[];
  recentEvents: EventEnvelope[];
  settings: AppSettings;
}

export const SECT_CATALOG: Record<string, string[]> = {
  "Thiếu Lâm": ["Tục Gia", "Võ Tăng", "Thiền Tăng"],
  "Võ Đang": ["Đạo Gia", "Tục Gia"],
  "Nga Mi": ["Phật Gia", "Tục Gia"],
  "Cái Bang": ["Tịnh Y", "Ô Y"],
  "Đường Môn": ["Đường Môn"],
};

/**
 * Formats canonical decimal string using BigInt without JS Number precision loss (ATF-V5-05, ATF-V5-09).
 * Never substitutes 0 for null/unknown/invalid values.
 */
export function formatGoldViVn(canonicalDecimal: string | null | undefined): string {
  if (!canonicalDecimal) return "—";
  const trimmed = canonicalDecimal.trim();
  if (!/^\d+$/.test(trimmed)) return "—";
  try {
    const big = BigInt(trimmed);
    const digits = big.toString();
    let out = "";
    for (let i = 0; i < digits.length; i++) {
      if (i > 0 && (digits.length - i) % 3 === 0) {
        out += ".";
      }
      out += digits[i];
    }
    return out;
  } catch {
    return "—";
  }
}

/**
 * Computes online gold total using BigInt arithmetic, excluding stale/offline/unknown and duplicate characters
 * (Section 03.2, Section 17, ATF-V5-06, ATF-V5-07, ATF-V5-09).
 */
export function computeOnlineGoldAggregate(
  devices: DeviceRecord[],
  characters: Record<string, CharacterSnapshot>,
  nowEpochMs: number = Date.now(),
  ttlSeconds: number = 30
): GoldAggregateSummary {
  const onlineDevices = devices.filter((d) => d.status === "online");
  const eligibleOnlineCount = onlineDevices.length;
  let sum = 0n;
  let verifiedCount = 0;
  const seenCharacters = new Set<string>();

  for (const dev of onlineDevices) {
    const snap = characters[dev.id];
    if (!snap) continue;
    if (snap.sessionGeneration !== dev.generation) continue;
    if (snap.gold.quality !== "verified" || !snap.gold.value) continue;
    if (snap.currencyKind && snap.currencyKind !== "gold_standard") continue;

    const obsMs = Date.parse(snap.gold.observedAt);
    if (!Number.isNaN(obsMs) && nowEpochMs - obsMs > ttlSeconds * 1000) {
      continue;
    }

    if (snap.characterKey) {
      if (seenCharacters.has(snap.characterKey)) continue;
      seenCharacters.add(snap.characterKey);
    }

    if (/^\d+$/.test(snap.gold.value)) {
      sum += BigInt(snap.gold.value);
      verifiedCount += 1;
    }
  }

  if (verifiedCount === 0) {
    const coverageLabel =
      eligibleOnlineCount > 0
        ? `Tổng vàng online (0/${eligibleOnlineCount}): —`
        : "Tổng vàng online: —";
    return {
      totalDecimal: null,
      formattedViVn: "—",
      verifiedCount: 0,
      eligibleOnlineCount,
      currencyKind: null,
      coverageLabel,
    };
  }

  const totalDecimal = sum.toString();
  const formattedViVn = formatGoldViVn(totalDecimal);
  const coverageLabel =
    verifiedCount < eligibleOnlineCount
      ? `Tổng vàng online (${verifiedCount}/${eligibleOnlineCount}): ${formattedViVn}`
      : `Tổng vàng online: ${formattedViVn}`;

  return {
    totalDecimal,
    formattedViVn,
    verifiedCount,
    eligibleOnlineCount,
    currencyKind: "gold_standard",
    coverageLabel,
  };
}

/**
 * Sorts device records numerically by Level or Gold; Unknown values always sort last (ATF-V5-08).
 */
export function sortDevicesNumeric(
  devices: DeviceRecord[],
  characters: Record<string, CharacterSnapshot>,
  field: "level" | "gold" | null,
  direction: "asc" | "desc"
): DeviceRecord[] {
  if (!field) return [...devices];

  const getVal = (dev: DeviceRecord): bigint | null => {
    const snap = characters[dev.id];
    if (!snap) return null;
    if (field === "level") {
      return snap.level.quality === "verified" && snap.level.value !== null
        ? BigInt(snap.level.value)
        : null;
    }
    if (
      (snap.gold.quality === "verified" || snap.gold.quality === "stale") &&
      snap.gold.value &&
      /^\d+$/.test(snap.gold.value)
    ) {
      return BigInt(snap.gold.value);
    }
    return null;
  };

  return [...devices].sort((a, b) => {
    const va = getVal(a);
    const vb = getVal(b);
    if (va !== null && vb !== null) {
      if (va === vb) return a.id.localeCompare(b.id);
      const cmp = va < vb ? -1 : 1;
      return direction === "asc" ? cmp : -cmp;
    }
    if (va !== null && vb === null) return -1; // Unknown always last
    if (va === null && vb !== null) return 1; // Unknown always last
    return a.id.localeCompare(b.id);
  });
}

export function deviceStatusLabelVi(status: DeviceStatus): string {
  switch (status) {
    case "unknown":
      return "Chờ KT";
    case "connecting":
      return "Đang KN";
    case "online":
      return "Online";
    case "offline":
      return "Offline";
    case "unauthorized":
      return "Chưa cấp quyền";
    case "error":
      return "Lỗi";
  }
}

export function runStatusLabelVi(status: RunStatus): string {
  switch (status) {
    case "idle":
      return "Chưa chạy";
    case "preflight":
      return "Kiểm tra";
    case "running":
      return "Đang chạy";
    case "pausing":
      return "Đang tạm dừng";
    case "paused":
      return "Tạm dừng";
    case "blocked":
      return "Bị chặn";
    case "stopping":
      return "Đang dừng";
    case "completed":
      return "Hoàn tất";
    case "failed":
      return "Thất bại";
    case "cancelled":
      return "Đã hủy";
  }
}

export function createInitialRuntimeSnapshot(): RuntimeSnapshot {
  const now = new Date().toISOString();
  const s7: DeviceRecord = {
    enabledPreference: false,
    armed: false,
    intentRevision: 1,
    id: "dev-s7",
    endpoint: "192.168.1.168:5555",
    label: "Galaxy S7",
    status: "unknown",
    generation: 0,
    firstSeenAt: now,
    approved: true,
    capabilities: {
      apiLevel: 29,
      width: 960,
      height: 540,
      rotation: 1,
      model: "SM-G930F",
      abi: "arm64-v8a,armeabi-v7a,armeabi",
      foregroundPackage: "com.blackhole.jx2mobile",
      gameVersion: "1.0.32",
    },
  };

  const tasks: TaskManifest[] = [
    { id: "tutorial", version: "0.1.0", title: "[NV] Tân Thủ", enabled: true, availability: "released", dependencies: [], configSchemaVersion: 1, oneShot: true },
    { id: "gift_code", version: "0.1.0", title: "[NV] Gift Code", enabled: false, availability: "unsupported", dependencies: [], configSchemaVersion: 1 },
    { id: "sect", version: "0.1.0", title: "[NV] Sư Môn", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "thien_mon_tran", version: "0.1.0", title: "[NV] Thiên Môn Trận", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "seed", version: "0.1.0", title: "[HĐ] Hạt giống", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "bat_nha_small", version: "0.1.0", title: "[HĐ] Cây Bát Nhã nhỏ", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "bat_nha_certificate", version: "0.1.0", title: "[HĐ] Bát Nhã Chứng Thư", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "bat_nha_large", version: "0.1.0", title: "[HĐ] Cây Bát Nhã lớn", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "follow", version: "0.1.0", title: "[TĐ] Theo sau", enabled: false, availability: "unsupported", dependencies: [], configSchemaVersion: 1 },
    { id: "side_quest", version: "0.1.0", title: "[NV] Nhiệm vụ phụ", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "rabbit_banquet", version: "0.1.0", title: "[HĐ] Yến Tiệc Thỏ Nướng", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
    { id: "trade_send", version: "0.1.0", title: "[TĐ] Giao Dịch(Gửi)", enabled: false, availability: "unsupported", dependencies: [], configSchemaVersion: 1, sensitiveScope: true },
    { id: "trade_receive", version: "0.1.0", title: "[TĐ] Giao Dịch(Nhận)", enabled: false, availability: "unsupported", dependencies: [], configSchemaVersion: 1, sensitiveScope: true },
    { id: "bat_nha_bag", version: "0.1.0", title: "Nhặt túi Bát Nhã", enabled: false, availability: "unsupported", dependencies: ["tutorial"], configSchemaVersion: 1 },
  ];

  const taskPreferences: TaskPreferenceRecord[] = tasks.map((t, idx) => ({
    deviceId: "dev-s7",
    taskId: t.id,
    enabled: false,
    priority: idx + 1,
    intentRevision: 1,
  }));

  const characters: Record<string, CharacterSnapshot> = {
    "dev-s7": {
      level: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc màn hình", evidenceIds: [] },
      gold: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc số vàng", evidenceIds: [] },
      hp: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc HP", evidenceIds: [] },
      mp: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc MP", evidenceIds: [] },
      exp: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc EXP", evidenceIds: [] },
      name: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc tên nhân vật", evidenceIds: [] },
      silver: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc ngân phiếu", evidenceIds: [] },
      map: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc bản đồ", evidenceIds: [] },
      currentQuest: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc nhiệm vụ", evidenceIds: [] },
      questProgress: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa đọc tiến độ nhiệm vụ", evidenceIds: [] },
      inventorySummary: { value: null, quality: "unknown", source: "screen", observedAt: now, reason: "Chưa kiểm kê túi đồ", evidenceIds: [] },
      sessionGeneration: 0,
    },
  };

  return {
    seq: 1,
    devices: [s7],
    characters,
    goldAggregate: computeOnlineGoldAggregate([s7], characters),
    tasks,
    taskPreferences,
    activeRuns: [],
    recentEvents: [
      {
        schemaVersion: 1,
        seq: 1,
        type: "system.ready",
        correlationId: "init-1",
        timestamp: now,
        payload: { message: "[System] Chưa xác minh ADB. Chạy thật mặc định Tắt (Disarmed)." },
      },
    ],
    settings: {
      theme: "light",
      splitterHeightDip: 220,
      logHeightDip: 88,
      windowWidthDip: 660,
      windowHeightDip: 720,
      goldTtlSeconds: 30,
      levelTtlSeconds: 60,
      retentionFailureImageDays: 7,
      retentionLogDays: 30,
      storageQuotaMb: 500,
      utilities: {
        repairBelowPct: 10,
        reviveWaitMinutes: 3,
        restoreHpMpPct: 85,
        normalAttackSkill: false,
        pkPeaceMode: false,
        meditateUntilPct: 85,
        meditateBelowMpPct: 10,
        autoTradeEnabled: false,
      },
    },
  };
}
