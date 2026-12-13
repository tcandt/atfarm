"""Bounded read-only task/condition evidence; never sends gameplay input."""
import argparse
import hashlib
import json
import struct
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ADB = "C:/LDPlayer/LDPlayer9/adb.exe"
SERIAL = "emulator-5556"
PINS = {
    "stock_10384": "5707deb382eb6979af03504d5238dc7deb866385b4ae38d7637bf1cc6b219b5c",
    "coexist_autokht_10384": "e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e",
}


def shell(command):
    return subprocess.check_output([ADB, "-s", SERIAL, "shell", command],
                                   text=True, timeout=15, creationflags=0x08000000).strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--pin", required=True, choices=PINS)
    parser.add_argument("--output", required=True)
    args = parser.parse_args()
    pid = int(shell("pidof com.tepaylink.kiemhieptinh2mobile").split()[0])
    identity = shell(f'su -c "cat /proc/{pid}/stat"').rsplit(")", 1)[1].split()[19]
    mapping = next(row.split() for row in shell(f'su -c "cat /proc/{pid}/maps"').splitlines()
                   if "libMyGame.so" in row and "r-xp" in row)
    digest = shell(f'su -c "sha256sum {mapping[-1]}"').split()[0]
    if digest != PINS[args.pin]:
        raise RuntimeError("Pin rejected before RAM read")
    base = int(mapping[0].split("-")[0], 16) - int(mapping[2], 16)
    child = subprocess.Popen([ADB, "-s", SERIAL, "shell", "su -c /data/local/tmp/atfarm-ram-reader-v1"],
                             text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             creationflags=0x08000000)
    sequence = 0

    def read(address, size):
        nonlocal sequence
        if not 0x10000 <= address < address + size <= 0xffff0000 or not 0 < size <= 65536:
            raise ValueError("Read budget/range rejected")
        sequence += 1
        child.stdin.write(f"B {pid} 1 {sequence}\n{address} {size}\n")
        child.stdin.flush()
        chunks, active = [], False
        for line in child.stdout:
            if line.strip() == f"__ATFARM_MEM_END_{sequence}__":
                break
            if line.startswith("@0:"):
                active = True
            elif active:
                chunks.append(line.strip())
        value = bytes.fromhex("".join(chunks))
        if len(value) != size:
            raise RuntimeError("Incomplete memory read")
        return value

    def word(address):
        return struct.unpack("<I", read(address, 4))[0]

    try:
        core = word(base + 0x1AF6084)
        player = word(word(word(core + 0x273680)) + 4)
        source = player + 0x97B4
        header = read(source, 8)
        count = struct.unpack_from("<i", header)[0]
        if not 0 <= count <= 10:
            raise ValueError("Task source count outside native capacity")
        records = read(source + 8, count * 0x24C) if count else b""
        facts = []
        for record in (records[i:i+0x24C] for i in range(0, len(records), 0x24C)):
            task_id = struct.unpack_from("<i", record, 0x58)[0]
            row = {"task_id": task_id, "record_hex": record.hex(), "conditions": []}
            for offset in (0, 0x2C):
                n = struct.unpack_from("<i", record, offset)[0]
                if not 0 <= n <= 10:
                    raise ValueError("Condition count rejected")
                for index in range(n):
                    ptr = struct.unpack_from("<I", record, offset + 4 + index * 4)[0]
                    condition = read(ptr, 0x128)
                    row["conditions"].append({"vptr_rva": word(ptr) - base,
                                              "bytes_hex": condition.hex()})
            facts.append(row)
        if read(source, 8) != header or (records and read(source + 8, len(records)) != records):
            raise RuntimeError("Task records changed during capture")
        if shell(f'su -c "cat /proc/{pid}/stat"').rsplit(")", 1)[1].split()[19] != identity:
            raise RuntimeError("Process identity changed")
        result = {"mode": "read_only_observation", "game_actions": 0, "pid": pid,
                  "start_ticks": identity, "pin_profile": args.pin, "sha256": digest,
                  "record_count": count, "records": facts,
                  "records_sha256": hashlib.sha256(records).hexdigest()}
        output = ROOT / args.output
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(result, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps({"record_count": count,
                          "tasks": [(r["task_id"], len(r["conditions"])) for r in facts]}))
    finally:
        child.stdin.close()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.terminate()


if __name__ == "__main__":
    main()
