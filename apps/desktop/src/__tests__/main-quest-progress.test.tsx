import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import { LiveTelemetryDetails } from "../info/InfoTab";
import { deriveDeviceLiveTaskSummary, DeviceRuntimeView, WorldSnapshot } from "../contracts";

it("renders the backend objective owner without replacing it with Sumon counts", () => {
  const expected = {
    active_task_label: "Khấu Chuẩn #742",
    objective_summary: "Côn đồ (UNKNOWN/10)",
    live_action_text: "EVENT_ALTERNATIVE_UNAVAILABLE",
  };
  const dev = { state: "NEEDS_ATTENTION", live_task_summary: expected } as DeviceRuntimeView;
  const snapshot = {
    target_monster_name: "Hủ thi",
    active_missions: [{ mission_id: 1714, progress_current: 11, progress_target: 30 }],
    live_task_summary: expected,
  } as WorldSnapshot;
  expect(deriveDeviceLiveTaskSummary(dev, snapshot)).toEqual(expected);
  snapshot.live_task_summary = null;
  expect(deriveDeviceLiveTaskSummary(dev, snapshot)).toEqual(expected);
});

it("shows independent main objectives without converting unknown kills into 0/1", () => {
  const snapshot: WorldSnapshot = {
    captured_at_ms: 100000, pid: 1, lib_base_va: 4096, sha256_verified: true,
    read_latency_ms: 100, integrity_ok: true, screen: { kind: "IN_GAME" },
    is_dead: false, is_moving: false, is_revive_modal_open: false,
    active_missions: [], pending_mission_progress: [741], completed_mission_ids: [],
    target_monster_name: "Hủ thi",
    main_quest: {
      quest_id: 741, title: "Khấu Chuẩn", branch_id: "kou-zhun", workflow_version: 1,
      workflow_verification: "DRAFT", execution_ready: false, state: "BLOCKED",
      reason_code: "QUEST_OBJECTIVE_UNVERIFIED", detail: "Chưa xác minh bộ đếm Lưu Manh",
      objectives: [
        { objective_id: "kill", kind: "KILL", target_name: "Lưu Manh", current: null, required: 20, source: null },
        { objective_id: "collect", kind: "COLLECT", target_name: "Thiêu tửu", current: 34, required: 10, source: "COHERENT_INVENTORY" },
      ],
      next_quest_id: null, observed_at_ms: 100000, checkpoint_saved_at_ms: null,
    },
  };
  const html = renderToStaticMarkup(<LiveTelemetryDetails snapshot={snapshot} />);
  expect(html).toContain("Tiêu diệt: Lưu Manh");
  expect(html).toContain("— / 20");
  expect(html).toContain("34 / 10");
  expect(html).toContain("#741 · —");
  expect(html).not.toContain("0/1");
  expect(html).not.toContain("#742");
  expect(html).not.toContain("Quái mục tiêu");
  expect(html).not.toContain("Hủ thi");
  expect(html).toContain('data-testid="main-quest-blocker"');
  expect(html).toContain("DRAFT");
  expect(html).toContain("Chưa lưu");
  expect(snapshot.main_quest?.objectives[0].current).toBeNull();
});

it("shows event cooldown, mode acknowledgement and UI evidence separately", () => {
  const snapshot = {
    quest_safety: {
      state: "WAITING_EVENT_END", reason: "Đang có hoạt động Vận Tiêu tại bản đồ nhiệm vụ.",
      event_id: "van-tieu-10-phai", event_status: "ACTIVE",
      next_window_server_ms: null, blocked_maps: [205, 604], safe_maps: [200],
      suspended_quest_id: 742, alternative_quest_id: null, cooldown_remaining_seconds: 180,
      desired_mode: "LUYEN_CONG", observed_mode: "FIGHT", requested_mode: "LUYEN_CONG",
      acknowledged_mode: null, mode_source: "RAM_PK_MODE", mode_conflict: false,
      server_clock_source: null,
    },
    objective_progress: [{
      quest_id: 742, objective_id: "kill", objective_type: "KILL", target: "Côn đồ",
      required_count: 10, observed_count: null, last_confirmed_count: null,
      observed_ui_count: 1, status: "OBSERVED_UI", evidence_source: "MANUAL_QA",
      updated_at_ms: null, unknown_reason: "AUTHORITATIVE_COUNTER_NOT_READ",
    }],
  } as WorldSnapshot;
  const html = renderToStaticMarkup(<LiveTelemetryDetails snapshot={snapshot} />);
  expect(html).toContain("UNKNOWN / 10");
  expect(html).toContain("1 / 10");
  expect(html).toContain("180 s");
  expect(html).toContain("FIGHT / Luyện công");
  expect(html).toContain("Luyện công / UNKNOWN");
  expect(html).toContain("MANUAL_QA");
  expect(html).toContain('data-testid="quest-event-blocker"');
  expect(html).not.toContain("0 / 10");
});

it("renders every unbound history observation without filling the authoritative counter", () => {
  const snapshot = {
    observation_mode: "MANUAL_QA",
    objective_progress: [{
      quest_id: 742, objective_id: "kill", objective_type: "KILL", target: "Côn đồ",
      required_count: 10, observed_count: null, last_confirmed_count: null,
      observed_ui_count: null, status: "UNBOUND_PROGRESS", evidence_source: null,
      updated_at_ms: null, unknown_reason: "HISTORY_TASK_AND_ACCEPTANCE_EPOCH_UNBOUND",
    }],
    quest_progress_observations: [1, 10, 3].map(n => ({
      evidence_id: `test-${n}`, source: "PINNED_GAME_HISTORY", target: "Côn đồ",
      reported_current: n, reported_required: 10, captured_at_ms: 100000,
      received_at_ms: null, quest_id: null, objective_id: null, target_template_key: null, quest_epoch: null,
    })),
  } as WorldSnapshot;
  const html = renderToStaticMarkup(<LiveTelemetryDetails snapshot={snapshot} />);
  expect(html).toContain("MANUAL_QA");
  for (const n of [1, 10, 3]) expect(html).toContain(`${n} / 10`);
  expect(html).toContain("UNKNOWN / 10");
  expect(html).toContain("Task/lần nhận: —");
  expect(snapshot.objective_progress?.[0].observed_count).toBeNull();
});
