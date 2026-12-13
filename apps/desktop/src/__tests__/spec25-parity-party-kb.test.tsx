import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { TaskConfigurationButton, TaskSettings, KHT2_TASK_RULES } from "../tasks/TaskSettings";
import { UtilitiesTab } from "../dashboard/UtilitiesTab";
import { DEFAULT_UTILITIES_CONFIG } from "../api/tauriClient";
import { LiveTelemetryDetails } from "../info/InfoTab";
import { Spec01DeviceRow } from "../devices/DeviceGrid";
import { DeviceRuntimeView, TaskStatusUpdate, WorldSnapshot, liveMapName } from "../contracts";

const snapshot: WorldSnapshot = {
  captured_at_ms: 100_000, pid: 25, lib_base_va: 4096, sha256_verified: true,
  integrity_ok: true, read_latency_ms: 122, screen: { kind: "IN_GAME" },
  role_name: "AutoTinhVippro", level: 16, sect_id: 2, hp: 100, hp_max: 100,
  map_id: 209, pos_x: 214, pos_y: 206, is_moving: false, is_dead: false,
  active_missions: [{ mission_id: 1729, step_id: 25, progress_current: 14, progress_target: 30 }],
  completed_mission_ids: [], is_revive_modal_open: false, target_monster_name: "Phi tặc",
  in_party: true, is_party_leader: true, party_member_count: 2, verified_quest_monster_count: 1,
};

function utility(page: 1 | 2 | 3, initialSubPanel: "party" | null = null) {
  return renderToStaticMarkup(<UtilitiesTab appId="kht2" config={DEFAULT_UTILITIES_CONFIG}
    onChange={() => {}} emulators={[]} selectedSerial="" ldSettings={{} as never}
    setLdSettings={() => {}} detectedLdPath={null} isLdAvailable={false}
    setDetectedLdPath={() => {}} setIsLdAvailable={() => {}} setEmulators={() => {}}
    addLog={() => {}} focusedDeviceId="ld-1" focusedDeviceName="LDPlayer-1"
    initialPage={page} initialSubPanel={initialSubPanel} />);
}

