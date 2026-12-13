"""Compare pinned quest-counter code without loading or modifying either library."""
import argparse
import hashlib
import json
import re
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_32
from elftools.dwarf.callframe import FDE

import compare_phase_b9_current_build as elf_compare

ROOT = Path(__file__).resolve().parent.parent
RUNTIME = ROOT / "qa/verify-phase-b/b11/pin-review/post-round-7/artifacts/libMyGame.so"
RUNTIME_PIN = "e96f37bc06924a095b45299bace3bbdc1a346271bc4c2b5f671ac4f9b62ea12e"
SITES = {
    "killer_identity": 0x905640,
    "killer_completed": 0x9056C0,
    "killer_update": 0x9056F0,
    "killer_formatter": 0x905780,
    "source_to_tracker": 0x9088F0,
    "source_iteration": 0x9092A0,
    "ktask_getter": 0x8F9A50,
    "task_link_renderer": 0xB1E803,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--site", action="append", default=[], help="name=hexadecimal RVA")
    parser.add_argument("--pattern", help="Masked hex signature from an existing reference")
    parser.add_argument(
        "--calls-to", action="append", default=[],
        help="Direct relative CALL destination RVA; candidates require instruction-boundary validation",
    )
    parser.add_argument(
        "--paired-word-offsets",
        help="Two byte displacements from a reviewed packed protocol layout, e.g. 5,7",
    )
    args = parser.parse_args()
    if args.output.exists():
        raise SystemExit("Output exists; preserve previous observations")
    before, old = elf_compare.load(elf_compare.BASELINE, elf_compare.ORIGINAL_PIN)
    after, new = elf_compare.load(RUNTIME, RUNTIME_PIN)
    extent_cache = args.output.parent / "native-function-extents.local.json"
    extents = {int(k): v for k, v in json.loads(extent_cache.read_text()).items()} if extent_cache.exists() else {
        int(entry["initial_location"]): int(entry["address_range"])
        for entry in new.get_dwarf_info().EH_CFI_entries()
        if isinstance(entry, FDE)
    }
    if not extent_cache.exists():
        args.output.parent.mkdir(parents=True, exist_ok=True)
        extent_cache.write_text(json.dumps(extents), encoding="utf-8")
    sites = dict(SITES) if not any((
        args.site, args.pattern, args.paired_word_offsets, args.calls_to,
    )) else {}
    call_sites = []
    if args.calls_to:
        destinations = {int(value, 16) for value in args.calls_to}
        section = new.get_section_by_name(".text")
        code = section.data()
        section_rva = section["sh_addr"]
        decoder = Cs(CS_ARCH_X86, CS_MODE_32)
        decoded_owners = {}
        for match in re.finditer(b"\xe8", code):
            at = match.start()
            if at + 5 > len(code):
                continue
            target = section_rva + at + 5 + int.from_bytes(
                code[at + 1:at + 5], "little", signed=True,
            )
            if target not in destinations:
                continue
            address = section_rva + at
            owners = [(start, size) for start, size in extents.items()
                      if start <= address < start + size]
            if len(owners) != 1:
                continue
            start, size = owners[0]
            if start not in decoded_owners:
                body = elf_compare.address_bytes(after, new, start, size)
                decoded_owners[start] = {
                    ins.address: ins for ins in decoder.disasm(body, start)
                } if body is not None else {}
            instruction = decoded_owners[start].get(address)
            if instruction is None or instruction.mnemonic != "call" \
                    or instruction.op_str != hex(target):
                continue
            call_sites.append({
                "rva": hex(address), "destination": hex(target), "owner": hex(start),
                "instruction_boundary_verified": True,
            })
            sites[f"caller_{start:x}"] = start
        if len(sites) > 30:
            raise RuntimeError("Too many direct callers; narrow the requested destinations")
    for site in args.site:
        name, value = site.split("=", 1)
        sites[name] = int(value, 16)
    if args.pattern:
        pattern = b"".join(b"." if byte == "??" else re.escape(bytes.fromhex(byte))
                           for byte in args.pattern.split())
        section = new.get_section_by_name(".text")
        for match in re.finditer(pattern, section.data(), re.DOTALL):
            sites[f"signature_{match.start():x}"] = section["sh_addr"] + match.start()
        if len(sites) > 30:
            raise RuntimeError("Signature is ambiguous; select a narrower reference")
    if args.paired_word_offsets:
        offsets = [int(value, 0) for value in args.paired_word_offsets.split(",")]
        if len(offsets) != 2 or any(not 0 <= value <= 127 for value in offsets):
            raise ValueError("Two positive disp8 offsets are required")
        section = new.get_section_by_name(".text")
        candidates = []
        for offset in offsets:
            # movzx r32, word [r32 + disp8]; exact decoded operands need review.
            locations = {
                section["sh_addr"] + match.start()
                for match in re.finditer(
                    b"\x0f\xb7[\x40-\x43\x45-\x7b\x7d-\x7f]" + re.escape(bytes([offset])),
                    section.data(),
                )
            }
            candidates.append({
                start for start, size in extents.items()
                if any(start <= address < start + size for address in locations)
            })
        for start in sorted(candidates[0] & candidates[1]):
            sites[f"paired_word_candidate_{start:x}"] = start
        if len(sites) > 30:
            raise RuntimeError("Field signature remains ambiguous")
    witnesses = []
    disassembler = Cs(CS_ARCH_X86, CS_MODE_32)
    for name, query in sites.items():
        owners = [(start, size) for start, size in extents.items()
                  if start <= query < start + size]
        if len(owners) != 1:
            witnesses.append({"name": name, "query": hex(query), "coverage": "unresolved_extent"})
            continue
        start, size = owners[0]
        if size > 32768:
            raise RuntimeError(f"Unexpected function extent: {name}")
        left = elf_compare.address_bytes(before, old, start, size)
        right = elf_compare.address_bytes(after, new, start, size)
        if left is None or right is None:
            raise RuntimeError(f"Unmapped witness: {name}")
        witnesses.append({
            "name": name, "query": hex(query), "entry": hex(start), "bytes": size,
            "extent_source": "ELF .eh_frame FDE", "bytes_equal": left == right,
            "stock_sha256": hashlib.sha256(left).hexdigest(),
            "runtime_sha256": hashlib.sha256(right).hexdigest(),
            "instructions": [
                {"rva": hex(i.address), "bytes": i.bytes.hex(),
                 "mnemonic": i.mnemonic, "operands": i.op_str}
                for i in disassembler.disasm(right, start)
            ],
        })
    report = {
        "authority": "static_file_comparison", "runtime_actions": 0,
        "stock_sha256": elf_compare.ORIGINAL_PIN, "runtime_sha256": RUNTIME_PIN,
        "witnesses": witnesses,
        "direct_call_sites": call_sites,
        "limitations": [
            "Static byte equality does not establish live hook behavior.",
            "Empty source conditions do not establish that no other client counter exists.",
        ],
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2), encoding="utf-8")
    print(json.dumps([{k: v for k, v in row.items() if k != "instructions"}
                      for row in witnesses], indent=2))


if __name__ == "__main__":
    main()
