#!/usr/bin/env python3
"""Tests of tools/import_tronscan_tags.py on Tronscan's real answers of 2026-12-22, cut to a few
rows each (tools/fixtures/tronscan_tags).
Run: python3 -B tools/test_import_tronscan_tags.py"""

import glob
import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_tronscan_tags as ts  # noqa: E402

FILES = {}
for _path in glob.glob(os.path.join(HERE, "fixtures", "tronscan_tags", "*.json")):
    with open(_path, "rb") as _f:
        FILES[os.path.basename(_path)] = _f.read()

GATE = "TBA6CypYJizwA9XdC7Ubgc5F1bxrQ7SqPt"
BINANCE_HOT = "TJTKCzQpsG19CSMYF9TPtxz6wSHPSyeKfa"
CRYPTOMUS = "TDD97yguPESTpcrJMqU6h2ozZbibv4Vaqm"


class Tags(unittest.TestCase):
    def test_tags_of_the_three_kinds_of_answer(self):
        tags = ts.parse(FILES)
        self.assertEqual(tags[GATE], "Gate")  # the holder list
        self.assertEqual(tags["TNytN16sFQ7G1cknPCX1T7F7sWz8aZ9euq"], "MaskEX.Hot Wallet 9")  # the search
        # The account list shows "SR Partners" in the tag's place; the search gives the name tag.
        self.assertEqual(tags[CRYPTOMUS], "Cryptomus Exchange Hot Wallet")
        self.assertNotIn("", tags.values())

    def test_two_name_tags_or_another_shape_stop_the_run(self):
        d = json.loads(FILES["search-MaskEX.json"])
        d["address"][0]["address"] = GATE
        with self.assertRaises(ValueError):
            ts.parse(dict(FILES, **{"search-MaskEX.json": json.dumps(d).encode()}))
        with self.assertRaises(ValueError):
            ts.parse({"holders-usdt-00000.json": b'{"holders": []}'})
        with self.assertRaises(ValueError):
            ts.parse({"notes.json": b"{}"})

    def test_which_tags_are_taken(self):
        self.assertEqual(ts.classify("Binance-Hot 12"), ("Binance", "exchange"))
        self.assertEqual(ts.classify("MaskEX.Hot Wallet 9"), ("MaskEX", "exchange"))
        self.assertEqual(ts.classify("Bithumb Global"), ("Bithumb Global", "exchange"))
        self.assertEqual(ts.classify("Okex 3"), ("OKX", "exchange"))
        # A payment gateway, though its tag says "Exchange".
        self.assertEqual(ts.classify("Cryptomus Exchange Hot Wallet"), ("Cryptomus", "payment_processor"))
        self.assertEqual(ts.classify("AnWin Hot Wallet 1"), ("AnWin", "unknown_service"))
        for tag in ("Tether Treasury", "SR Partners", "AnWin Gas Wallet", "TronLucky Energy Fee",
                    "Cropty Wallet Energy Bank"):
            self.assertIsNone(ts.classify(tag), tag)
        self.assertEqual(ts.classify("TronLucky DepositAndWithdraw 2"), ("TronLucky", "gambling"))
        self.assertEqual(ts.classify("Somebody New Hot Wallet"), ("", ""))  # for a person to look at
        self.assertEqual(ts.family("MaskEX Hot Wallet 69"), "MaskEX Hot Wallet")

    def test_an_exchanges_own_list_comes_first_and_is_the_measure(self):
        tags = ts.parse(FILES)
        known = {BINANCE_HOT: [("ex-binance", "Binance")], "TXFBqBbqJommqZf7BV8NNYzePh97UmJodJ": [("ofac-sdn", "X")]}
        rows, report = ts.select(tags, known)
        addresses = {r[3] for r in rows}
        self.assertNotIn(BINANCE_HOT, addresses)
        self.assertIn(GATE, addresses)
        self.assertEqual((report["agree"], report["differ"], report["elsewhere"]), (1, [], 1))
        self.assertEqual(report["unknown"], {})
        self.assertEqual(report["not_taken"], 2)  # Tether Treasury, AnWin Gas Wallet
        # The exchange's list naming another exchange is reported, never hidden.
        _rows, report = ts.select(tags, {BINANCE_HOT: [("ex-okx", "OKX")]})
        self.assertEqual((report["agree"], len(report["differ"])), (0, 1))
        # GraphSense's copy of Huobi's list is HTX's.
        _rows, report = ts.select({GATE: "Huobi 1"}, {GATE: [("gs-huobi-reserves", "Huobi")]})
        self.assertEqual(ts.classify("Huobi 1"), ("", ""))
        self.assertEqual(report["agree"], 0)

    def test_pack_and_sources(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            rows, report = ts.select(ts.parse(FILES), ts.other_packs(out))
            ts.write(rows, report, "2026-12-22", out)
            with open(os.path.join(out, "tronscan-tags.toml"), "rb") as f:
                pack = tomllib.load(f)
            p = pack["pack"]
            self.assertEqual((p["category"], p["confidence"], p["basis"]), ("exchange", "medium", "third_party"))
            self.assertIn("signs a message", p["caution"])
            by_address = {g["tron"][0]: g for g in pack["group"]}
            self.assertEqual(by_address[GATE]["entity"], "Gate")
            self.assertEqual(by_address[GATE]["role"], 'tagged "Gate" by Tronscan')
            self.assertEqual(by_address[CRYPTOMUS]["category"], "payment_processor")
            self.assertTrue(all(len(g["tron"]) == 1 for g in pack["group"]))
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("Tronscan's public name tags", f.read())
            # A second run reads its own pack as no other pack's.
            rows2, _report = ts.select(ts.parse(FILES), ts.other_packs(out))
            self.assertEqual(rows, rows2)
        finally:
            shutil.rmtree(out)

    def test_fetch_reads_lists_then_searches_and_resumes(self):
        asked = []

        def get(url):
            asked.append(url)
            if "token_trc20/holders" in url:
                return FILES["holders-usdt-00000.json"] if "start=0&" in url else b'{"trc20_tokens": []}'
            if "account/list" in url:
                return b'{"data": []}'
            return FILES["search-MaskEX.json"] if "term=exchange" in url else b'{"address": []}'

        out = tempfile.mkdtemp()
        try:
            ts.fetch(out, get=get, pause=0)
            self.assertTrue(os.path.exists(os.path.join(out, "holders-usdt-09950.json")))
            self.assertTrue(os.path.exists(os.path.join(out, ts.search_file("Bithumb Exchange Hot Wallet"))))
            self.assertTrue(os.path.exists(os.path.join(out, ts.search_file("MaskEX Hot Wallet"))))
            n = len(asked)
            ts.fetch(out, get=get, pause=0)  # everything is on disk
            self.assertEqual(len(asked), n)
        finally:
            shutil.rmtree(out)

    def test_a_full_search_is_asked_again_by_digit(self):
        seen = set()
        full = [("T" + str(i), "Big Exchange Hot Wallet %d" % i) for i in range(ts.SEARCH_FULL)]
        terms = ts.next_terms("Big Exchange Hot Wallet", full, seen)
        self.assertIn("Big Exchange Hot Wallet 7", terms)
        self.assertIn("Big Exchange Hot Wallet 77", ts.next_terms("Big Exchange Hot Wallet 7", full, seen))
        self.assertEqual(ts.next_terms("Big", full[:3], seen), [])  # nothing new, not full


if __name__ == "__main__":
    unittest.main()
