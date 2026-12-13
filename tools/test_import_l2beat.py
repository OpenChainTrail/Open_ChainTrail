#!/usr/bin/env python3
"""Tests of tools/import_l2beat.py on four real project files of l2beat/l2beat (MIT), commit
882089cd21ff of 2026-12-11, and the six discovery files it reads, cut down to each entry's
name, address, type and description (tools/fixtures/l2beat).
Run: python3 -B tools/test_import_l2beat.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_l2beat as il  # noqa: E402

CLONE = os.path.join(HERE, "fixtures", "l2beat")


class L2beat(unittest.TestCase):
    def test_written_out_escrows_of_rollups_on_our_chains_are_taken(self):
        rows, left, projects = il.read_clone(CLONE)
        self.assertEqual(projects, 2)
        self.assertEqual({(r[0], r[2]) for r in rows}, {("hyperliquid", "arbitrum"), ("loopring", "ethereum")})
        # Hyperliquid's escrow on HyperEVM and its two plain objects without a literal address.
        self.assertEqual(left["not written out or another chain"], 3)
        # Aztec v1 is a privacy rollup, RAILGUN is not a rollup: neither is a plain bridge.
        self.assertEqual(left["other kind of project"], 1)
        self.assertNotIn("aztec", {r[0] for r in rows})
        historical = [r[3] for r in rows if r[5]]
        self.assertEqual(len(historical), 2)

    def test_pack_is_a_third_partys_statement(self):
        out = tempfile.mkdtemp()
        try:
            rows, _left, _n = il.read_clone(CLONE)
            self.assertEqual(il.write_pack(rows, "c" * 40, "2026-12-11", out), 4)
            with open(os.path.join(out, "l2beat-escrows.toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"], d["pack"]["category"]),
                             ("third_party", "medium", "bridge"))
            hyper = [g for g in d["group"] if g["entity"] == "Hyperliquid (bridge)"]
            self.assertEqual(hyper[0]["arbitrum"], ["0x2df1c51e09aecf9cacb7bc98cb1742757f163df7"])
            self.assertIn("Hyperliquid bridge escrow on Arbitrum", hyper[0]["note"])
            self.assertTrue(hyper[0]["source"].endswith("/hyperliquid/hyperliquid.ts"))
            old = [g for g in d["group"] if g["note"].startswith("bridge escrow no longer in use")]
            self.assertEqual(len(old), 2)
            # An address another built-in pack labels is left to that pack.
            self.assertEqual(il.built_in(out), set())
        finally:
            shutil.rmtree(out)

    def test_bridges_give_only_their_funds_holding_contracts(self):
        rows = il.read_discovered(CLONE)
        by = {}
        for _pid, entity, chain, _address, note, _h in rows:
            by.setdefault(entity, []).append((chain, note.split(":")[0]))
        self.assertEqual(sorted(by["Across"]), [("ethereum", "Ethereum_SpokePool"), ("ethereum", "HubPool"),
                                                ("optimism", "OP_SpokePool")])
        self.assertEqual(len(by["Stargate"]), 12)
        self.assertTrue(all(name.startswith("StargatePool") for _c, name in by["Stargate"]))
        self.assertEqual(by["Relay"], [("base", "RelayDepository")])
        self.assertNotIn("Across Multisig", {n for v in by.values() for _c, n in v})

    def test_a_renamed_contract_stops_the_run(self):
        saved = il.DISCOVERED["relay"]
        il.DISCOVERED["relay"] = ("Relay", ["RelayDepository", "NoSuchContract"])
        try:
            with self.assertRaises(SystemExit):
                il.read_discovered(CLONE)
        finally:
            il.DISCOVERED["relay"] = saved

    def test_comments_and_nesting_do_not_split_elements(self):
        text = "x = { escrows: [ // it's a note (with a bracket\n {a: f('[', 1), b: [1, 2]}, g({c: 3}), ], }"
        clean = il.strip_comments(text)
        self.assertEqual(len(il.elements(clean, clean.index("["))), 2)
        self.assertIn("https://x", il.strip_comments("a = 'https://x' // gone"))
        with self.assertRaises(ValueError):
            il.elements("[1, 2", 0)


if __name__ == "__main__":
    unittest.main()
