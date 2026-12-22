#!/usr/bin/env python3
"""Tests of tools/import_cospend_published.py on three published addresses' real history pages as the
tool keeps them (tools/fixtures/cospend_published/txs.jsonl: one of Binance, one of HTX, one of
Deribit), against small label folders written for each test.
Run: python3 -B tools/test_import_cospend_published.py"""

import copy
import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_cospend_published as cp  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "cospend_published")
BINANCE = "3LQUu4v9z6KNch71j7kbj8GPeAGUo1FW6a"
BINANCE_OTHERS = ["34xp4vRoCGJym3xR7yCVPFHoCNxv4Twseo", "395vnFScKQ1ay695C6v7gf89UzoFpx3WuJ",
                  "3FHNBLobJnbCTFTVakh5TXmEneyf5PT61B"]
BINANCE_NEW = "3FGKwP7XQA9Gb27if7zQGJSSynbzWLrV3p"
HTX = "38tcZr7JM3dCMDYR641sbAjJpBizRSbMUv"
HTX_A = "3KyJgpYvUCtVgQ9MeALntyT6KFxWqxythD"
HTX_B = "3P5nDU84JeWqSmgrtvYpfzJdPicVCMeB3Z"
DERIBIT = "13JJ1nxDeX5fMsDeyGHiLoK8rF2ayGq1cX"
DERIBIT_NEW = "1MdrdcEzfiJdvs6eVSwUx6bWboPX8if5U3"


def pack(pack_id, basis, groups, category="exchange", sets=""):
    lines = ["[pack]", f'id = "{pack_id}"', 'title = "t"', 'source = "https://example.org/"',
             'publisher = "p"', 'licence = "l"', 'as_of = "2026-12-22"', f'category = "{category}"',
             'confidence = "high"', f'basis = "{basis}"']
    for entity, addresses in groups:
        lines += ["", "[[group]]", f'entity = "{entity}"', "bitcoin = ["]
        lines += [f'    "{a}",' for a in addresses] + ["]"]
    return "\n".join(lines) + "\n" + sets


class Folder:
    """A label folder with the three exchanges' own packs and whatever a test adds."""

    def __init__(self, extra=None, files=None):
        self.path = tempfile.mkdtemp()
        os.mkdir(os.path.join(self.path, "sets"))
        packs = {
            "ex-binance": pack("ex-binance", "entity_published", [("Binance", [BINANCE] + BINANCE_OTHERS)]),
            "ex-htx": pack("ex-htx", "entity_published", [("Huobi (HTX)", [HTX])]),
            "gs-deribit-reserves": pack("gs-deribit-reserves", "entity_published", [("Deribit", [DERIBIT])]),
        }
        packs.update(extra or {})
        for name, text in packs.items():
            with open(os.path.join(self.path, name + ".toml"), "w", encoding="utf-8") as f:
                f.write(text)
        for name, data in (files or {}).items():
            with open(os.path.join(self.path, "sets", name), "wb") as f:
                f.write(data)

    def run(self, rows=None):
        anchors, listed, sets = cp.read_packs(self.path)
        rows = cp.read_saved(FIXTURE) if rows is None else rows
        results, both = cp.select(rows, anchors, listed, sets)
        return anchors, results, both

    def close(self):
        shutil.rmtree(self.path)


