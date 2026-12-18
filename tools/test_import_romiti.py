#!/usr/bin/env python3
"""Tests of tools/import_romiti.py on a small miners.json written by the test, in the dataset's
shape ({pool: {"addresses": {address: …}}}). Run: python3 -B tools/test_import_romiti.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_romiti as ir  # noqa: E402

A = "1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f"
B = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
SHARED = "1BoatSLRHtKNngkdXEeobR76b53LETtpyT"
BAD = "1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5g"  # checksum broken


class Romiti(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.saved = (ir.MIN_POOLS, ir.MIN_ADDRESSES, sys.argv)
        ir.MIN_POOLS, ir.MIN_ADDRESSES = 2, 2
        self.miners = os.path.join(self.dir, "miners.json")
        with open(self.miners, "w", encoding="utf-8") as f:
            json.dump({
                "Pool  One": {"addresses": {A: {}, SHARED: {}, BAD: {}}},
                "Pool Two": {"addresses": {B.upper(): {}, SHARED: {}}},
            }, f)
        with open(os.path.join(self.dir, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Label sources\n")

    def tearDown(self):
        ir.MIN_POOLS, ir.MIN_ADDRESSES, sys.argv = self.saved
        shutil.rmtree(self.dir)

    def test_invalid_and_two_pool_addresses_are_left_out(self):
        pools, invalid, shared = ir.read(self.miners)
        self.assertEqual(pools, {"Pool One": [A], "Pool Two": [B]})  # names' spaces folded, bech32 lowercased
        self.assertEqual((invalid, shared), (1, 1))

    def test_a_small_file_is_refused(self):
        ir.MIN_POOLS = 3
        with self.assertRaises(SystemExit):
            ir.read(self.miners)
        ir.MIN_POOLS, ir.MIN_ADDRESSES = 2, 3
        with self.assertRaises(SystemExit):
            ir.read(self.miners)

    def test_the_pack_states_research_basis_licence_and_caution(self):
        sys.argv = ["import_romiti.py", self.miners, self.dir]
        ir.main()
        with open(os.path.join(self.dir, "romiti-mining-pools-2019.toml"), "rb") as f:
            pack = tomllib.load(f)
        p = pack["pack"]
        self.assertEqual((p["basis"], p["confidence"], p["category"]), ("research", "medium", "mining_pool"))
        self.assertIn("CC BY 4.0", p["licence"])
        self.assertTrue(p["caution"])
        self.assertEqual([(g["entity"], g["bitcoin"]) for g in pack["group"]], [("Pool One", [A]), ("Pool Two", [B])])
        with open(os.path.join(self.dir, "SOURCES.md"), encoding="utf-8") as f:
            self.assertIn("| `romiti-mining-pools-2019` | 2 | 2 | 1 | 1 |", f.read())


if __name__ == "__main__":
    unittest.main()
