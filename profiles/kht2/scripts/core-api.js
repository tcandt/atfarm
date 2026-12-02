/**
 * Core API dùng chung cho Runner Kiếm Hiệp Tình 2 Mobile
 * Định hướng State-Driven: Tương tác qua State & ADB Input, không OCR/OpenCV
 */

export class CoreApi {
  constructor(emulatorSerial, appConfig, logger) {
    this.serial = emulatorSerial;
    this.appConfig = appConfig;
    this.logger = logger || console.log;
  }

  log(msg, level = "info") {
    const timestamp = new Date().toTimeString().split(" ")[0];
    this.logger(`[${timestamp}] [${this.serial}] ${msg}`, level);
  }

  async sleep(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  async ensureAppForeground(invokeBackend) {
    this.log(`Kiểm tra trạng thái foreground của ${this.appConfig.package}...`);
    const res = await invokeBackend("adb_ensure_app", {
      serial: this.serial,
      package: this.appConfig.package,
      activity: this.appConfig.mainActivity,
    });
    this.log(`Ứng dụng đã chạy ở foreground (PID: ${res.pid || "Active"}).`);
    return res;
  }

  async tap(x, y, invokeBackend) {
    this.log(`Tap tọa độ (${x}, ${y})...`);
    return await invokeBackend("adb_tap", {
      serial: this.serial,
      x: Math.round(x),
      y: Math.round(y),
    });
  }

  async inputKey(keyCode, invokeBackend) {
    return await invokeBackend("adb_key", {
      serial: this.serial,
      keyCode,
    });
  }
}
