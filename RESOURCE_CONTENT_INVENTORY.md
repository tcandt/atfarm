# Game Resource Content Inventory & Accessibility Audit

**Audit Timestamp:** 2026-11-26T11:50:01.320113
**Scope:** All CDN packages (12 files) + Base APK assets
**Total Accessible Entries:** 879
**Total Blocked PAK Entries:** 132,829
**Total Identifiable Resource Entries:** 133,708
**Plaintext Audit Coverage:** 0.66%

---

## 1. Accessible Static Resources (Verified)

### A. `data.zip` Contents
| File Name | File Size | Compress Size | CRC32 | Status | Content Description |
| :--- | :---: | :---: | :---: | :---: | :--- |
| `package.ini` | 174 B | 111 B | `0x28d32e8e` | `ACCESSIBLE_READABLE` | Package & PAK load configuration |
| `bad_phrases.txt` | 630,632 B | 223,723 B | `0x05ce30a4` | `ACCESSIBLE_READABLE` | Chat word filter database |
| `config.ini` | 682 B | 428 B | `0x93e6786c` | `ACCESSIBLE_READABLE` | Client engine & server port config |

### B. Key Base APK Assets
| Path | File Size | CRC32 | Status | Purpose |
| :--- | :---: | :---: | :---: | :--- |
| `lib/arm64-v8a/libMyGame.so` | 27,750,720 B | `0x1fa31a32` | `ACCESSIBLE_BINARY_ELF` | Core C++ game engine & protocol driver |
| `lib/armeabi-v7a/libMyGame.so` | 19,513,632 B | `0xe2ad1d77` | `ACCESSIBLE_BINARY_ELF` | Core C++ game engine & protocol driver |
| `lib/x86/libMyGame.so` | 27,162,928 B | `0xe5acd80e` | `ACCESSIBLE_BINARY_ELF` | Core C++ game engine & protocol driver |
| `assets/captcha.html` | 581 B | `0x73357590` | `ACCESSIBLE_READABLE` | reCAPTCHA v3 bot verification dialog |
| `assets/faction/00.png` | 8,533 B | `0x6efebd19` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/01.png` | 9,203 B | `0xf0548106` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/02.png` | 14,618 B | `0x4e140f3e` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/03.png` | 14,586 B | `0xad64f43c` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/04.png` | 15,138 B | `0xaf49836e` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/05.png` | 9,499 B | `0x1c5d5ef0` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/06.png` | 14,322 B | `0xcb5584ca` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/07.png` | 9,523 B | `0x98368ed2` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/08.png` | 15,522 B | `0xa53c78b0` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/09.png` | 15,453 B | `0x155e20f5` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/10.png` | 9,402 B | `0xa399e151` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/100.png` | 8,270 B | `0x90aedbc6` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/11.png` | 14,600 B | `0x4bbac2a0` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/12.png` | 15,038 B | `0xbd49a507` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/13.png` | 9,314 B | `0xe5747749` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/14.png` | 14,493 B | `0xa8795746` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/15.png` | 16,020 B | `0x0d685dda` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/16.png` | 9,717 B | `0x607ca694` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/17.png` | 15,008 B | `0x81039c90` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/18.png` | 15,020 B | `0xd0cb4cae` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/19.png` | 9,302 B | `0x7b172536` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/20.png` | 15,495 B | `0x4162b753` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/21.png` | 14,326 B | `0x1584cea9` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/22.png` | 8,778 B | `0x46b0b0f4` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/23.png` | 15,320 B | `0xc56f2557` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/24.png` | 9,226 B | `0x604f2f72` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/25.png` | 14,959 B | `0x985f70cc` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/26.png` | 14,226 B | `0xf4c76c22` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/27.png` | 14,745 B | `0x12c2d5f6` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/28.png` | 9,403 B | `0xac46a72f` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/29.png` | 14,037 B | `0x6147901f` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/30.png` | 15,087 B | `0xb512a219` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/31.png` | 15,666 B | `0x59e9ca2c` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/faction/32.png` | 15,874 B | `0xa1eb0e01` | `ACCESSIBLE_READABLE` | Môn phái UI asset graphics |
| `assets/font/FontName.fnt` | 23,677 B | `0xd4eece85` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/FontName.png` | 170,607 B | `0xf3140787` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/MainFont.fnt` | 23,027 B | `0xcd92f463` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/MainFont.png` | 75,078 B | `0x31da5b2f` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/MainFont.ttf` | 31,216 B | `0x6c11d936` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/OpenSans-Bold.fnt` | 20,783 B | `0x70050671` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/OpenSans-Bold.png` | 42,512 B | `0xbff9e571` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/font/OpenSansBold.ttf` | 129,784 B | `0xb6605178` | `ACCESSIBLE_READABLE` | HUD Bitmap font configuration |
| `assets/ui/filelist (1).ini` | 176 B | `0xb736c8eb` | `ACCESSIBLE_READABLE` | CDN resource package manifest |

---

## 2. Blocked / Protected PAK Archives

> [!IMPORTANT]
> **Fail-Closed Enforcement:**
> As established in the PAK Format Audit, all internal entries within the 10 PAK files are encoded using proprietary compression or encryption.
> In accordance with ATFarm non-intrusive research standards, these entries are strictly classified as **`BLOCKED`**.
> ATFarm does NOT fabricate internal game tables or bypass DRM.

| PAK Package | Size (Bytes) | Entry Count | Status | Access Barrier | Policy Classification |
| :--- | :---: | :---: | :---: | :--- | :---: |
| `font.pak` | 9,835 | 3 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `spr.pak` | 953,763 | 211 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `uimage.pak` | 35,962,861 | 3,257 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `maps_c.pak` | 74,237,302 | 60,518 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `update_s.pak` | 77,624,034 | 9,273 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `update_horse.pak` | 267,888,260 | 4,828 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `resource.pak` | 309,810,037 | 2,686 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `update_cn.pak` | 459,584,960 | 10,736 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `image.pak` | 1,048,615,358 | 27,245 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |
| `update_c.pak` | 1,236,723,511 | 14,072 | `BLOCKED` | Proprietary block compression / runtime keys | `BLOCKED` |

---

## 3. Knowledge Gap Remediation Strategy

Because internal PAK payloads are `BLOCKED` by design, ATFarm relies on a **Non-Intrusive Multi-Modal Architecture**:
1. **Runtime Screen HUD Observation (Primary for live state):** Character level, HP, Mana, EXP, and Gold are observed directly from the rendered UI.
2. **Static Config Correlation (Secondary):** Server ports, versions, and package structure from `data.zip` and `package.ini` provide network and version bounds.
3. **On-Demand OCR / Computer Vision:** Used selectively during state transitions (e.g., verifying shop transactions, dialogue confirmations) rather than running continuous heavy OCR on 100+ parallel instances.
