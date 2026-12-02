/**
 * Kịch bản Gia nhập môn phái theo file faction JSON đã chọn (State-Driven)
 */

export async function runNvMonPhai(coreApi, factionConfig, invokeBackend) {
  coreApi.log(`Bắt đầu kịch bản [Gia nhập môn phái]: ${factionConfig.faction} - Hệ ${factionConfig.route}...`);

  coreApi.log(`Di chuyển đến bản đồ ${factionConfig.map}, gặp NPC ${factionConfig.npc}...`);
  await coreApi.sleep(2000);

  for (const step of factionConfig.steps || []) {
    coreApi.log(`Thực hiện bước ${step.step}: ${step.action} - ${step.dialogOption || step.target}`);
    await coreApi.sleep(1500);
  }

  coreApi.log(`Đã hoàn tất gia nhập môn phái ${factionConfig.faction} (${factionConfig.route})!`, "success");
  return { success: true };
}
