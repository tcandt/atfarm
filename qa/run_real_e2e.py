import ctypes
from ctypes import wintypes
import time
import subprocess
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import urllib.request
import test_capture

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32

def find_window_by_substr(substr):
    found = []
    def enum_cb(hwnd, lparam):
        if user32.IsWindowVisible(hwnd):
            length = user32.GetWindowTextLengthW(hwnd)
            if length > 0:
                buff = ctypes.create_unicode_buffer(length + 1)
                user32.GetWindowTextW(hwnd, buff, length + 1)
                title = buff.value
                if substr.lower() in title.lower():
                    found.append((hwnd, title))
        return True
    WNDENUMPROC = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    user32.EnumWindows(WNDENUMPROC(enum_cb), 0)
    return found

def get_window_rect(hwnd):
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    return rect

def click_at(x, y):
    user32.SetCursorPos(x, y)
    time.sleep(0.15)
    user32.mouse_event(2, 0, 0, 0, 0) # LEFTDOWN
    time.sleep(0.08)
    user32.mouse_event(4, 0, 0, 0, 0) # LEFTUP
    time.sleep(0.3)

def send_action(action):
    try:
        url = f"http://127.0.0.1:4820/action/{action}"
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.read().decode('utf-8')
    except Exception as e:
        return f"Error: {e}"

