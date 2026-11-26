# Research Limitations & Provenance Report (Gate G0)

## 1. Provenance
- **Artifact:** `vhtk2.v.1.0.32-release.apk`
- **Size:** `209,220,485` bytes
- **SHA-256:** `056c3b4bfe37b475fd28f5d2ca3d0d95bc0fd68261fb3aaaa52e3366182d6d02`
- **Tools used:**
  - `rea-agents` v6.10.1 (`inspect_apk_signature`, `open_binary`, `inspect_artifact`, `inspect_android_package`)
  - `jadx-headless-mcp` v0.7.1 (`SHA-256: 6e5eacf500b64292bfb73c49797c1958f6ee44646e43e868039ae7feb573ff75`)
  - `android-apk-pentester` (`scripts/analyze_apk.py`, static-only lane)

## 2. Verified Static Facts
1. **Package Name:** `com.blackhole.jx2mobile`
2. **Version:** `versionName="1.0.32"`, `versionCode="67"`, `minSdk=21`, `targetSdk=35`
3. **Main Activity:** `org.cocos2dx.cpp.AppActivity` (`MAIN` / `LAUNCHER`)
4. **Native ABIs:** `arm64-v8a`, `armeabi-v7a`, `x86` (contains `libMyGame.so`, `lib3cid-sdk.so`, and Firebase Crashlytics NDK libraries).
5. **UI Rendering Architecture:** Because the game runs inside a Cocos2d-x C++ activity (`org.cocos2dx.cpp.AppActivity` + `libMyGame.so`) with custom bitmap/TTF fonts (`assets/font/MainFont.fnt`, `OpenSans-Bold.fnt`), standard Android UIAutomator view hierarchy does not expose internal HUD widgets (Level, Gold, HP, Quest Tracker). Screen capture (`adb exec-out screencap -p`) + cropped OCR/Vision is required for runtime observation.

## 3. Strict Boundaries & Limitations
1. **Static analysis does not observe runtime state:** Static APK inspection cannot read live character Level, Gold, HP, EXP, or quest progress. All runtime fields must default to `Unknown` (`—`) until verified from a fresh current-generation frame.
2. **Out-of-scope offensive recommendations rejected (ATF-15-01):** Generic suggestions emitted by `analyze_apk.py` regarding `frida-hooker` or `license_bypass` are **explicitly rejected** per Section 00, Section 01.3, and `ATF-15-01`. ATFarm strictly uses the authorized read-only static inventory lane and UI screen observation lane.
3. **CAPTCHA / Anti-bot Gate:** `assets/captcha.html` is present in the APK container. Per safety guidelines and Section 08, ATFarm **never** attempts to solve or bypass any CAPTCHA or verification challenge; if encountered, the task runner transitions immediately to `Blocked` and awaits manual operator intervention.
4. **Game Assets Isolation (`ATF-14-05`):** No extracted `.png`, `.mp3`, `.ogg`, `.so`, `.dex`, or `.apk` files are included in the ATFarm build or Git repository.
