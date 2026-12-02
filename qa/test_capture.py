import ctypes
from ctypes import wintypes
import os
import sys

# Windows API
user32 = ctypes.windll.user32
try:
    user32.SetProcessDPIAware()
except Exception:
    pass
gdi32 = ctypes.windll.gdi32

PW_RENDERFULLCONTENT = 2

def capture_window(hwnd, output_path):
    rect = wintypes.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rect))
    w = rect.right - rect.left
    h = rect.bottom - rect.top
    if w <= 0 or h <= 0:
        print(f"Invalid window size: {w}x{h}")
        return False
    
    hwnd_dc = user32.GetWindowDC(hwnd)
    mem_dc = gdi32.CreateCompatibleDC(hwnd_dc)
    bmp = gdi32.CreateCompatibleBitmap(hwnd_dc, w, h)
    old_bmp = gdi32.SelectObject(mem_dc, bmp)
    
    res = user32.PrintWindow(hwnd, mem_dc, PW_RENDERFULLCONTENT)
    if not res:
        res = user32.PrintWindow(hwnd, mem_dc, 0)
        
    from PIL import Image
    import io
    
    # Read BMP bits
    bmpinfo = bytearray(40) # BITMAPINFOHEADER
    struct_pack = ctypes.c_uint32.from_buffer
    ctypes.c_uint32.from_buffer(bmpinfo, 0).value = 40
    ctypes.c_int32.from_buffer(bmpinfo, 4).value = w
    ctypes.c_int32.from_buffer(bmpinfo, 8).value = -h # top-down
    ctypes.c_uint16.from_buffer(bmpinfo, 12).value = 1
    ctypes.c_uint16.from_buffer(bmpinfo, 14).value = 32 # 32 bpp
    
    buf = bytearray(w * h * 4)
    gdi32.GetDIBits(mem_dc, bmp, 0, h, (ctypes.c_char * len(buf)).from_buffer(buf), (ctypes.c_char * len(bmpinfo)).from_buffer(bmpinfo), 0)
    
    img = Image.frombuffer("RGBA", (w, h), bytes(buf), "raw", "BGRA", 0, 1)
    img = img.convert("RGB")
    img.save(output_path, "PNG")
    
    gdi32.SelectObject(mem_dc, old_bmp)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem_dc)
    user32.ReleaseDC(hwnd, hwnd_dc)
    print(f"Captured {w}x{h} to {output_path}")
    return True

print("Capture helper ready.")
