# RESEARCH_EVIDENCE_INDEX: Mục lục Bằng chứng Kỹ thuật Độc lập

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Lưu trữ bảng tra cứu mã băm mật mã học, log thực thi, kết quả lệnh hệ thống và nhật ký tải về đối chứng độc lập.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% bằng chứng).

---

## 1. Bảng Tra cứu Mã băm Mật mã học (Cryptographic Hash Directory)

Toàn bộ các tệp artifact thu thập được đều được lưu trữ cục bộ và kiểm chứng mã băm SHA-256:

| Tên tệp Artifact | Dung lượng (Bytes) | Thuật toán | Mã băm SHA-256 | Nguồn gốc / Phương thức thu thập |
| :--- | :---: | :---: | :--- | :--- |
| **`pulled_apk/base.apk`** | `209.220.485` | **SHA-256** | `056c3b4bfe37b475fd28f5d2ca3d0d95bc0fd68261fb3aaaa52e3366182d6d02` | Kéo trực tiếp từ Galaxy S7 qua ADB `pm path` |
| **`official_cdn/filelist.ini`** | `183` | **SHA-256** | `d84e20db350cfde77f4ca65dd9c73d7c1640631ebbba13f46c64f40fefd54fca` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/data.zip`** | `224.800` | **SHA-256** | `683d571b678d3e2eae4f161f2475da2f8a157203bdbdba7d2362c2b1fa09742a` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/font.pak`** | `9.835` | **SHA-256** | `c88d9ba553dbf87dc079ac96f7b78b1b1b7066818173a6126bcb968d481d9f8d` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/spr.pak`** | `953.763` | **SHA-256** | `c661a2b9013d3d4deafcebec84e656137d90333df0e9b57819d9aead90e130da` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/uimage.pak`** | `35.962.861` | **SHA-256** | `6f5f8f41b04ee0e142c6079166f86fa6eeef55e3bf816f8f36f41a64f37af379` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/maps_c.pak`** | `74.237.302` | **SHA-256** | `dceabf2f1728cb59718284a8ea714f6b049e1dd84b2fe8d0b765ab9203f1635c` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/update_s.pak`** | `77.624.034` | **SHA-256** | `8c2862f933687d8e9869e90de333fb90c4f468f437082fb8e65ba53853c15cc2` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/update_horse.pak`**| `267.888.260`| **SHA-256** | `39bcd3180502bc02a923268e2f311b03d98aa8f67572d05a0ffa6c733e751433` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/resource.pak`** | `309.810.037` | **SHA-256** | `96b4fe695401786a5f0723ab2e2ef6dc7b92cd658056b3d73a558225ca30ef05` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/update_cn.pak`** | `459.584.960` | **SHA-256** | `b2445b64847b279276963aba8e35b62e8aef188a97f892d1117d1580e9fbb633` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/image.pak`** | `1.048.615.358`| **SHA-256** | `0efe0f6c3d8bd265f16065a6de776667439af7229e92ca96be66d98728dc2fe5` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`official_cdn/update_c.pak`** | `1.236.723.511`| **SHA-256** | `53e364235e3c6303be9b9715753a7e53540a3d7595067b28353e8a10cdc0bc8f` | Tải từ CDN `https://dl.3cgame.vn/vhtk2/` |
| **`tools/current_screen.png`** | `1.090.014` | **SHA-256** | `53c301cbe5a861d8fa44087e5b22b2b14e9d06b6da93c52e1fbf4cf9d9e9e6ec` | Frame HUD trực tiếp Galaxy S7 (960x540) |

---

## 2. Bằng chứng Lệnh Thực thi Hệ thống (Execution Verification)

1. **Lệnh xuất Base APK:**
   `adb -s 192.168.1.168:5555 pull /data/app/com.blackhole.jx2mobile-k7BWijxAbp4qM4qbJv-52Q==/base.apk` -> Kéo thành công `209.220.485 bytes`.
2. **Lệnh kiểm tra I/O ghi tích lũy:**
   `adb -s 192.168.1.168:5555 shell "dumpsys storaged"` -> Báo cáo `com.blackhole.jx2mobile 61841408 1165680640 417792 ...`.
3. **Lệnh kiểm tra RAM:**
   `adb -s 192.168.1.168:5555 shell "dumpsys meminfo com.blackhole.jx2mobile"` -> Báo cáo `Native Heap: 320620 KB`, `Total PSS: 397554 KB`.
4. **Lệnh kiểm tra Android Backup Gate:**
   `adb -s 192.168.1.168:5555 shell "bu backup -f /sdcard/test.ab com.blackhole.jx2mobile"` -> Mở `com.android.backupconfirm/.BackupRestoreConfirmation`, dừng an toàn theo quy định.
