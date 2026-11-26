#!/usr/bin/env python3
import zipfile
import re
from pathlib import Path

apk_path = Path(r"c:\Users\TINH-NGUYEN\Downloads\ATFarm\vhtk2.v.1.0.32-release.apk")
with zipfile.ZipFile(apk_path, "r") as z:
    so_data = z.read("lib/armeabi-v7a/libMyGame.so")
    print(f"libMyGame.so size: {len(so_data):,} bytes")
    
    # Search for URLs or HTTP endpoints
    urls = re.findall(b"https?://[a-zA-Z0-9.-]+(?::[0-9]+)?/[^ \x00\r\n\t\"\'<>]*", so_data)
    unique_urls = sorted(list(set(urls)))
    print(f"\n--- Found {len(unique_urls)} HTTP URLs in libMyGame.so ---")
    for u in unique_urls[:25]:
        print(" ", u.decode("utf-8", errors="ignore"))
        
    # Search for network protocols, socket calls, packet headers
    print("\n--- Network / Socket related symbols ---")
    net_kw = [b"connect", b"send", b"recv", b"socket", b"packet", b"protocol", b"tcp", b"http", b"websocket"]
    net_matches = set()
    for kw in net_kw:
        found = re.findall(rb"[a-zA-Z0-9_]{2,30}" + kw + rb"[a-zA-Z0-9_]{0,30}", so_data, re.IGNORECASE)
        net_matches.update(found)
    print(f"Found {len(net_matches)} net symbol strings. Sample:")
    for s in sorted(list(net_matches))[:35]:
        print(" ", s.decode("utf-8", errors="ignore"))

    # Search for Task / Quest related strings & functions
    print("\n--- Task / Quest related symbols & strings ---")
    q_kw = [b"task", b"quest", b"mission", b"datou", b"datau", b"npc"]
    q_matches = set()
    for kw in q_kw:
        found = re.findall(rb"[a-zA-Z0-9_]{0,25}" + kw + rb"[a-zA-Z0-9_]{0,25}", so_data, re.IGNORECASE)
        q_matches.update(found)
    print(f"Found {len(q_matches)} task/quest symbol strings. Sample:")
    for s in sorted(list(q_matches))[:40]:
        print(" ", s.decode("utf-8", errors="ignore"))

    # Check for lua / script engine strings
    lua_strings = re.findall(rb"lua[a-zA-Z0-9_]{2,30}", so_data, re.IGNORECASE)
    print(f"\n--- Lua strings in libMyGame.so: {len(lua_strings)} found. Sample: ---")
    for s in sorted(list(set(lua_strings)))[:25]:
        print(" ", s.decode("utf-8", errors="ignore"))
