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

    def test_the_last_chain_named_decides(self):
        a = "0x7F367cC41522cE07553e823bf3be79A889DEbe1B"
        b = "0x098B716B8Aaf21512996dC57EB0615e2383E2f96"
        # A chain word after an address belongs to that address, not to the next one.
        with self.assertRaises(ValueError):
            uk.addresses(f"wallets: {a} (ETH), {b} (BSC)")
        self.assertEqual(uk.addresses(f"Ethereum Classic (ETC): {a}"), ([], [a.lower()]))
        self.assertEqual(uk.addresses(f"ETH: {a} BSC: {b}"), ([("ethereum", a.lower())], [b.lower()]))
        self.assertEqual(uk.addresses(f"ETH and BNB: {a}"), ([], [a.lower()]))
        self.assertEqual(uk.addresses(f"BNB, ETH: {a}; {b}"),
                         ([("ethereum", a.lower()), ("ethereum", b.lower())], []))

    def test_a_wrapped_address_is_joined_only_by_its_checksum(self):
        found, _ = uk.addresses("wallet addresses\nTNZxGWCwvsHr6JxQxzoeDXV5\n97Yf7Zb7nV")
        self.assertEqual(found, [("tron", "TNZxGWCwvsHr6JxQxzoeDXV597Yf7Zb7nV")])
        found, _ = uk.addresses("ETH: 0x7F367cC41522cE07553e\n823bf3be79A889DEbe1B")
        self.assertEqual(found, [("ethereum", "0x7f367cc41522ce07553e823bf3be79a889debe1b")])
        # Pieces that do not pass the checksum together stay apart (and are not addresses).
        self.assertEqual(uk.addresses("TNZxGWCwvsHr6JxQxzoeDXV5\n97Yf7Zb7nW"), ([], []))
        # A valid address is never glued to the next word.
        found, _ = uk.addresses("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t\nabc")
        self.assertEqual(found, [("tron", "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")])

    def test_a_broken_address_stops_the_run(self):
        with self.assertRaises(ValueError):
            uk.addresses("USDT: TPpGcarzT6A9Ds3G7XMBrREdNX3Bm88889")
        with self.assertRaises(ValueError):
            uk.addresses("ETH: 0x7F367cC41522cE07553e823bf3be79A889DEbe1b")
        # A Base58-looking word in prose is not an address and stops nothing.
        self.assertEqual(uk.addresses("known as 1TheQuickBrownFoxJumpsOverLazyDogs here"), ([], []))
        passed = []
        self.assertEqual(uk.addresses("known as 1TheQuickBrownFoxJumpsAcrossDogs here", passed), ([], []))
        self.assertEqual(passed, ["1TheQuickBrownFoxJumpsAcrossDogs"])
        # A Base58 form under a Bitcoin word is meant as an address: a broken one stops the run.
        with self.assertRaises(ValueError):
            uk.addresses("BTC: 1BoatSLRHtKNngkdXEeobR76b53LETtpyX")
        with self.assertRaises(ValueError):
            uk.addresses("Bitcoin address 3My1ffQr5qQzmq4aBFgRqwRYqfB5zPAt8u")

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
