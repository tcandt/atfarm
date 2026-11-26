# Báo cáo khảo sát APK tĩnh và Thiết bị Galaxy S7 (Gate G0)

## 1. Khảo sát APK tĩnh (`vhtk2.v.1.0.32-release.apk`)
- **Đường dẫn cục bộ:** `vhtk2.v.1.0.32-release.apk` (đã thêm `*.apk` vào `.gitignore` theo `ATF-14-05`).
- **Kích thước:** `209,220,485` bytes.
- **SHA-256:** `056c3b4bfe37b475fd28f5d2ca3d0d95bc0fd68261fb3aaaa52e3366182d6d02`.
- **Chữ ký APK (`inspect_apk_signature`):**
  - Scheme `v1` và `v2` hiện diện, nhất quán (`self_consistent: true`, `strongest_scheme: "v2"`).
  - Certificate SHA-256: `339258df0e9aa706ecf1fcf42eaba184c298259a04f3c43f8d0d4dad1881b3ac`.
- **Manifest & Cấu trúc (`inspect_android_package` qua JADX Headless MCP v0.7.1 & `analyze_apk.py`):**
  - `packageName`: `com.blackhole.jx2mobile`
  - `versionName`: `1.0.32` (`versionCode`: `67`)
  - `minSdk`: `21`, `targetSdk`: `35`
  - Main Launcher Activity: `org.cocos2dx.cpp.AppActivity`
  - Native Libraries (`18` tệp trên `arm64-v8a`, `armeabi-v7a`, `x86`): `libMyGame.so`, `lib3cid-sdk.so`, `libcrashlytics*.so`
  - Classes: `5,325` DEX classes; Container entries: `1,914` tệp (`876` tệp trong `assets/`).

## 2. Khảo sát thực tế Galaxy S7 (`192.168.1.168:5555`)
- **ADB Server:** `Android Debug Bridge version 1.0.41` (`Version 37.0.0-14910828`).
- **Phân tách thiết bị (`ATF-07-02`, `ATF-08-02`):**
  - Trên máy trạm có cả `192.168.1.168:5555` và `emulator-5556`. Toàn bộ lệnh khảo sát chỉ gắn cờ `-s 192.168.1.168:5555`, tuyệt đối không tác động tới `emulator-5556`.
- **Thông số phần cứng S7:**
  - Model: `SM-G930F` (`samsung` / `herolte`)
  - Android Release: `10` (API Level `29`)
  - CPU ABIs: `arm64-v8a,armeabi-v7a,armeabi`
  - Màn hình: Physical `1440x2560` (`560` dpi), Override `540x960` (`240` dpi).
  - Ảnh chụp `screencap -p` thực tế: PNG RGBA `960x540` (Landscape, `1,182,914` bytes).
- **Trạng thái Game Foreground (chỉ quan sát read-only):**
  - Resumed Activity: `com.blackhole.jx2mobile/org.cocos2dx.cpp.AppActivity`
  - HUD quan sát được trên frame `960x540`: Level `1`, HP `100/100`, MP `15/15`, EXP `0(0.00%)/10`, Server `S9:Hàng Long(Mới)`, Map `Thành Đô (204/221)`, Quest Tracker `Nhiệm vụ hướng dẫn Tân Thủ - *Bái kiến Dã Tẩu`, hộp thoại `Hệ Thống` (`[Tủ áo Thiên Biến Tiếu]` - nút `Biết rồi!`), góc dưới trái hiển thị `v1.0.32`.
