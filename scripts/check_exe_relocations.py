#!/usr/bin/env python3
# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

"""Fails when a 64-bit Windows program would crash as it starts because of a bad base relocation.

A 64-bit program has no 32-bit base relocation (type 3, HIGHLOW): an entry of that type sits on
something that is not an address, such as a thread-local offset, and Windows adds the load address to
it. The program also has to keep ASLR (DYNAMIC_BASE) with its relocations: turning either off only
hides the fault.

Usage: check_exe_relocations.py FILE.exe|FOLDER|FILE.zip ...
"""
import struct
import sys
import zipfile
from collections import Counter
from pathlib import Path

AMD64 = 0x8664
PE32_PLUS = 0x20B
DYNAMIC_BASE = 0x40
RELOCS_STRIPPED = 0x1
ABSOLUTE, HIGHLOW, DIR64 = 0, 3, 10
BASE_RELOCATIONS = 5


def relocations(data):
    """(problems, how many entries of each type) for one program's bytes."""
    if data[:2] != b"MZ":
        return ["not a Windows program"], Counter()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        return ["not a Windows program"], Counter()
    machine, sections = struct.unpack_from("<HH", data, pe + 4)
    optional_size, characteristics = struct.unpack_from("<HH", data, pe + 20)
    optional = pe + 24
    if machine != AMD64 or struct.unpack_from("<H", data, optional)[0] != PE32_PLUS:
        return ["not a 64-bit x86 program"], Counter()
    problems = []
    if not struct.unpack_from("<H", data, optional + 70)[0] & DYNAMIC_BASE:
        problems.append("ASLR (DYNAMIC_BASE) is off")
    rva, size = 0, 0
    if struct.unpack_from("<I", data, optional + 108)[0] > BASE_RELOCATIONS:
        rva, size = struct.unpack_from("<II", data, optional + 112 + 8 * BASE_RELOCATIONS)
    if characteristics & RELOCS_STRIPPED or not size:
        return problems + ["it has no base relocations, so ASLR cannot move it"], Counter()
    table = None
    for i in range(sections):
        virtual_size, address, raw_size, raw = struct.unpack_from("<IIII", data, optional + optional_size + 40 * i + 8)
        if address <= rva < address + max(virtual_size, raw_size):
            table = data[raw + rva - address:raw + rva - address + size]
    if table is None or len(table) != size:
        return problems + ["its base relocations are outside the file"], Counter()
    counts, at = Counter(), 0
    while at + 8 <= size:
        _page, block = struct.unpack_from("<II", table, at)
        if block < 8 or block % 2 or at + block > size:
            return problems + [f"broken relocation block at {at:#x}"], counts
        counts.update(e >> 12 for e in struct.unpack_from(f"<{(block - 8) // 2}H", table, at + 8))
        at += block
    if counts[HIGHLOW]:
        problems.append(f"{counts[HIGHLOW]} relocations of type 3 (HIGHLOW); a 64-bit program has none")
    other = sorted(set(counts) - {ABSOLUTE, HIGHLOW, DIR64})
    if other:
        problems.append(f"relocations of unexpected types {other}")
    return problems, counts


def programs(path):
    """(name, bytes) of every .exe at `path`: the file, a folder's, or a zip's."""
    if path.is_dir():
        for file in sorted(path.rglob("*.exe")):
            yield str(file), file.read_bytes()
    elif path.suffix.lower() == ".zip":
        with zipfile.ZipFile(path) as archive:
            for name in sorted(archive.namelist()):
                if name.lower().endswith(".exe"):
                    yield f"{path}:{name}", archive.read(name)
    else:
        yield str(path), path.read_bytes()


def main(arguments):
    if not arguments:
        print(__doc__, file=sys.stderr)
        return 2
    found, failed = 0, False
    for argument in arguments:
        for name, data in programs(Path(argument)):
            found += 1
            problems, counts = relocations(data)
            print(f"{name}: {counts[HIGHLOW]} of type 3, {counts[DIR64]} of type 10: {'; '.join(problems) or 'ok'}")
            failed |= bool(problems)
    if not found:
        print("error: no .exe found", file=sys.stderr)
        return 1
    return int(failed)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
