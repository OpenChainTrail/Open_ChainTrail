#!/usr/bin/env python3
"""Tests of tools/import_incidents.py on the headers of two real DeFiHackLabs tests
(tools/fixtures/incidents). Run: python3 -B tools/test_import_incidents.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_incidents as ii  # noqa: E402

CLONE = os.path.join(HERE, "fixtures", "incidents")


class Incidents(unittest.TestCase):
    def test_only_headers_with_attacker_and_transaction_on_our_chains(self):
        tests = ii.read_tests(CLONE)
        self.assertEqual(len(tests), 1)  # the BNB Chain test names no chain of ours
        incident, month, chain, address, txs = tests[0]
        self.assertEqual((incident, month, chain), ("ResupplyFi", "2025-06", "ethereum"))
        self.assertEqual(address.lower(), "0x6d9f6e900ac2ce6770fd9f04f98b7b0fc355e2ea")
        self.assertTrue(txs and all(len(t) == 66 for t in txs))

    def test_an_attacker_is_kept_only_as_the_sender_of_the_named_transaction(self):
        tests = ii.read_tests(CLONE)
        tx = tests[0][4][0]
        original = ii.senders
        try:
            ii.senders = lambda _url, hashes: {h: tests[0][3].lower() for h in hashes}
            kept, dropped = ii.confirm(tests, {c: "" for c in ii.CHAINS})
            self.assertEqual((len(kept), len(dropped)), (1, 0))
            self.assertEqual(kept[0][4], tx)
            ii.senders = lambda _url, hashes: {h: "0x" + "1" * 40 for h in hashes}
            kept, dropped = ii.confirm(tests, {c: "" for c in ii.CHAINS})
            self.assertEqual((len(kept), len(dropped)), (0, 1))
            ii.senders = lambda _url, hashes: {h: None for h in hashes}  # no such transaction
            self.assertEqual(len(ii.confirm(tests, {c: "" for c in ii.CHAINS})[0]), 0)
        finally:
            ii.senders = original

    def test_a_node_without_the_old_transaction_takes_no_label_away(self):
        t = ii.read_tests(CLONE)[0]
        out = tempfile.mkdtemp()
        original = ii.senders
        try:
            ii.write([(t[0], t[1], t[2], t[3], t[4][0])], [], "c" * 40, "2026-12-12", out)
            known = ii.read_before(out)
            self.assertEqual(known, {(t[2], t[4][0]): t[3].lower()})
            ii.senders = lambda _url, hashes: {h: None for h in hashes}
            self.assertEqual(len(ii.confirm([t], {c: "" for c in ii.CHAINS}, known)[0]), 1)
            ii.senders = lambda _url, hashes: {h: "0x" + "1" * 40 for h in hashes}  # the ledger's word wins
            self.assertEqual(len(ii.confirm([t], {c: "" for c in ii.CHAINS}, known)[0]), 0)
        finally:
            ii.senders = original
            shutil.rmtree(out)

    def test_pack_is_low_confidence_and_names_the_transaction(self):
        out = tempfile.mkdtemp()
        try:
            t = ii.read_tests(CLONE)[0]
            ii.write([(t[0], t[1], t[2], t[3], t[4][0])], [], "c" * 40, "2026-12-12", out)
            with open(os.path.join(out, "defihacklabs-attackers.toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual((d["pack"]["confidence"], d["pack"]["basis"], d["pack"]["category"]),
                             ("low", "third_party", "hack"))
            g = d["group"][0]
            self.assertEqual(g["entity"], "ResupplyFi exploiter (2025-06)")
            self.assertIn(t[4][0], g["note"])
            self.assertTrue(g["source"].startswith("https://"))
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