class CospendPublished(unittest.TestCase):
    def folder(self, **kw):
        folder = Folder(**kw)
        self.addCleanup(folder.close)
        return folder

    def test_new_inputs_are_kept_and_published_ones_counted(self):
        _, results, both = self.folder().run()
        self.assertEqual(both, 0)
        # Binance's page: one transaction spends the anchor with three more published addresses and
        # one address nothing labels; two more spend the anchor alone.
        b = results["Binance"]
        self.assertEqual(sorted(b["new"]), [BINANCE_NEW])
        self.assertEqual((b["txs"], b["same"], b["other"]), (3, 3, 0))
        self.assertEqual(sorted(results["Huobi (HTX)"]["new"]), sorted([HTX_A, HTX_B]))
        self.assertEqual(sorted(results["Deribit"]["new"]), [DERIBIT_NEW])
        self.assertEqual(results["Deribit"]["same"], 0)

    def test_another_sources_label_of_the_same_exchange_agrees(self):
        third = pack("third", "third_party", [("Huobi", [HTX_A])])
        _, results, _ = self.folder(extra={"third": third}).run()
        h = results["Huobi (HTX)"]
        self.assertEqual(sorted(h["new"]), [HTX_B])
        self.assertEqual((h["same"], h["other"]), (1, 0))

    def test_another_owners_label_refuses_the_transaction(self):
        third = pack("third", "third_party", [("Kraken", [HTX_A])])
        _, results, _ = self.folder(extra={"third": third}).run()
        h = results["Huobi (HTX)"]
        self.assertEqual(h["new"], {})
        self.assertEqual((h["txs"], h["refused"], h["other"]), (0, 1, 1))
        self.assertFalse(cp.built(h))

    def test_a_label_in_an_address_set_counts_too(self):
        # A set that keeps the first 8 bytes of each address, as the WalletExplorer sets do.
        form, program = cp.bitcoin_program(HTX_A)
        block = ('\n[[set]]\nentity = "Poloniex"\nchain = "bitcoin"\n'
                 f'form = "{form}"\nfile = "s.bin"\ncount = 1\nkey_bytes = 8\n')
        other = pack("we", "third_party", [], sets=block)
        _, results, _ = self.folder(extra={"we": other}, files={"s.bin": program[:8]}).run()
        self.assertEqual(results["Huobi (HTX)"]["refused"], 1)
        self.assertEqual(results["Huobi (HTX)"]["new"], {})

    def test_a_coinjoin_like_transaction_is_not_used(self):
        rows = copy.deepcopy(cp.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == HTX:
                r["spends"][0]["outs"] = [5000, 5000, 5000, 7]
        _, results, _ = self.folder().run(rows)
        self.assertEqual(results["Huobi (HTX)"]["coinjoin"], 1)
        self.assertEqual(results["Huobi (HTX)"]["new"], {})
        self.assertTrue(cp.coinjoin_like([1, 1, 1]))
        self.assertFalse(cp.coinjoin_like([1, 1, 2, 3, 4, 5, 6]))
        self.assertFalse(cp.coinjoin_like([1, 1]))

    def test_two_exchanges_published_addresses_in_one_transaction_infer_nothing(self):
        rows = copy.deepcopy(cp.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == DERIBIT:
                r["spends"][0]["ins"].append(HTX)
        _, results, _ = self.folder().run(rows)
        self.assertEqual(results["Deribit"]["new"], {})

    def test_an_address_reached_for_two_exchanges_is_left_out(self):
        rows = copy.deepcopy(cp.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == HTX:
                r["spends"][0]["ins"].append(DERIBIT_NEW)
        _, results, both = self.folder().run(rows)
        self.assertEqual(both, 1)
        self.assertEqual(results["Deribit"]["new"], {})
        self.assertNotIn(DERIBIT_NEW, results["Huobi (HTX)"]["new"])

    def test_an_address_no_longer_published_anchors_nothing(self):
        folder = self.folder(extra={"gs-deribit-reserves": pack("gs-deribit-reserves", "third_party",
                                                                 [("Deribit", [DERIBIT])])})
        _, results, _ = folder.run()
        self.assertNotIn("Deribit", results)

    def test_an_exchange_with_a_disagreement_needs_many_agreeing_inputs(self):
        self.assertTrue(cp.built({"new": {"a": "t"}, "other": 0, "same": 0}))
        self.assertFalse(cp.built({"new": {"a": "t"}, "other": 1, "same": cp.MIN_AGREEING - 1}))
        self.assertTrue(cp.built({"new": {"a": "t"}, "other": 1, "same": cp.MIN_AGREEING}))
        self.assertFalse(cp.built({"new": {}, "other": 0, "same": 500}))

    def test_the_pack_is_written_as_our_match_with_a_caution(self):
        folder = self.folder()
        anchors, results, both = folder.run()
        kept, total, same, other = cp.write(results, both, anchors, folder.path, "2026-12-22")
        self.assertEqual((total, same, other), (4, 3, 0))
        with open(os.path.join(folder.path, cp.PACK_ID + ".toml"), "rb") as f:
            d = tomllib.load(f)
        self.assertEqual(d["pack"]["basis"], "derived")
        self.assertEqual(d["pack"]["confidence"], "medium")
        self.assertIn("has not confirmed", d["pack"]["caution"])
        groups = {g["entity"]: g for g in d["group"]}
        self.assertEqual(sorted(groups), ["Binance", "Deribit", "Huobi (HTX)"])
        self.assertEqual(groups["Binance"]["bitcoin"], [BINANCE_NEW])
        self.assertIn("ex-binance", groups["Binance"]["note"])
        # Written again from its own folder, the pack's addresses are not read as labels against it.
        _, again, _ = folder.run()
        self.assertEqual(sorted(again["Binance"]["new"]), [BINANCE_NEW])

    def test_the_sample_of_a_long_list_is_fixed(self):
        anchors = {f"a{i:04d}": ("X", "ex-x") for i in range(400)}
        anchors["b"] = ("Y", "ex-y")
        first = cp.choose(anchors, 150)
        self.assertEqual(len(first), 151)
        self.assertEqual(first, cp.choose(dict(reversed(list(anchors.items()))), 150))

    def test_what_is_kept_of_a_page(self):
        page = [{"txid": "t1", "status": {"block_height": 5},
                 "vin": [{"prevout": {"scriptpubkey_address": "A"}}, {"prevout": {"scriptpubkey_address": "B"}},
                         {"prevout": {"scriptpubkey_address": "A"}}, {"prevout": None}],
                 "vout": [{"value": 3}, {"value": 4}]},
                {"txid": "t2", "status": {"block_height": 6},
                 "vin": [{"prevout": {"scriptpubkey_address": "C"}}], "vout": [{"value": 1}]}]
        kept = cp.slim("A", page)
        self.assertEqual(kept, {"anchor": "A", "n": 2, "spends": [
            {"txid": "t1", "ins": ["A", "B"], "nin": 4, "outs": [3, 4], "h": 5}]})
        json.dumps(kept)


if __name__ == "__main__":
    unittest.main()
