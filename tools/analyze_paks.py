#!/usr/bin/env python3
import os
import struct
import json
import hashlib

CDN_DIR = r"research/vhtk2/official_cdn"

def analyze_all_paks():
    results = {}
    
    files = [f for f in os.listdir(CDN_DIR) if not f.endswith(".part")]
    print(f"Analyzing {len(files)} files in {CDN_DIR}...\n")
    
    for fname in sorted(files):
        fpath = os.path.join(CDN_DIR, fname)
        size = os.path.getsize(fpath)
        
        info = {
            "name": fname,
            "size_bytes": size,
            "format": "UNKNOWN"
        }
        
        with open(fpath, "rb") as f:
            header_32 = f.read(32)
            
            if header_32.startswith(b"PACK"):
                # Kingsoft PACK format
                # Magic: 4 bytes ("PACK")
                # Version: uint32
                # Index Offset: uint32
                # Header Size: uint32
                magic = header_32[:4].decode('ascii', errors='ignore')
                version, index_offset, header_size = struct.unpack_from("<III", header_32, 4)
                
                # Verify index offset validity
                entry_count = 0
                if index_offset < size:
                    index_size = size - index_offset
                    entry_count = index_size // 16
                    
                info.update({
                    "format": "Kingsoft_PACK_v3",
                    "magic": magic,
                    "version": version,
                    "index_offset": index_offset,
                    "header_size": header_size,
                    "entry_count": entry_count,
                    "index_size_bytes": size - index_offset if index_offset < size else 0
                })
                print(f"[{fname}] PACK v{version} | Size: {size:,} B | Index @ {index_offset:,} | Entries: {entry_count:,}")
                
            elif header_32.startswith(b"PK\x03\x04"):
                # Standard ZIP format
                info.update({
                    "format": "Standard_ZIP",
                    "magic": "PK"
                })
                print(f"[{fname}] Standard ZIP archive | Size: {size:,} B")
                
            elif fname.endswith(".ini"):
                info.update({
                    "format": "INI_Text",
                    "magic": "TEXT"
                })
                print(f"[{fname}] INI Text file | Size: {size:,} B")
            else:
                info.update({
                    "format": "Binary_Payload",
                    "magic": header_32[:4].hex()
                })
                print(f"[{fname}] Other Binary | Size: {size:,} B | Magic: {header_32[:4].hex()}")
                
        results[fname] = info

    with open("research/vhtk2/pak_analysis_report.json", "w", encoding="utf-8") as f:
        json.dump(results, f, indent=2)
    print("\nSaved PAK analysis to research/vhtk2/pak_analysis_report.json")

if __name__ == "__main__":
    analyze_all_paks()
