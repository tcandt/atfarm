#!/usr/bin/env python3
import zipfile
import re
import base64

APK_PATH = r"research/vhtk2/pulled_apk/base.apk"

def inspect():
    with zipfile.ZipFile(APK_PATH, "r") as z:
        so = z.read("lib/arm64-v8a/libMyGame.so")
        
        paks = [
            'update_s.pak', 'maps_c.pak', 'update_c.pak', 'resource.pak',
            'image.pak', 'uimage.pak', 'spr.pak', 'font.pak', 'settings.pak', 'data.zip'
        ]
        print("=== Checking PAK names in libMyGame.so ===")
        for p in paks:
            found = p.encode('utf-8') in so
            print(f"  {p}: {'FOUND' if found else 'NOT in libMyGame.so'}")
            
        print("\n=== Checking context around android-version.json ===")
        for match in re.finditer(rb'android-version\.json', so):
            start = max(0, match.start() - 100)
            end = min(len(so), match.end() + 100)
            print("  Context:", so[start:end])
            
        print("\n=== Checking context around download_url ===")
        for match in re.finditer(rb'download_url', so):
            start = max(0, match.start() - 50)
            end = min(len(so), match.end() + 80)
            print("  Context:", so[start:end])

        # Analyze download_url string: 'KhgVMxgQR0AoCV0XFzIFBApuR14JR1xFWXBD'
        raw_b64 = "KhgVMxgQR0AoCV0XFzIFBApuR14JR1xFWXBD"
        decoded = base64.b64decode(raw_b64)
        print(f"\nDecoded bytes of download_url ({len(decoded)} bytes): {decoded.hex()}")
        
        # Look for single-byte XOR key that produces 'http'
        # 'http' in hex: 68 74 74 70
        # decoded starts with: 2a 18 15 33
        # 0x2a ^ 0x68 = 0x42 ('B')
        # 0x18 ^ 0x74 = 0x6c ('l')
        # 0x15 ^ 0x74 = 0x61 ('a')
        # 0x33 ^ 0x70 = 0x43 ('C')
        # "BlaC"? wait, could the key be "BlackHole" or "blackhole"?!
        key_candidates = [b"blackhole", b"BlackHole", b"BLACKHOLE", b"com.blackhole.jx2mobile", b"3cgame", b"tech3c"]
        print("\nTesting XOR keys on download_url:")
        for key in key_candidates:
            res = bytes([b ^ key[i % len(key)] for i, b in enumerate(decoded)])
            print(f"  Key '{key.decode()}': {res}")
            
        # Try brute force single-byte XOR
        for k in range(256):
            res = bytes([b ^ k for b in decoded])
            if b"http" in res.lower() or b"dl." in res.lower():
                print(f"  Single byte 0x{k:02x}: {res}")

if __name__ == "__main__":
    inspect()
