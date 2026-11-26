import React, { useMemo, useState } from "react";
import {
  SECT_CATALOG,
  TaskManifest,
  TaskPreferenceRecord,
  TaskRun,
  TutorialTaskConfig,
  runStatusLabelVi,
} from "../contracts";

interface ControlTabProps {
  tasks: TaskManifest[];
  preferences: TaskPreferenceRecord[];
  activeRun?: TaskRun;
  tutorialConfig: TutorialTaskConfig;
  tutorialConfigRevision: number;
  onToggleTaskEnabled: (taskId: string, enabled: boolean) => void;
  onMoveTaskOrder: (taskId: string, direction: "up" | "down") => void;
  onReorderTasks?: (sourceTaskId: string, targetTaskId: string) => void;
  onSaveTutorialConfig: (nextConfig: TutorialTaskConfig) => string | null;
}

/**
 * Tab "Điều khiển" (Section 03.2 & 03.3, M03, M04, ATF-V5-11..ATF-V5-18).
 * Replaces body in-place when clicking gear icon (⚙) on [NV] Tân Thủ.
 */
export const ControlTab: React.FC<ControlTabProps> = ({
  tasks,
  preferences,
  activeRun,
  tutorialConfig,
  tutorialConfigRevision,
  onToggleTaskEnabled,
  onMoveTaskOrder,
  onReorderTasks,
  onSaveTutorialConfig,
}) => {
  const [searchQuery, setSearchQuery] = useState("");
  const [editingTaskId, setEditingTaskId] = useState<string | null>(null);
  const [draftConfig, setDraftConfig] =
    useState<TutorialTaskConfig>(tutorialConfig);
  const [isDirty, setIsDirty] = useState(false);
  const [showUnsavedPrompt, setShowUnsavedPrompt] = useState(false);
  const [configNotice, setConfigNotice] = useState<string | null>(null);
  const [draggingTaskId, setDraggingTaskId] = useState<string | null>(null);
  const [dragOverTaskId, setDragOverTaskId] = useState<string | null>(null);

  React.useEffect(() => {
    const applyAction = (type: string) => {
      if (type === "tutorial-settings") {
        setEditingTaskId("tutorial");
      } else if (type === "control-light" || type === "control-dark") {
        setEditingTaskId(null);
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

  const orderedRows = useMemo(() => {
    const prefMap = new Map(preferences.map((p) => [p.taskId, p]));
    const combined = tasks.map((manifest, idx) => {
      const pref = prefMap.get(manifest.id) ?? {
        deviceId: "dev-s7",
        taskId: manifest.id,
        enabled: false,
        priority: idx + 1,
        intentRevision: 1,
      };
      return { manifest, pref };
    });
    combined.sort((a, b) => a.pref.priority - b.pref.priority);

    const q = searchQuery.trim().toLowerCase();
    if (!q) return combined;
    return combined.filter((item) =>
      item.manifest.title.toLowerCase().includes(q)
    );
  }, [tasks, preferences, searchQuery]);

  const enabledCount = useMemo(
    () => preferences.filter((p) => p.enabled).length,
    [preferences]
  );

  const openTutorialConfig = () => {
    setDraftConfig(tutorialConfig);
    setIsDirty(false);
    setShowUnsavedPrompt(false);
    setConfigNotice(null);
    setEditingTaskId("tutorial");
  };

  const requestCloseConfig = () => {
    if (isDirty) {
      setShowUnsavedPrompt(true);
      return;
    }
    setEditingTaskId(null);
  };

  const handleSaveConfig = () => {
    const err = onSaveTutorialConfig(draftConfig);
    if (err) {
      setConfigNotice(err);
      return;
    }
    setIsDirty(false);
    setShowUnsavedPrompt(false);
    setConfigNotice(
      activeRun && activeRun.taskId === "tutorial"
        ? `Đã lưu revision ${tutorialConfigRevision + 1} (áp dụng cho lượt chạy kế tiếp)`
        : `Đã lưu cấu hình Tân thủ (revision ${tutorialConfigRevision + 1})`
    );
  };

  // In-place Task Configuration View (Section 03.3 Wireframe & ATF-03-05, ATF-04-01..04-05)
  if (editingTaskId === "tutorial") {
    const currentSect = draftConfig.joinSect.sect ?? "Thiếu Lâm";
    const availablePaths = SECT_CATALOG[currentSect] ?? ["Tục Gia"];

    return (
      <div style={{ padding: "8px 10px", display: "flex", flexDirection: "column", gap: "8px" }}>
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            paddingBottom: "6px",
            borderBottom: "1px solid var(--atf-border)",
          }}
        >
          <button
            type="button"
            className="atf-btn-small"
            onClick={requestCloseConfig}
          >
            ‹ Danh sách
          </button>
          <strong>Cài đặt Tân thủ (rev.{tutorialConfigRevision})</strong>
          <button
            type="button"
            className="atf-btn-icon"
            title="Đóng cấu hình"
            onClick={requestCloseConfig}
          >
            ×
          </button>
        </div>

        <div style={{ fontSize: "12px", color: "var(--atf-text-muted)" }}>
          Mục tiêu: <strong>Dã Tẩu + Lv.{draftConfig.goalLevel}</strong> (chưa khảo sát đầy đủ ledger)
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: "7px", paddingLeft: "4px" }}>
          <label
            style={{ display: "flex", alignItems: "center", gap: "8px", opacity: 0.7 }}
            title="Chưa xác minh trên ledger thực tế (ATF-04-03)"
          >
            <input
              type="checkbox"
              className="atf-checkbox"
              checked={draftConfig.joinSect.enabled}
              disabled
            />
            <span>Tự gia nhập môn phái</span>
            <span className="atf-badge atf-badge-warn">Chưa xác minh</span>
          </label>

          <div style={{ display: "flex", alignItems: "center", gap: "10px", paddingLeft: "22px" }}>
            <label style={{ fontSize: "12px", display: "flex", alignItems: "center", gap: "4px" }}>
              Môn phái:
              <select
                className="atf-input-compact"
                value={currentSect}
                onChange={(e) => {
                  const nextSect = e.target.value;
                  const nextPaths = SECT_CATALOG[nextSect] ?? [];
                  setDraftConfig((prev) => ({
                    ...prev,
                    joinSect: {
                      ...prev.joinSect,
                      sect: nextSect,
                      path: nextPaths[0] ?? null,
                    },
                  }));
                  setIsDirty(true);
                }}
              >
                {Object.keys(SECT_CATALOG).map((sect) => (
                  <option key={sect} value={sect}>
                    {sect}
                  </option>
                ))}
              </select>
            </label>

            <label style={{ fontSize: "12px", display: "flex", alignItems: "center", gap: "4px" }}>
              Hệ:
              <select
                className="atf-input-compact"
                value={draftConfig.joinSect.path ?? availablePaths[0]}
                onChange={(e) => {
                  setDraftConfig((prev) => ({
                    ...prev,
                    joinSect: {
                      ...prev.joinSect,
                      sect: currentSect,
                      path: e.target.value,
                    },
                  }));
                  setIsDirty(true);
                }}
              >
                {availablePaths.map((p) => (
                  <option key={p} value={p}>
                    {p}
                  </option>
                ))}
              </select>
            </label>
          </div>

          <label
            style={{ display: "flex", alignItems: "center", gap: "8px", opacity: 0.7 }}
            title="Chưa xác minh hành vi trong game (ATF-04-03)"
          >
            <input
              type="checkbox"
              className="atf-checkbox"
              checked={draftConfig.skipFinalLetter}
              disabled
            />
            <span>Bỏ qua nhiệm vụ chuyển thư</span>
            <span className="atf-badge atf-badge-warn">Chưa xác minh</span>
          </label>

          <label
            style={{ display: "flex", alignItems: "center", gap: "8px", opacity: 0.65 }}
            title="Hành động chi tiêu tài nguyên bị vô hiệu hóa trong MVP (ATF-04-05)"
          >
            <input
              type="checkbox"
              className="atf-checkbox"
              checked={draftConfig.buyItemAtLocation}
              disabled
            />
            <span>Mua Thiếu Tử ở Minh Nguyệt–Võ Đang</span>
            <span className="atf-badge atf-badge-danger">Khóa chi tiêu MVP</span>
          </label>

          <label
            style={{ display: "flex", alignItems: "center", gap: "8px", opacity: 0.7 }}
            title="Chưa xác minh hành vi trong game (ATF-04-03)"
          >
            <input
              type="checkbox"
              className="atf-checkbox"
              checked={draftConfig.equipStarterGear}
              disabled
            />
            <span>Mặc trang bị tân thủ</span>
            <span className="atf-badge atf-badge-warn">Chưa xác minh</span>
          </label>

          <label
            style={{ display: "flex", alignItems: "center", gap: "8px", opacity: 0.7 }}
            title="Chưa xác minh hành vi trong game (ATF-04-03)"
          >
            <input
              type="checkbox"
              className="atf-checkbox"
              checked={draftConfig.claimLevel10Gift}
              disabled
            />
            <span>Nhận quà cấp 10</span>
            <span className="atf-badge atf-badge-warn">Chưa xác minh</span>
          </label>
        </div>

        {configNotice && (
          <div style={{ fontSize: "12px", color: "var(--atf-primary)" }}>
            {configNotice}
          </div>
        )}

        {showUnsavedPrompt && (
          <div
            style={{
              padding: "6px 8px",
              border: "1px solid var(--atf-warn)",
              borderRadius: "4px",
              display: "flex",
              alignItems: "center",
              justifyContent: "space-between",
              fontSize: "12px",
            }}
          >
            <span>Có thay đổi chưa lưu. Bạn muốn lưu hay hủy bỏ?</span>
            <div style={{ display: "flex", gap: "4px" }}>
              <button
                type="button"
                className="atf-btn-small atf-btn-primary"
                onClick={() => {
                  handleSaveConfig();
                  setEditingTaskId(null);
                }}
              >
                Lưu & Đóng
              </button>
              <button
                type="button"
                className="atf-btn-small"
                onClick={() => {
                  setIsDirty(false);
                  setShowUnsavedPrompt(false);
                  setEditingTaskId(null);
                }}
              >
                Bỏ thay đổi
              </button>
              <button
                type="button"
                className="atf-btn-small"
                onClick={() => setShowUnsavedPrompt(false)}
              >
                Ở lại
              </button>
            </div>
          </div>
        )}

        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            paddingTop: "6px",
            borderTop: "1px solid var(--atf-border)",
          }}
        >
          <span style={{ fontSize: "11px", color: "var(--atf-text-muted)" }}>
            Cấu hình chưa xác minh · Lưu không tự kích hoạt chạy
          </span>
          <div style={{ display: "flex", gap: "6px" }}>
            <button
              type="button"
              className="atf-btn-small"
              onClick={requestCloseConfig}
            >
              Hủy
            </button>
            <button
              type="button"
              className="atf-btn-small atf-btn-primary"
              onClick={handleSaveConfig}
            >
              Lưu
            </button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      {/* Search & Count Bar */}
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          height: "30px",
          padding: "0 8px",
          borderBottom: "1px solid var(--atf-border)",
          fontSize: "12px",
        }}
      >
        <input
          type="search"
          className="atf-input-compact"
          placeholder="Tìm nhiệm vụ..."
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          style={{ width: "180px" }}
        />
        <span>{enabledCount} đã chọn</span>
      </div>

      {/* Task List Table */}
      <div className="atf-table-scroll">
        <table className="atf-grid-table">
          <thead>
            <tr>
              <th style={{ width: "28px", textAlign: "center" }}>☐</th>
              <th>Nhiệm vụ</th>
              <th style={{ width: "130px" }}>Trạng thái</th>
              <th style={{ width: "86px" }} className="atf-num-center">
                Ưu tiên
              </th>
              <th style={{ width: "44px", textAlign: "center" }}>⚙</th>
            </tr>
          </thead>
          <tbody>
            {orderedRows.map(({ manifest, pref }) => {
              const isReleased = manifest.availability === "released";
              const isTaskRunning =
                activeRun && activeRun.taskId === manifest.id;
              const statusText = isTaskRunning
                ? (activeRun.isMock || activeRun.taskId.includes("mock")
                    ? "Đang chạy (Mock)"
                    : `${runStatusLabelVi(activeRun.status)}${
                        activeRun.branchId ? ` · ${activeRun.branchId}` : ""
                      }`)
                : isReleased
                ? "Chưa chạy"
                : manifest.sensitiveScope
                ? "Ngoài MVP (Nhạy cảm)"
                : "Chưa hỗ trợ";

              return (
                <tr
                  key={manifest.id}
                  style={{ height: "30px" }}
                  draggable={isReleased}
                  onDragStart={(e) => {
                    e.dataTransfer.setData("text/plain", manifest.id);
                    e.dataTransfer.effectAllowed = "move";
                    setDraggingTaskId(manifest.id);
                  }}
                  onDragEnd={() => {
                    setDraggingTaskId(null);
                    setDragOverTaskId(null);
                  }}
                  onDragOver={(e) => {
                    e.preventDefault();
                    e.dataTransfer.dropEffect = "move";
                    if (dragOverTaskId !== manifest.id) {
                      setDragOverTaskId(manifest.id);
                    }
                  }}
                  onDrop={(e) => {
                    e.preventDefault();
                    const sourceId =
                      e.dataTransfer.getData("text/plain") || draggingTaskId;
                    setDraggingTaskId(null);
                    setDragOverTaskId(null);
                    if (!sourceId || sourceId === manifest.id) return;
                    if (onReorderTasks) {
                      onReorderTasks(sourceId, manifest.id);
                    } else {
                      const sourceIdx = orderedRows.findIndex(
                        (r) => r.manifest.id === sourceId
                      );
                      const targetIdx = orderedRows.findIndex(
                        (r) => r.manifest.id === manifest.id
                      );
                      if (sourceIdx >= 0 && targetIdx >= 0) {
                        onMoveTaskOrder(
                          sourceId,
                          sourceIdx < targetIdx ? "down" : "up"
                        );
                      }
                    }
                  }}
                  className={`${
                    draggingTaskId === manifest.id ? "atf-row-dragging" : ""
                  } ${
                    dragOverTaskId === manifest.id &&
                    draggingTaskId !== manifest.id
                      ? "atf-row-drag-over"
                      : ""
                  }`}
                >
                  <td style={{ textAlign: "center" }}>
                    <input
                      type="checkbox"
                      className="atf-checkbox"
                      checked={pref.enabled}
                      disabled={!isReleased}
                      title={
                        isReleased
                          ? `Bật/Tắt tự động cho ${manifest.title}`
                          : `Chưa hỗ trợ trong MVP (${manifest.title})`
                      }
                      onChange={(e) =>
                        onToggleTaskEnabled(manifest.id, e.target.checked)
                      }
                    />
                  </td>
                  <td title={manifest.title}>
                    <span
                      style={{
                        opacity: isReleased ? 1 : 0.6,
                        fontWeight: isReleased ? 600 : 400,
                      }}
                    >
                      {manifest.title}
                    </span>
                  </td>
                  <td title={statusText}>
                    <span
                      className={`atf-badge ${
                        isTaskRunning && activeRun.status === "running"
                          ? "atf-badge-online"
                          : isTaskRunning && activeRun.status === "blocked"
                          ? "atf-badge-danger"
                          : "atf-badge-offline"
                      }`}
                    >
                      {statusText}
                    </span>
                  </td>
                  <td
                    className="atf-num-center"
                    style={{ cursor: isReleased ? "grab" : "default" }}
                    title={
                      isReleased
                        ? "Kéo thả để thay đổi mức ưu tiên nhiệm vụ"
                        : "Nhiệm vụ chưa phát hành"
                    }
                  >
                    <span className="atf-drag-handle">☰</span>
                    <span>{String(pref.priority).padStart(2, "0")}</span>
                  </td>
                  <td style={{ textAlign: "center" }}>
                    <button
                      type="button"
                      className="atf-btn-icon"
                      style={{ height: "20px", padding: "0 5px" }}
                      disabled={manifest.id !== "tutorial"}
                      title={
                        manifest.id === "tutorial"
                          ? "Mở cài đặt Tân thủ"
                          : "Nhiệm vụ chưa phát hành cấu hình"
                      }
                      onClick={openTutorialConfig}
                    >
                      ⚙
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
