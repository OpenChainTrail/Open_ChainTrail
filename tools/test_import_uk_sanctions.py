#!/usr/bin/env python3
"""Tests of tools/import_uk_sanctions.py on a cut of the real UK Sanctions List of 2026-12-11
(tools/fixtures/uk_sanctions: the six designations that name a crypto address and two that name
none, each cut down to the fields the tool reads). Run: python3 -B tools/test_import_uk_sanctions.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_uk_sanctions as uk  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "uk_sanctions", "UK-Sanctions-List.xml")


class UkSanctions(unittest.TestCase):
    def test_the_list_as_published(self):
        rows, left_out, as_of = uk.read(FIXTURE, min_designations=1)
        self.assertEqual(as_of, "2026-12-11")
        self.assertEqual(sorted(r["id"] for r in rows),
                         ["CTD0004", "GHR0174", "GHR0190", "RUS1421", "RUS3602", "RUS3605"])
        n = {"bitcoin": 0, "ethereum": 0, "tron": 0}
        for r in rows:
            for chain in n:
                n[chain] += len({a for c, a in r["addresses"] if c == chain})
        self.assertEqual(n, {"bitcoin": 4, "ethereum": 6, "tron": 49})
        self.assertEqual(left_out, [])

    def test_a_short_file_is_refused(self):
        with self.assertRaises(ValueError):
            uk.read(FIXTURE)

    def test_evm_address_needs_ethereum_named(self):
        a = "0x7F367cC41522cE07553e823bf3be79A889DEbe1B"
        b = "0x098B716B8Aaf21512996dC57EB0615e2383E2f96"
        found, out = uk.addresses(f"wallets: (1) BNB: {a} (2) ETH: {b}")
        self.assertEqual(found, [("ethereum", b.lower())])
        self.assertEqual(out, [a.lower()])
        found, out = uk.addresses(f"(1) BNB: {a} (2) Ethereum {a}")
        self.assertEqual((found, out), ([("ethereum", a.lower())], []))

    def test_a_broken_address_stops_the_run(self):
        with self.assertRaises(ValueError):
            uk.addresses("USDT: TPpGcarzT6A9Ds3G7XMBrREdNX3Bm88889")
        with self.assertRaises(ValueError):
            uk.addresses("ETH: 0x7F367cC41522cE07553e823bf3be79A889DEbe1b")
        # A Base58-looking word in prose is not an address and stops nothing.
        self.assertEqual(uk.addresses("known as 1TheQuickBrownFoxJumpsOverLazyDogs here"), ([], []))

    def test_pack_and_sources(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            rows, left_out, as_of = uk.read(FIXTURE, min_designations=1)
            uk.write(rows, left_out, as_of, out)
            with open(os.path.join(out, "uk-sanctions.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["category"], "sanctioned")
            self.assertEqual(pack["pack"]["basis"], "official_act")
            self.assertEqual(len(pack["group"]), 6)
            for g in pack["group"]:
                parts = [p.strip() for p in g["note"].split(";")]
                self.assertTrue(parts[0].startswith("UK Sanctions List "))
                self.assertIn(parts[1], ("Individual", "Entity"))
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("59 addresses (4 Bitcoin, 6 Ethereum, 49 Tron)", f.read())
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