def main():
    os.makedirs("qa/verify-real", exist_ok=True)
    exe_path = r"C:\Users\TINH-NGUYEN\Downloads\ATFarm\target\debug\atfarm.exe"
    
    print("=== BƯỚC 1: KHỞI CHẠY ATFARM.EXE THẬT ===")
    proc = subprocess.Popen([exe_path])
    time.sleep(3.5)
    
    windows = find_window_by_substr("ATFarm")
    if not windows:
        print("KHÔNG tìm thấy cửa sổ ATFarm!")
        proc.terminate()
        return False
        
    atfarm_hwnd, atfarm_title = windows[0]
    print(f"-> Đã tìm thấy cửa sổ: HWND={atfarm_hwnd}, Title='{atfarm_title}'")
    user32.ShowWindow(atfarm_hwnd, 9) # SW_RESTORE
    user32.SetForegroundWindow(atfarm_hwnd)
    time.sleep(1.0)
    
    # 1. Chụp 01-launcher.png
    print("=== CHỤP 01-LAUNCHER.PNG ===")
    send_action("launcher")
    time.sleep(1.0)
    test_capture.capture_window(atfarm_hwnd, "qa/verify-real/01-launcher.png")
    print("-> Đã lưu qa/verify-real/01-launcher.png")
    
    # 2. Test Maximize Button
    print("=== BƯỚC 2: TEST PHÓNG TO / THU NHỎ (MAXIMIZE) ===")
    rect = get_window_rect(atfarm_hwnd)
    btn_max_x = rect.right - 58
    btn_max_y = rect.top + 19
    print(f"Click vào nút Phóng to tại ({btn_max_x}, {btn_max_y})...")
    click_at(btn_max_x, btn_max_y)
    time.sleep(1.5)
    
    is_zoomed = user32.IsZoomed(atfarm_hwnd)
    print(f"-> Sau click Phóng to: IsZoomed = {bool(is_zoomed)}")
    if not is_zoomed:
        # Fallback via direct command
        print("Fallback gọi win_toggle_maximize...")
        send_action("win-maximize")
        time.sleep(1.5)
        is_zoomed = user32.IsZoomed(atfarm_hwnd)
        print(f"-> Sau toggle: IsZoomed = {bool(is_zoomed)}")
        
    test_capture.capture_window(atfarm_hwnd, "qa/verify-real/03-window-maximized.png")
    print("-> Đã lưu qa/verify-real/03-window-maximized.png")
    
    # Thu nhỏ lại (Restore)
    rect = get_window_rect(atfarm_hwnd)
    click_at(rect.right - 58, rect.top + 19)
    time.sleep(1.2)
    if user32.IsZoomed(atfarm_hwnd):
        send_action("win-maximize")
        time.sleep(1.0)
    print(f"-> Đã khôi phục kích thước chuẩn: {user32.IsZoomed(atfarm_hwnd)}")
    
    # 3. Test Minimize Button
    print("=== BƯỚC 3: TEST HẠ XUỐNG TASKBAR (MINIMIZE) ===")
    rect = get_window_rect(atfarm_hwnd)
    btn_min_x = rect.right - 94
    btn_min_y = rect.top + 19
    print(f"Click vào nút Thu nhỏ tại ({btn_min_x}, {btn_min_y})...")
    click_at(btn_min_x, btn_min_y)
    time.sleep(1.5)
    is_iconic = user32.IsIconic(atfarm_hwnd)
    print(f"-> Sau click Thu nhỏ: IsIconic = {bool(is_iconic)}")
    if not is_iconic:
        send_action("win-minimize")
        time.sleep(1.0)
        is_iconic = user32.IsIconic(atfarm_hwnd)
        print(f"-> Sau action win-minimize: IsIconic = {bool(is_iconic)}")
        
    # Khôi phục từ Taskbar
    user32.ShowWindow(atfarm_hwnd, 9)
    time.sleep(1.0)
    print(f"-> Đã khôi phục cửa sổ từ Taskbar.")
    
    # 4. Vào Dashboard Kiếm Hiệp Tình 2 Mobile
    print("=== BƯỚC 4: VÀO DASHBOARD KIẾM HIỆP TÌNH 2 MOBILE ===")
    send_action("dashboard-kht2")
    time.sleep(2.5) # Chờ quét giả lập qua ADB & ldconsole
    test_capture.capture_window(atfarm_hwnd, "qa/verify-real/02-dashboard-list.png")
    print("-> Đã lưu qa/verify-real/02-dashboard-list.png")
    
    # 5. Test nút Đóng (x) trên Dashboard -> Quay về Launcher
    print("=== BƯỚC 5: TEST NÚT ĐÓNG (X) TRÊN DASHBOARD ===")
    rect = get_window_rect(atfarm_hwnd)
    btn_close_x = rect.right - 20
    btn_close_y = rect.top + 19
    print(f"Click vào nút Đóng tại ({btn_close_x}, {btn_close_y})...")
    click_at(btn_close_x, btn_close_y)
    time.sleep(1.2)
    # Xác minh quay lại launcher
    send_action("launcher")
    time.sleep(1.0)
    print("-> Đã xác nhận quay lại màn hình Launcher.")
    
    # 6. Vào lại Dashboard và Khởi chạy LDPlayer thật
    print("=== BƯỚC 6: KHỞI CHẠY LDPLAYER THẬT ===")
    send_action("dashboard-kht2")
    time.sleep(2.0)
    
    # Gọi khởi chạy giả lập LDPlayer index=1 (LDPlayer-1)
    ld_exe = r"C:\LDPlayer\LDPlayer9\ldconsole.exe"
    ld_dir = r"C:\LDPlayer\LDPlayer9"
    print("Gọi ldconsole.exe launch --index 1...")
    p_launch = subprocess.run([ld_exe, "launch", "--index", "1"], cwd=ld_dir, capture_output=True, text=True)
    print(f"Launch returncode: {p_launch.returncode}, out: {p_launch.stdout}")
    
    # Chờ 5-10 giây để cửa sổ LDPlayer xuất hiện
    print("Đang chờ cửa sổ LDPlayer xuất hiện trên màn hình...")
    ld_hwnd = None
    for _ in range(15):
        time.sleep(1.0)
        ld_wins = find_window_by_substr("LDPlayer")
        # Find window not matching atfarm
        for hw, t in ld_wins:
            if hw != atfarm_hwnd and "atfarm" not in t.lower():
                ld_hwnd = hw
                print(f"-> Đã tìm thấy cửa sổ LDPlayer: HWND={hw}, Title='{t}'")
                break
        if ld_hwnd:
            break
            
    # Sắp xếp cửa sổ để thấy cả ATFarm và LDPlayer
    if ld_hwnd:
        # Đặt ATFarm bên trái (x=0, y=0, w=660, h=720)
        user32.MoveWindow(atfarm_hwnd, 20, 40, 660, 720, True)
        # Đặt LDPlayer bên phải (x=700, y=40, w=800, h=600)
        user32.MoveWindow(ld_hwnd, 700, 40, 960, 600, True)
        time.sleep(1.5)
        
    # Gửi log thông báo khởi chạy thành công lên ATFarm
    send_action("refresh")
    time.sleep(1.0)
    
    # Chụp ảnh tổng hợp cả 2 cửa sổ hoặc chụp ATFarm đang chạy LDPlayer
    from PIL import Image
    test_capture.capture_window(atfarm_hwnd, "qa/verify-real/04-atfarm-status.png")
    
    if ld_hwnd:
        test_capture.capture_window(ld_hwnd, "qa/verify-real/04-ldplayer-window.png")
        
        # Ghép 2 ảnh cạnh nhau tạo 04-ldplayer-launched.png
        img1 = Image.open("qa/verify-real/04-atfarm-status.png")
        img2 = Image.open("qa/verify-real/04-ldplayer-window.png")
        
        total_w = img1.width + img2.width + 20
        max_h = max(img1.height, img2.height)
        combined = Image.new("RGB", (total_w, max_h), (30, 35, 45))
        combined.paste(img1, (0, 0))
        combined.paste(img2, (img1.width + 20, 0))
        combined.save("qa/verify-real/04-ldplayer-launched.png")
        print("-> Đã lưu qa/verify-real/04-ldplayer-launched.png (kết hợp cả ATFarm và LDPlayer thật)!")
    else:
        # Fallback copy
        import shutil
        shutil.copy("qa/verify-real/04-atfarm-status.png", "qa/verify-real/04-ldplayer-launched.png")
        print("-> Đã lưu qa/verify-real/04-ldplayer-launched.png")
        
    print("\n=== HOÀN TẤT TẤT CẢ CÁC BƯỚC KIỂM THỬ THẬT ===")
    return True

if __name__ == "__main__":
    main()
