#!/usr/bin/env python3
import zipfile
import re
import json

APK_PATH = r"research/vhtk2/pulled_apk/base.apk"

def extract_detailed_symbols():
    with zipfile.ZipFile(APK_PATH, "r") as z:
        data = z.read("lib/arm64-v8a/libMyGame.so")
        print(f"libMyGame.so (arm64-v8a): {len(data):,} bytes")
        
        # Look for demangled-like or Kingsoft engine symbols (K...)
        k_classes = set(re.findall(rb"\bK[A-Z][a-zA-Z0-9_]{2,30}\b", data))
        k_class_names = sorted(list(set(c.decode('utf-8', errors='ignore') for c in k_classes)))
        print(f"Found {len(k_class_names)} Kingsoft-style (K...) classes/symbols.")
        
        # Categorize K symbols
        categories = {
            "Player_Character": [],
            "Item_Inventory": [],
            "NPC_Monster": [],
            "Map_Scene": [],
            "Task_Quest": [],
            "UI_Window": [],
            "Network_Protocol": [],
            "Other": []
        }
        
        for name in k_class_names:
            lower = name.lower()
            if any(x in lower for x in ["player", "role", "character", "attrib", "level", "exp", "life", "mana", "camp", "faction"]):
                categories["Player_Character"].append(name)
            elif any(x in lower for x in ["item", "equip", "inventory", "bag", "store", "ware", "box", "feed"]):
                categories["Item_Inventory"].append(name)
            elif any(x in lower for x in ["npc", "monster", "dialog", "talk", "chat"]):
                categories["NPC_Monster"].append(name)
            elif any(x in lower for x in ["map", "scene", "pos", "coord", "minimap", "world"]):
                categories["Map_Scene"].append(name)
            elif any(x in lower for x in ["task", "quest", "mission", "target", "note"]):
                categories["Task_Quest"].append(name)
            elif any(x in lower for x in ["wnd", "ui", "menu", "btn", "view", "panel", "frame"]):
                categories["UI_Window"].append(name)
            elif any(x in lower for x in ["net", "protocol", "socket", "client", "packet", "msg", "stream"]):
                categories["Network_Protocol"].append(name)
            else:
                categories["Other"].append(name)
                
        for cat, items in categories.items():
            print(f"Category {cat}: {len(items)} items. Samples:")
            for it in items[:15]:
                print(f"   {it}")

        # Also search for Vietnamese strings / quest names / map names in the binary
        vn_strings = re.findall(rb"[\x20-\x7e\xc0-\xff]{4,60}", data)
        # Filter for text containing typical VHTK / JX2 terms
        terms = [b"Da Tau", b"da tau", b"Tan Thu", b"tan thu", b"Thanh Do", b"Tuong Duong", b"Bien Kinh", b"Phuong Tuong", b"Dai Ly", b"Luyen cong", b"Nhiem vu"]
        found_terms = {}
        for term in terms:
            matches = [s.decode('utf-8', errors='ignore') for s in vn_strings if term.lower() in s.lower()]
            found_terms[term.decode('utf-8')] = list(set(matches))[:10]
            print(f"Term '{term.decode('utf-8')}': {len(matches)} occurrences. Samples: {found_terms[term.decode('utf-8')][:5]}")

        # Save structured catalog to research/vhtk2/engine_symbols.json
        output = {
            "total_k_symbols": len(k_class_names),
            "categories": categories,
            "found_terms": found_terms
        }
        with open("research/vhtk2/engine_symbols.json", "w", encoding="utf-8") as f:
            json.dump(output, f, indent=2, ensure_ascii=False)
        print("Saved to research/vhtk2/engine_symbols.json")

if __name__ == "__main__":
    extract_detailed_symbols()
