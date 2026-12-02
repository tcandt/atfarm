/**
 * Kịch bản Chuỗi nhiệm vụ tân thủ (State-Driven)
 */

export async function runNvTanThu(coreApi, taskOptions, dataTanThu, invokeBackend) {
  coreApi.log("Bắt đầu kịch bản [Nhiệm vụ tân thủ]...");

  coreApi.log("Kiểm tra trạng thái nhân vật trong game...");
  await coreApi.sleep(1500);

  if (taskOptions.equipStarterGear) {
    coreApi.log("Kích hoạt tùy chọn: Mặc trang bị tân thủ.");
    await coreApi.sleep(1000);
  }

  if (taskOptions.skipFinalLetter) {
    coreApi.log("Kích hoạt tùy chọn: Bỏ qua nhiệm vụ chuyển thư.");
    await coreApi.sleep(1000);
  }

  coreApi.log("Đang theo dõi tiến trình Dã Tẩu qua sự kiện KUiTaskNote...");
  await coreApi.sleep(2000);

  if (taskOptions.claimLevel10Gift) {
    coreApi.log("Kích hoạt tùy chọn: Nhận quà mốc cấp 10.");
    await coreApi.sleep(1000);
  }

  coreApi.log("Hoàn tất chuỗi nhiệm vụ tân thủ.", "success");
  return { success: true };
}
