# Copyright (C) 2026 The Suhina contributors
# SPDX-License-Identifier: GPL-3.0-or-later

"""Tests for check_exe_relocations.py, on small programs built here byte by byte."""
import struct
import unittest

from check_exe_relocations import DYNAMIC_BASE, relocations


def program(entries, flags=DYNAMIC_BASE, size=None):
    """The headers of a 64-bit program whose .reloc holds one block with `entries` (type, offset)."""
    block = struct.pack("<II", 0x1000, 8 + 2 * len(entries))
    block += b"".join(struct.pack("<H", kind << 12 | offset) for kind, offset in entries)
    optional = bytearray(240)
    struct.pack_into("<H", optional, 0, 0x20B)
    struct.pack_into("<H", optional, 70, flags)
    struct.pack_into("<I", optional, 108, 16)
    struct.pack_into("<II", optional, 112 + 40, 0x2000, len(block) if size is None else size)
    section = b".reloc\0\0" + struct.pack("<IIII", len(block), 0x2000, len(block), 0x200) + bytes(16)
    headers = b"MZ" + bytes(58) + struct.pack("<I", 64) + b"PE\0\0"
    headers += struct.pack("<HHIIIHH", 0x8664, 1, 0, 0, 0, 240, 0x22) + bytes(optional) + section
    return headers.ljust(0x200, b"\0") + block


class Relocations(unittest.TestCase):
    def test_a_sound_program_passes(self):
        problems, counts = relocations(program([(10, 8), (0, 0)]))
        self.assertEqual(problems, [])
        self.assertEqual(counts[10], 1)

    def test_a_32_bit_relocation_fails(self):
        problems, counts = relocations(program([(10, 8), (3, 16), (3, 32), (0, 0)]))
        self.assertEqual(counts[3], 2)
        self.assertIn("2 relocations of type 3", problems[0])

    def test_hiding_the_fault_fails(self):
        self.assertIn("ASLR (DYNAMIC_BASE) is off", relocations(program([(10, 8)], flags=0))[0])
        self.assertIn("no base relocations", relocations(program([(10, 8)], size=0))[0][0])

    def test_something_else_is_not_a_program(self):
        self.assertEqual(relocations(b"text")[0], ["not a Windows program"])


if __name__ == "__main__":
    unittest.main()
