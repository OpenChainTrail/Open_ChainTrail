#!/usr/bin/env python3
"""Tests of tools/import_pools.py on three real pool files of bitcoin-data/mining-pools (MIT),
commit 75d54404acc2 of 2026-06-30 (tools/fixtures/pools). Run: python3 -B tools/test_import_pools.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_pools as ip  # noqa: E402

CLONE = os.path.join(HERE, "fixtures", "pools")


class Pools(unittest.TestCase):
    def setUp(self):
        self.min = ip.MIN_POOLS
        ip.MIN_POOLS = 3

    def tearDown(self):
        ip.MIN_POOLS = self.min

    def test_valid_payout_addresses_are_read_per_pool(self):
        rows, invalid, shared = ip.read_pools(CLONE)
        self.assertEqual((invalid, shared), ([], []))
        self.assertIn(("8baochi.json", "8baochi", "1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f"), rows)
        self.assertEqual({name for _f, name, _a in rows}, {"8baochi", "Luxor"})  # 175btc lists none

    def test_bad_checksums_and_addresses_of_two_pools_are_left_out(self):
        clone = tempfile.mkdtemp()
        try:
            shutil.copytree(os.path.join(CLONE, "pools"), os.path.join(clone, "pools"))
            with open(os.path.join(clone, "pools", "other.json"), "w") as f:
                json.dump({"name": "Other", "addresses": ["1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f",
                                                          "1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5g"]}, f)
            rows, invalid, shared = ip.read_pools(clone)
            self.assertEqual(invalid, [("Other", "1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5g")])
            self.assertEqual(shared, ["1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f"])
            self.assertNotIn("1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f", {a for _f, _n, a in rows})
        finally:
            shutil.rmtree(clone)

    def test_pack_is_a_third_partys_and_skips_labelled_addresses(self):
        out = tempfile.mkdtemp()
        try:
            rows, _i, _s = ip.read_pools(CLONE)
            with open(os.path.join(out, "other.toml"), "w") as f:
                f.write('[pack]\nid = "other"\n\n[[group]]\nentity = "8baochi"\n'
                        'bitcoin = ["1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f"]\n')
            have = ip.built_in(out)
            new = [r for r in rows if r[2] not in have]
            ip.write_pack(new, "c" * 40, "2026-06-30", out)
            with open(os.path.join(out, "mining-pools.toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"], d["pack"]["category"]),
                             ("third_party", "medium", "mining_pool"))
            self.assertEqual([g["entity"] for g in d["group"]], ["Luxor"])
            self.assertTrue(d["group"][0]["source"].endswith("/pools/luxor.json"))
            self.assertEqual(ip.built_in(out), have)  # its own pack is not counted
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
