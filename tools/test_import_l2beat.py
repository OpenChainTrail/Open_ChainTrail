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


class Checks(unittest.TestCase):
    def setUp(self):
        self.out = tempfile.mkdtemp()
        self.saved = (il.official.post, il.official.time.sleep, sys.argv)
        il.official.time.sleep = lambda _s: None

    def tearDown(self):
        il.official.post, il.official.time.sleep, sys.argv = self.saved
        shutil.rmtree(self.out)

    def test_another_packs_label_excludes_an_escrow_whatever_its_case(self):
        rows, _left, _n = il.read_clone(CLONE)
        chain, address = rows[0][2], rows[0][3]
        mixed = address[:2] + address[2:].upper()
        with open(os.path.join(self.out, "other.toml"), "w", encoding="utf-8") as f:
            f.write('# another pack\n[pack]\nid = "other"\n\n[[group]]\nentity = "X"\n'
                    f'{chain} = ["{mixed}"]\n')
        il.write_pack(rows, "c" * 40, "2026-12-11", self.out)  # the tool's own pack is not "another"
        self.assertIn((chain, address), il.built_in(self.out))
        kept, labelled = il.not_labelled(rows, self.out)
        self.assertEqual(labelled, 1)
        self.assertNotIn((chain, address), {(r[2], r[3]) for r in kept})
        self.assertEqual(len(kept), len([r for r in rows if (r[2], r[3]) != (chain, address)]))

    def test_a_failed_code_request_is_never_a_bare_address(self):
        rows, _left, _n = il.read_clone(CLONE)
        il.official.post = lambda _url, body: [{"id": x["id"], "error": {"code": -32000}} for x in body]
        with self.assertRaises(SystemExit):
            il.without_code(rows, "eth")
        il.official.post = lambda _url, body: [
            {"id": x["id"], "result": "0x" if x["id"] == 0 else "0x60"} for x in body]
        bare = il.without_code(rows, "eth")
        self.assertTrue(bare)
        self.assertTrue(all((c, a) in {(r[2], r[3]) for r in rows} for c, a in bare))

    def test_no_pack_without_the_chain_check(self):
        sys.argv = ["import_l2beat.py", CLONE, self.out]
        saved, il.MIN_PROJECTS = il.MIN_PROJECTS, 0  # the fixture has two projects
        try:
            with self.assertRaises(SystemExit):
                il.main()
        finally:
            il.MIN_PROJECTS = saved
        self.assertEqual(os.listdir(self.out), [])

    def test_sources_show_the_bare_count_at_zero(self):
        with open(os.path.join(self.out, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Label sources\n")
        rows, left, _n = il.read_clone(CLONE)
        left[il.BARE] = 0
        il.write_sources(self.out, rows, left, "c" * 40, "2026-12-11")
        with open(os.path.join(self.out, "SOURCES.md"), encoding="utf-8") as f:
            self.assertIn("0 without contract code", f.read())


if __name__ == "__main__":
    unittest.main()
