/**
 * Kịch bản Đăng nhập -> Chọn Server -> Chọn Nhân vật (State-Driven)
 */

export async function runAuthFlow(coreApi, accountConfig, dataFlow, invokeBackend) {
  coreApi.log("Bắt đầu kịch bản [Đăng nhập & Chọn nhân vật]...");

  // Bước 1: Khởi chạy / Đảm bảo app foreground
  await coreApi.ensureAppForeground(invokeBackend);
  await coreApi.sleep(2500);

  // Bước 2: Chọn server
  const serverStep = dataFlow.steps.find((s) => s.name === "select_server");
  if (serverStep) {
    coreApi.log(`Xác nhận máy chủ mục tiêu: ${accountConfig.serverName || "Mặc định"}...`);
    await coreApi.tap(serverStep.confirmButtonCoords.x, serverStep.confirmButtonCoords.y, invokeBackend);
    await coreApi.sleep(2000);
  }

  // Bước 3: Đăng nhập tài khoản
  const loginStep = dataFlow.steps.find((s) => s.name === "login_dialog");
  if (loginStep) {
    coreApi.log(`Đăng nhập tài khoản ${accountConfig.username || "tcandt123"}...`);
    await coreApi.tap(loginStep.loginButtonCoords.x, loginStep.loginButtonCoords.y, invokeBackend);
    await coreApi.sleep(2500);
  }

  // Bước 4: Chọn nhân vật & Vào game
  const charStep = dataFlow.steps.find((s) => s.name === "select_character");
  if (charStep) {
    coreApi.log(`Chọn nhân vật: ${accountConfig.characterName || "Slot 1"}...`);
    await coreApi.tap(charStep.startButtonCoords.x, charStep.startButtonCoords.y, invokeBackend);
    await coreApi.sleep(3000);
  }

  coreApi.log("Hoàn tất quy trình [Đăng nhập & Chọn nhân vật].", "success");
  return { success: true };
}