describe("SPEC_25 — actual task/settings, party, telemetry and KB views", () => {
  it("u155: renders the B2 NEEDS_ATTENTION detail once from status/log or backend summary", () => {
    const detail = "Mục tiêu #15908 còn sống, 2 lần phục hồi không có sát thương xác nhận";
    const dev = {
      device_id: "ld-1", display_name: "LDPlayer-1", state: "NEEDS_ATTENTION",
      status_text: "Cần chú ý", active_task_id: "nv-sumon", latest_log_line: detail,
      enabled: true, powered_on: true, live_task_summary: null,
    } as DeviceRuntimeView;
    const update: TaskStatusUpdate = {
      device_id: "ld-1", task_id: "nv-sumon", status: { kind: "NEEDS_ATTENTION" },
      detail, updated_at_ms: 100_000,
    };
    const summaries = [null, {
      active_task_label: "Sư Môn", objective_summary: detail, live_action_text: ` ${detail} `,
    }];
    for (const summary of summaries) {
      const html = renderToStaticMarkup(<Spec01DeviceRow dev={{ ...dev, live_task_summary: summary }}
        taskStatuses={{ "nv-sumon": update }} isSelected
        onSelectDevice={() => {}} onToggleDeviceEnabled={() => {}} />);
      const line = html.match(/data-testid="device-live-task-ld-1"[^>]*>(.*?)<\/div>/s)?.[1]
        .replace(/<[^>]*>/g, "");
      expect(line).toBe(`NVSư Môn·${detail}`);
      expect(line?.split(detail)).toHaveLength(2);
      // Original Rust snapshot/event fields remain untouched.
      expect(update.detail).toBe(detail);
      expect(dev.latest_log_line).toBe(detail);
    }
  });
  it("provides 17 distinct production configuration buttons and task-specific forms", () => {
    expect(KHT2_TASK_RULES).toHaveLength(17);
    expect(new Set(KHT2_TASK_RULES.map(t => t.id)).size).toBe(17);
    const buttons = renderToStaticMarkup(<>{KHT2_TASK_RULES.map(t =>
      <TaskConfigurationButton key={t.id} taskId={t.id} title={t.title} onClick={() => {}} />)}</>);
    expect(buttons.match(/data-testid="task-config-/g)).toHaveLength(17);
    for (const task of KHT2_TASK_RULES) {
      const panel = renderToStaticMarkup(<TaskSettings appId="kht2" deviceId="ld-1" taskId={task.id} />);
      expect(panel).toContain(`task-settings-${task.id}`);
      expect(panel).toContain("ld-1");
      if (task.missing_evidence.length) expect(panel).toContain("Chưa đủ KB để thực thi");
    }
  });
  it("renders all utility pages and real party settings, replacing the dead performance apply button", () => {
    expect(utility(1)).toContain("Tự tạo / mời tổ đội nhanh");
    expect(utility(2)).toContain("Cộng điểm tiềm năng");
    const kb = utility(3);
    expect(kb).toContain("Kho tri thức quái nhiệm vụ");
    expect(kb).toContain("Xuất KB JSON");
    expect(kb).toContain("Nhập KB JSON");
    expect(kb).not.toContain("GHOST MODE");
    const party = utility(1, "party");
    expect(party).toContain("Chỉ máy ATFarm");
    expect(party).toContain("120 giây / người chơi");
    expect(party).toContain("Tự nhận lời mời tại bãi nhiệm vụ");
  });
  it("shows unknown telemetry as dashes and known party/map/coordinates immediately", () => {
    expect(liveMapName(209)).toBe("Cái Bang");
    const html = renderToStaticMarkup(<LiveTelemetryDetails snapshot={snapshot} />);
    expect(html).toContain("Cái Bang");
    expect(html).toContain("(214, 206)");
    expect(html).toContain("Đội trưởng · 2/8");
    expect(html).toContain("#1729 · 14/30");
    expect(html).toContain("— / —");
    const balances = renderToStaticMarkup(<LiveTelemetryDetails snapshot={{
      ...snapshot, cash:248, gold:248, gold_coin:0,
    }} />);
    expect(balances).toContain("<dt>Tiền mặt (đồng)</dt><dd");
    expect(balances).toMatch(/Tiền mặt \(đồng\)<\/dt><dd[^>]*>248<\/dd>/);
    expect(balances).toMatch(/<dt>Vàng<\/dt><dd[^>]*>0<\/dd>/);
    expect(balances).not.toContain("Bạc / Vàng");
  });
  it("renders backend prerequisite severity and cash purchase limits without local quest decisions", () => {
    const sumon: NonNullable<WorldSnapshot["sumon"]> = {
      phase:"PAUSED",status_text:"QUEST_STATE_UNKNOWN",mission_id:1714,description_label:"Hủ thi",
      actual_target_name:"Hủ thi",target_verification:"CATALOG",current_count:11,required_count:30,
      accepted_today:null,completed_today:1,remaining_accepts:null,server_day:null,reset_at_ms:null,
      reward_confirmed:null,return_npc:null,destination_map:306,map_class:"CITY",travel_method:null,
      elapsed_ms:null,retry_count:0,error_code:"QUEST_STATE_UNKNOWN",history:[],
      warnings:[{code:"QUEST_STATE_UNKNOWN",blocking:true,reason:"Chưa xác minh mốc mở bản đồ",remedy:"Đọc điều kiện chính tuyến"}],
    };
    const html=renderToStaticMarkup(<LiveTelemetryDetails snapshot={{...snapshot,sumon}} />);
    expect(html).toContain('role="alert"');
    expect(html).toContain("Đọc điều kiện chính tuyến");
    const recoverable=renderToStaticMarkup(<LiveTelemetryDetails snapshot={{...snapshot,sumon:{
      ...sumon,warnings:[{code:"INSUFFICIENT_SILVER",blocking:false,reason:"Chạy bộ",remedy:"Theo dõi cổng"}],
    }}} />);
    expect(recoverable).toContain('role="status"');
    expect(recoverable).not.toContain('role="alert"');
    const settings=renderToStaticMarkup(<TaskSettings appId="kht2" deviceId="ld-1" taskId="nv-sumon" />);
    expect(settings).toContain("Tự mua vật phẩm nhiệm vụ");
    expect(settings).toContain("Hạn mức mỗi lần mua (đồng)");
  });
  it("the card uses live map over cached sect and stale target detail", () => {
    const device = {
      device_id: "ld-1", display_name: "LDPlayer-1", state: "RUNNING", enabled: true,
      powered_on: true, active_task_id: "nv-sumon", latest_log_line: "",
      live_task_summary: { active_task_label: "Sư Môn", objective_summary: "Trộm vặt (13/30)", live_action_text: "Đang đánh" },
    } as DeviceRuntimeView;
    const render = (s: WorldSnapshot) => renderToStaticMarkup(<Spec01DeviceRow dev={device}
      worldSnapshot={{ ...s, live_task_summary: {
        active_task_label: "Sư Môn", objective_summary: "Phi tặc (14/30)", live_action_text: "Đang đánh",
      } }} isSelected onSelectDevice={() => {}} onToggleDeviceEnabled={() => {}} />);
    const html = render(snapshot);
    expect(html).toContain("AutoTinhVippro · Lv.16 · Cái Bang");
    expect(html).toContain("PT 2/8");
    expect(html).toContain("Phi tặc (14/30)");
    expect(html).not.toContain("Trộm vặt");
    expect(html).not.toContain("127.0.0.1");
    expect(render({ ...snapshot, map_id: 312 })).toContain("AutoTinhVippro · Lv.16 · Võ Đang");
  });
});
