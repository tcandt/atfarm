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

export interface DeviceLiveTaskSummary {
  active_task_label: string;
  objective_summary: string;
  live_action_text: string;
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
  live_task_summary?: DeviceLiveTaskSummary | null;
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

// =========================================================================
// SPEC_02 Game Attach, Dynamic Base ASLR, SHA-256 & WorldSnapshot Contracts
// Synchronized 1-1 with crates/contracts/src/game_state.rs
// =========================================================================

export interface TelemetrySymbol {
  name: string;
  group: string;
  category: string;
  rva: number;
  rva_hex: string;
  verified: boolean;
  evidence?: string | null;
}

export interface TelemetryManifest {
  target_package: string;
  main_activity: string;
  native_library: string;
  architecture: string;
  expected_sha256: string[];
  symbols: TelemetrySymbol[];
}

import kht2Maps from "../../../profiles/kht2/kb/maps_catalog.json";

export function liveMapName(mapId: number | null | undefined): string {
  if (mapId == null) return "—";
  return kht2Maps.maps.find(m => m.map_id === mapId)?.name ?? `Map ${mapId}`;
}

export type ScreenState =
  | { kind: "SPLASH" }
  | { kind: "LOGIN" }
  | { kind: "SELECT_SERVER" }
  | { kind: "SELECT_ROLE" }
  | { kind: "LOADING_MAP" }
  | { kind: "IN_GAME" }
  | { kind: "DISCONNECTED_MODAL" }
  | { kind: "DUPLICATE_LOGIN_MODAL" }
  | { kind: "MAINTENANCE_MODAL" }
  | { kind: "UNKNOWN"; signature: string };

export interface ActiveMission {
  mission_id: number;
  step_id: number | null;
  progress_current: number;
  progress_target: number;
  hyperlink_payload?: string | null;
}

export interface WorldSnapshot {
  captured_at_ms: number;
  pid: number;
  lib_base_va: number;
  sha256_verified: boolean;
  read_latency_ms: number;
  integrity_ok: boolean;
  screen: ScreenState;
  role_name?: string | null;
  level?: number | null;
  hp?: number | null;
  hp_max?: number | null;
  mp?: number | null;
  mp_max?: number | null;
  is_dead: boolean;
  map_id?: number | null;
  pos_x?: number | null;
  pos_y?: number | null;
  position_mps?: { x: number; y: number } | null;
  is_moving: boolean;
  stat_points_free?: number | null;
  faction_side?: string | null;
  sect_id?: number | null;
  branch_id?: number | null;
  active_missions: ActiveMission[];
  pending_mission_progress?: number[];
  live_task_summary?: DeviceLiveTaskSummary | null;
  main_quest?: {
    quest_id: number;
    title: string;
    branch_id: string;
    workflow_version: number;
    workflow_verification: string;
    execution_ready: boolean;
    state: string;
    reason_code: string | null;
    detail: string;
    objectives: Array<{
      objective_id: string;
      kind: string;
      target_name: string;
      current: number | null;
      required: number;
      source: string | null;
    }>;
    next_quest_id: number | null;
    observed_at_ms: number;
    checkpoint_saved_at_ms: number | null;
  } | null;
  completed_mission_ids: number[];
  active_dialog_id?: number | null;
  is_revive_modal_open: boolean;
  is_map_overlay_open?: boolean;
  is_bag_open?: boolean;
  unknown_modal_signature?: string | null;
  in_combat?: boolean;
  is_meditating?: boolean;
  target_monster_name?: string | null;
  ground_items?: Array<{ obj_id: number; name: string; pos_x: number; pos_y: number }>;
  sect_contribution?: number | null;
  sumon_daily_completed?: number | null;
  sumon_daily_accepted?: number | null;
  navigation?: {path_plans: number; waypoint_cache_hits: number; duplicate_walks_suppressed: number} | null;
  quest_safety?: {
    state: string;
    reason: string;
    event_id: string | null;
    event_status: string;
    next_window_server_ms: number | null;
    blocked_maps: number[];
    safe_maps: number[];
    suspended_quest_id: number | null;
    alternative_quest_id: number | null;
    cooldown_remaining_seconds: number | null;
    desired_mode: string;
    observed_mode: string | null;
    requested_mode: string | null;
    acknowledged_mode: string | null;
    mode_source: string;
    mode_conflict: boolean;
    server_clock_source: string | null;
  } | null;
  objective_progress?: Array<{
    quest_id: number;
    objective_id: string;
    objective_type: string;
    target: string;
    required_count: number;
    observed_count: number | null;
    last_confirmed_count: number | null;
    observed_ui_count: number | null;
    status: string;
    evidence_source: string | null;
    updated_at_ms: number | null;
    unknown_reason: string | null;
    observation_refs?: string[];
  }>;
  observation_mode?: string | null;
  quest_history_read_at_ms?: number | null;
  quest_history_read_error?: string | null;
  quest_progress_observations?: Array<{
    evidence_id: string;
    source: string;
    target: string;
    reported_current: number;
    reported_required: number;
    captured_at_ms: number;
    received_at_ms: number | null;
    quest_id: number | null;
    objective_id: string | null;
    target_template_key: number | null;
    quest_epoch: string | null;
  }>;
  sumon_server_day?: string | null;
  sumon_reset_at_ms?: number | null;
  sumon?: {
    phase: string;
    status_text: string;
    mission_id: number | null;
    description_label: string | null;
    actual_target_name: string | null;
    target_verification: string;
    current_count: number | null;
    required_count: number | null;
    accepted_today: number | null;
    completed_today: number | null;
    remaining_accepts: number | null;
    server_day: string | null;
    reset_at_ms: number | null;
    reward_confirmed: boolean | null;
    return_npc: string | null;
    destination_map: number | null;
    map_class: string;
    travel_method: string | null;
    elapsed_ms: number | null;
    retry_count: number;
    error_code: string | null;
    warnings?: Array<{code: string; blocking: boolean; reason: string; remedy: string}>;
    history: Array<{mission_id: number; confirmed_at_ms: number; completed_counter: number}>;
  } | null;
  map_name?: string | null;
  exp?: number | null;
  exp_next_level?: number | null;
  durability_min_pct?: number | null;
  silver?: number | null;
  gold?: number | null;
  cash?: number | null;
  gold_coin?: number | null;
  bag_weight?: number | null;
  bag_weight_max?: number | null;
  bag_used?: number | null;
  bag_capacity?: number | null;
  is_in_team?: boolean;
  is_team_captain?: boolean;
  team_member_count?: number;
  in_party?: boolean | null;
  is_party_leader?: boolean | null;
  party_member_count?: number | null;
  has_pending_party_invite?: boolean | null;
  party_telemetry_known?: boolean;
  locked_target_npc_id?: number | null;
  learned_skills?: Array<{ skill_id: number; level: number }>;
  combat_ram?: {
    coherent: boolean;
    normal_skill_id?: number | null;
    skills: Array<{ skill_id: number; level: number; style: number; radius_mps: number }>;
  } | null;
  verified_quest_monster_count?: number | null;
}

export interface GameRuntimeTelemetry {
  device_id: string;
  attached: boolean;
  pid: number | null;
  lib_name: string;
  lib_path: string | null;
  lib_base_va: number | null;
  lib_base_va_hex: string | null;
  sha256_actual: string | null;
  sha256_verified: boolean;
  sha256_status: "unattached" | "verified" | "mismatch" | "missing_expected" | string;
  sanity_probe_ok: boolean;
  crash_count_in_60m: number;
  updated_at_ms: number;
}

export interface GameTelemetryPayload {
  manifest: TelemetryManifest;
  runtime: GameRuntimeTelemetry | null;
}

export interface GameSnapshotUpdatedEvent {
  device_id: string;
  snapshot: WorldSnapshot;
  runtime_telemetry: GameRuntimeTelemetry;
}

// ============================================================================
// SPEC_03: Quest Engine Task Runtime Status & Event Contracts
// ============================================================================

export type TaskRuntimeStatus =
  | { kind: "NOT_STARTED" }
  | { kind: "RUNNING" }
  | { kind: "DONE" }
  | { kind: "NEED_LEVEL"; required_level: number }
  | { kind: "PAUSED" }
  | { kind: "STOPPED" }
  | { kind: "NEEDS_ATTENTION" }
  | { kind: "SKIPPED_UNKNOWN" }
  | { kind: "SKIPPED_TOO_HARD" };

export interface TaskStatusUpdate {
  device_id: string;
  task_id: string;
  status: TaskRuntimeStatus;
  detail?: string | null;
  updated_at_ms: number;
}

export type TaskBadgeTone =
  | "neutral"
  | "running"
  | "done"
  | "warn"
  | "paused"
  | "danger"
  | "unknown";

export function taskRuntimeStatusLabelVi(
  status: TaskRuntimeStatus | null | undefined
): string {
  if (!status) return "Chưa làm";
  switch (status.kind) {
    case "NOT_STARTED":
      return "Chưa làm";
    case "RUNNING":
      return "Đang chạy";
    case "DONE":
      return "Đã xong";
    case "NEED_LEVEL":
      return `Thiếu cấp Lv.${status.required_level}`;
    case "PAUSED":
      return "Tạm dừng";
    case "STOPPED":
      return "Dừng chức năng";
    case "NEEDS_ATTENTION":
      return "Cần chú ý";
    case "SKIPPED_UNKNOWN":
      return "Bỏ qua (lạ)";
    case "SKIPPED_TOO_HARD":
      return "Bỏ qua (khó)";
  }
}

export function taskRuntimeStatusTone(
  status: TaskRuntimeStatus | null | undefined
): TaskBadgeTone {
  if (!status) return "neutral";
  switch (status.kind) {
    case "NOT_STARTED":
      return "neutral";
    case "RUNNING":
      return "running";
    case "DONE":
      return "done";
    case "NEED_LEVEL":
      return "warn";
    case "PAUSED":
      return "paused";
    case "STOPPED":
      return "paused";
    case "NEEDS_ATTENTION":
      return "danger";
    case "SKIPPED_UNKNOWN":
      return "unknown";
    case "SKIPPED_TOO_HARD":
      return "warn";
  }
}

export function formatRvaHex(rva: number): string {
  if (!Number.isFinite(rva) || rva < 0) return "—";
  return `0x${Math.trunc(rva).toString(16).toUpperCase()}`;
}

export function screenStateLabelVi(screen: ScreenState | null | undefined): string {
  if (!screen) return "—";
  switch (screen.kind) {
    case "SPLASH":
      return "Màn hình chờ (Splash)";
    case "LOGIN":
      return "Đăng nhập (Login)";
    case "SELECT_SERVER":
      return "Chọn máy chủ";
    case "SELECT_ROLE":
      return "Chọn nhân vật";
    case "LOADING_MAP":
      return "Đang tải bản đồ";
    case "IN_GAME":
      return "Trong game (InGame)";
    case "DISCONNECTED_MODAL":
      return "Mất kết nối";
    case "DUPLICATE_LOGIN_MODAL":
      return "Đăng nhập trùng";
    case "MAINTENANCE_MODAL":
      return "Bảo trì máy chủ";
    case "UNKNOWN":
      return `Không xác định (${screen.signature})`;
  }
}

export function formatInGameSummary(
  snapshot: WorldSnapshot | null | undefined
): string | null {
  if (!snapshot || snapshot.screen.kind !== "IN_GAME") return null;
  const role =
    snapshot.role_name && snapshot.role_name.trim().length > 0
      ? snapshot.role_name.trim()
      : "Nhân vật";
  const lv =
    typeof snapshot.level === "number" ? ` (Lv.${snapshot.level})` : "";
  const map =
    typeof snapshot.map_id === "number" ? ` · Map ${snapshot.map_id}` : "";
  return `InGame · ${role}${lv}${map}`;
}

export function sectLabelVi(sectId: number | null | undefined): string | null {
  switch (sectId) {
    case 1:
      return "Thiếu Lâm";
    case 2:
      return "Võ Đang";
    case 3:
      return "Nga My";
    case 4:
      return "Cái Bang";
    case 5:
      return "Đường Môn";
    case 6:
      return "Dương Môn";
    case 7:
      return "Ngũ Độc";
    case 8:
      return "Côn Lôn";
    case 9:
      return "Minh Giáo";
    case 10:
      return "Thúy Yên";
    default:
      return null;
  }
}

export function formatCompactCharacterSummary(
  snapshot: WorldSnapshot | null | undefined
): string | null {
  if (!snapshot || snapshot.screen.kind !== "IN_GAME") return null;
  const sect = sectLabelVi(snapshot.sect_id);
  // Only switch to compact "Role · Lv.X · Sect" once sect is known; otherwise keep
  // SPEC_02 `formatInGameSummary` ("InGame · Role (Lv.X) · Map Y") for F09 parity.
  if (!sect) return null;
  const parts: string[] = [];
  if (snapshot.role_name && snapshot.role_name.trim().length > 0) {
    parts.push(snapshot.role_name.trim());
  }
  if (typeof snapshot.level === "number") {
    parts.push(`Lv.${snapshot.level}`);
  }
  parts.push(sect);
  return parts.length > 0 ? parts.join(" · ") : null;
}

const TASK_DISPLAY_NAMES_VI: Record<string, string> = {
  "nv-sumon": "Sư Môn",
  "nv-chinhtuyen": "Chính Tuyến",
  "nv-phu": "NV Phụ",
  "nv-hoangkim": "Hoàng Kim",
  "nv-batnhalon": "Bát Nhã Lớn",
  "nv-batnhanho": "Bát Nhã Nhỏ",
  "nv-bnct": "Bát Nhã Cửu Trùng",
  "nv-thuonghoi": "Thương Hội",
  "nv-tàngkiếm": "Tàng Kiếm",
  "nv-tangkiem": "Tàng Kiếm",
  "nv-tainguyen": "Tài Nguyên",
  "nv-nhapmon": "Nhập Môn",
};

function taskLabelForId(taskId: string | null | undefined): string {
  if (!taskId) return "Chờ nhiệm vụ";
  const key = taskId.trim().toLowerCase();
  if (TASK_DISPLAY_NAMES_VI[key]) return TASK_DISPLAY_NAMES_VI[key];
  return taskId.replace(/^nv-/i, "").toUpperCase();
}

/**
 * SPEC_24: Computes the live 2nd-line task summary for an LDPlayer card in the
 * manager table from backend `dev.live_task_summary` or live `WorldSnapshot` + `TaskStatusUpdate`.
 */
export function deduplicateLiveTaskSummary(summary: DeviceLiveTaskSummary | null): DeviceLiveTaskSummary | null {
  if (!summary) return null;
  const seen = new Set<string>();
  const unique = (value: string) => {
    const text = value.trim();
    const key = text.normalize("NFC").replace(/\s+/g, " ");
    if (!key || seen.has(key)) return "";
    seen.add(key);
    return text;
  };
  return {
    active_task_label: unique(summary.active_task_label),
    objective_summary: unique(summary.objective_summary),
    live_action_text: unique(summary.live_action_text),
  };
}

export function deriveDeviceLiveTaskSummary(
  dev: DeviceRuntimeView,
  snapshot?: WorldSnapshot | null,
  taskStatuses?: Record<string, TaskStatusUpdate> | null
): DeviceLiveTaskSummary | null {
  if (snapshot?.live_task_summary) return snapshot.live_task_summary;
  if (
    dev.live_task_summary &&
    (dev.live_task_summary.active_task_label ||
      dev.live_task_summary.objective_summary ||
      dev.live_task_summary.live_action_text)
  ) {
    return dev.live_task_summary;
  }

  const updates = taskStatuses ? Object.values(taskStatuses) : [];
  const runningTask: TaskStatusUpdate | null =
    updates.find((u) => u.status.kind === "RUNNING") ??
    (dev.active_task_id ? taskStatuses?.[dev.active_task_id] ?? null : null) ??
    updates.find((u) => u.status.kind === "NEEDS_ATTENTION") ??
    null;

  // OFFLINE device with no running/attention task stays single-line (preserves SPEC_01 F05)
  if (dev.state === "OFFLINE" && !runningTask && !dev.active_task_id) {
    return null;
  }

  const activeTaskId = runningTask?.task_id ?? dev.active_task_id ?? null;
  const activeTaskLabel = activeTaskId
    ? taskLabelForId(activeTaskId)
    : dev.state === "OFFLINE"
    ? "Ngoại tuyến"
    : dev.state === "PAUSED"
    ? "Đã tạm dừng"
    : "Chờ nhiệm vụ";

  // Extract objective (e.g. "Thiếu nữ Ô Mông Bộ (18/30)") from live task detail or WorldSnapshot
  const rawDetail = (runningTask?.detail ?? "").trim();
  let objectiveSummary = "";
  if (rawDetail.length > 0) {
    objectiveSummary = rawDetail;
  } else if (snapshot && snapshot.screen.kind === "IN_GAME") {
    const activeSumon = snapshot.active_missions.find(
      (m) => m.mission_id >= 1599 && m.mission_id <= 1736
    );
    const activePrimary =
      activeSumon ??
      snapshot.active_missions.find((m) => m.progress_target > 0) ??
      snapshot.active_missions[0];
    if (activePrimary) {
      const targetName = snapshot.target_monster_name?.trim();
      const ratio =
        activePrimary.progress_target > 0
          ? `${activePrimary.progress_current}/${activePrimary.progress_target}`
          : `#${activePrimary.mission_id}`;
      if (targetName && activePrimary.progress_target > 0) {
        objectiveSummary = `${targetName} (${ratio})`;
      } else if (targetName) {
        objectiveSummary = `${targetName}`;
      } else {
        objectiveSummary = `NV #${activePrimary.mission_id} (${ratio})`;
      }
    } else if (
      activeTaskId === "nv-sumon" &&
      typeof snapshot.sumon_daily_completed === "number"
    ) {
      objectiveSummary = snapshot.sumon?.status_text ??
        (snapshot.sumon_daily_completed >= 10
          ? "HOÀN THÀNH 10/10"
          : `Đã trả ${snapshot.sumon_daily_completed}/10`);
    }
  }

  // Extract concise live action text
  let liveActionText = "";
  const latestLog = (dev.latest_log_line ?? "").trim();
  if (dev.state === "NEEDS_ATTENTION" || dev.state === "ERROR") {
    liveActionText = latestLog || dev.status_text || "Cần chú ý";
  } else if (snapshot && snapshot.screen.kind === "IN_GAME") {
    if (snapshot.is_dead || snapshot.is_revive_modal_open) {
      liveActionText = "Đang hồi sinh";
    } else if (snapshot.is_meditating) {
      liveActionText = "Ngồi thiền hồi HP/MP";
    } else if (
      typeof snapshot.active_dialog_id === "number" &&
      snapshot.active_dialog_id > 0
    ) {
      liveActionText =
        activeTaskId === "nv-sumon"
          ? "Đang trả & nhận NV Sư Môn"
          : "Đang đối thoại NPC";
    } else if (latestLog.includes("[Nhặt đồ]")) {
      liveActionText = "Đang nhặt đồ rơi";
    } else if (snapshot.in_combat) {
      liveActionText = "Đang đánh mục tiêu";
    } else if (snapshot.is_moving) {
      liveActionText = "Đang di chuyển";
    } else if (latestLog.length > 0) {
      liveActionText = latestLog;
    } else if (dev.state === "RUNNING" || dev.state === "READY_MONITORING") {
      liveActionText = "Đang theo dõi";
    }
  } else if (latestLog.length > 0 && latestLog !== dev.status_text) {
    liveActionText = latestLog;
  }

  if (!activeTaskId && !objectiveSummary && !liveActionText) {
    return null;
  }

  return {
    active_task_label: activeTaskLabel,
    objective_summary: objectiveSummary,
    live_action_text: liveActionText,
  };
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
