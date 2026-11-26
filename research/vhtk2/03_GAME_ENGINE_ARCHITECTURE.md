# 03 — Game Engine Architecture: Cocos2d-x & Native Runtime

> **Dự án:** ATFarm — Blueprint v1.1  
> **Mục tiêu:** Giải mã kiến trúc công cụ trò chơi (Game Engine), cấu trúc nhị phân native, lớp cầu nối JNI, và luồng khởi tạo của Võ Hiệp Truyền Kỳ II Mobile.  
> **Phân loại kết quả:** `[VERIFIED]` (Xác thực 100% qua trích xuất nhị phân và phân tích chuỗi).

---

## 1. Tổng quan kiến trúc đa tầng (Multi-tier Architecture)

Ứng dụng game Võ Hiệp Truyền Kỳ II Mobile được xây dựng theo mô hình lai (Hybrid Native/Game Engine):

```
+--------------------------------------------------------------------------+
|                       Android OS (API 29, Android 10)                    |
+--------------------------------------------------------------------------+
                                    |
                                    v
+--------------------------------------------------------------------------+
| [Tầng Java / Android Framework]                                          |
| - org.cocos2dx.cpp.AppActivity (Main & Launcher Activity)                |
| - org.cocos2dx.lib.Cocos2dxActivity (Lifecycle & SurfaceView Host)       |
| - org.cocos2dx.lib.Cocos2dxGLSurfaceView (Dedicated OpenGL ES Surface)   |
| - org.cocos2dx.cpp.Tech3CHelper & vn.tech3c.sdk.auth.* (SDK Xác thực)   |
+--------------------------------------------------------------------------+
                                    |
                        JNI (Java Native Interface)
                                    v
+--------------------------------------------------------------------------+
| [Tầng Native C++ Engine] (libMyGame.so - 27.75 MB arm64-v8a)             |
| - Cocos2d-x Engine Version: cocos2d-x-3.17.2                             |
| - Kingsoft Sword Heroes Core Engine (KCharacter, KInventory, KUiMiniMap)  |
| - Network Core: KG_SocketStream, KG_AsyncSocketStream (Binary TCP)       |
| - Package Manager: PAK Decryption & Archive VFS (\data\*.pak)            |
+--------------------------------------------------------------------------+
                                    |
                                    v
+--------------------------------------------------------------------------+
| [Tầng Dữ liệu Tài nguyên Runtime] (/data/user/0/com.blackhole.jx2mobile/) |
| - maps_c.pak (Dữ liệu bản đồ & địa hình)                                 |
| - settings.pak (Bảng cấu hình nhiệm vụ, vật phẩm, kỹ năng)               |
| - spr.pak, image.pak, uimage.pak (Sprite đồ họa & hoạt ảnh 2.5D)          |
+--------------------------------------------------------------------------+
```

---

## 2. Giải mã Tầng Java & JNI Bridge

### 2.1 Thành phần Activity & Manifest
- **Launcher Component:** `org.cocos2dx.cpp.AppActivity`
- **Lớp cha:** `org.cocos2dx.lib.Cocos2dxActivity`
- **Màn hình đồ họa:** `Cocos2dxGLSurfaceView`
  - Đây là bề mặt vẽ OpenGL ES chuyên dụng.
  - **Hệ quả kỹ thuật quan trọng:** Mọi đối tượng giao diện (nút bấm, thanh máu, chữ nhiệm vụ, icon vật phẩm) được vẽ trực tiếp bằng các lệnh đồ họa OpenGL vào Framebuffer, **hoàn toàn không tạo các View node Android chuẩn (như `android.widget.TextView`, `android.widget.Button`)**.
  - Do đó, công cụ **Android Accessibility (UIAutomator) chỉ nhìn thấy một Node duy nhất** bao phủ toàn màn hình (`android.view.View`), không thể bóc tách nội dung chi tiết.

### 2.2 Thành phần SDK Tech3C (Authentication & Identity)
Trong `classes.dex` và `lib/arm64-v8a/lib3cid-sdk.so`, phát hiện hệ thống xác thực của Tech3C:
- `vn.tech3c.sdk.auth.Tech3CIdAuthentication`
- `vn.tech3c.sdk.auth.controller.Tech3CIdController`
- `vn.tech3c.sdk.auth.config.Tech3CIdConfig`
- `org.cocos2dx.cpp.Tech3CHelper`

---

## 3. Giải mã Tầng Native Engine (`libMyGame.so`)

### 3.1 Nhận diện phiên bản Game Engine
Trích xuất chuỗi từ tệp `lib/arm64-v8a/libMyGame.so`:
- **Engine Core:** `cocos2d-x-3.17.2` (Phát hành chính thức của Cocos2d-x C++).
- **Kiến trúc mã nguồn gốc:** Dòng mã nguồn Kingsoft Sword Heroes (Kiếm Hiệp Tình Duyên / Võ Lâm Truyền Kỳ 2 PC chuyển thể sang Mobile).

### 3.2 Hệ thống ký hiệu C++ cốt lõi (Core Engine Classes)
Phân tích bảng ký hiệu và hàm nội tại phát hiện 111 tiền tố `K...` đặc trưng của Kingsoft Engine:

1. **Quản lý Nhân vật & Thuộc tính:**
   - `KCharacterConfig`: Cấu hình nhân vật.
   - `KItemAttribute`: Thuộc tính chỉ số trang bị/nhân vật.
   - `KSkillManager`: Quản lý cây kỹ năng môn phái.
   - `KLifeSkillList`: Kỹ năng sống.
   - `KPlayerAchievement`: Danh hiệu & thành tựu.
2. **Quản lý Túi đồ & Vật phẩm:**
   - `KItemList`: Danh sách vật phẩm trong túi.
   - `KItemAtrribute`: Thuộc tính cụ thể của item.
   - `KUiParadeItem`: Hiển thị vật phẩm trên giao diện UI.
3. **Quản lý Thế giới & Bản đồ:**
   - `KSubWorldSet`: Quản lý tập hợp thế giới con (Sub-world / Scene maps).
   - `KUiMiniMap`: Hệ thống bản đồ nhỏ và điều hướng tọa độ.
4. **Quản lý Giao diện người dùng:**
   - `KDawnUiShell`: Khung giao diện UI người dùng.
5. **Giao thức Mạng & Socket:**
   - `KG_SocketStream`: Lớp truyền phát dữ liệu socket TCP đồng bộ.
   - `KG_AsyncSocketStream`: Lớp socket bất đồng bộ xử lý luồng gói tin trò chơi.

---

## 4. Hệ thống nạp tài nguyên (Virtual File System & PAK Packaging)

Trong tệp `assets/ui/filelist (1).ini` bên trong APK, cơ chế đóng gói tài nguyên được định nghĩa rõ:
```ini
[Package]
Path=\data
PakCount=10
0=update_s.pak
1=maps_c.pak
2=update_c.pak
3=resource.pak
4=image.pak
5=uimage.pak
6=spr.pak
7=font.pak
8=settings.pak
9=data.zip
```

### Ý nghĩa kiến trúc:
1. Trò chơi sử dụng kiến trúc lưu trữ gói nén ảo hóa (`.pak`), tương tự bản client PC của Kingsoft.
2. Dữ liệu bản đồ (`maps_c.pak`) và cấu hình kịch bản (`settings.pak`) được quản lý riêng biệt với file cài đặt APK.
3. Khi khởi chạy, Game Engine sẽ tìm kiếm các tệp PAK này trong thư mục dữ liệu cục bộ (`/data/user/0/com.blackhole.jx2mobile/files/data/`).
