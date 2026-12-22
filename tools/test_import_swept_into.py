#!/usr/bin/env python3
"""Tests of tools/import_swept_into.py on three labelled addresses' real history pages as the tool
keeps them (tools/fixtures/swept_into/txs.jsonl), against small label folders written for each test.
Run: python3 -B tools/test_import_swept_into.py"""

import copy
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_swept_into as sw  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "swept_into")
# Three transactions spend A with other addresses and pay C whole; B is spent in all three, and
# OTHER_INPUT in two of them.
A = "1BqobbJbiFgip9Cp4ZB9Zh8GBSLeaMXUh9"
B = "1Bc7Qg51H79jax25v6Yf8ARhXht8hXgkTE"
OTHER_INPUT = "13BFabJefTso6P48gLS7nn3ZfQf1AeNu5X"
C = "3B45t1BeQQCNnJCxq5A2Spo2rSPDiNYGxB"
# Four transactions spend LONE, each alone, and pay LONE_TO whole.
LONE = "bc1q80e37u0qttv9dcnr6mquymgan9z05fch7utntz"
LONE_TO = "bc1qu0dapde0nyud76vl5t2cdru2qhlnlenv2rdqdy"
# Three transactions spend SOLO alone and pay SOLO_TO; a fourth spends it with two more addresses.
SOLO = "1BjtiSPSTecqikZhSjRPY7AZfbubgTA4nD"
SOLO_TO = "17AVbnbgEAfDXAmHyzpfFsCJfSY69mczxq"


def pack(pack_id, groups, category="exchange", confidence="medium", sets=""):
    lines = ["[pack]", f'id = "{pack_id}"', 'title = "t"', 'source = "https://example.org/"',
             'publisher = "p"', 'licence = "l"', 'as_of = "2026-12-22"', f'category = "{category}"',
             f'confidence = "{confidence}"', 'basis = "third_party"']
    for entity, addresses in groups:
        lines += ["", "[[group]]", f'entity = "{entity}"', "bitcoin = ["]
        lines += [f'    "{a}",' for a in addresses] + ["]"]
    return "\n".join(lines) + "\n" + sets


class Folder:
    def __init__(self, packs, files=None):
        self.path = tempfile.mkdtemp()
        os.mkdir(os.path.join(self.path, "sets"))
        for name, text in packs.items():
            with open(os.path.join(self.path, name + ".toml"), "w", encoding="utf-8") as f:
                f.write(text)
        for name, data in (files or {}).items():
            with open(os.path.join(self.path, "sets", name), "wb") as f:
                f.write(data)

    def run(self, rows=None):
        anchors, listed, sets = sw.read_packs(self.path)
        rows = sw.read_saved(FIXTURE) if rows is None else rows
        results, both = sw.select(rows, anchors, listed, sets)
        return anchors, results, both

    def close(self):
        shutil.rmtree(self.path)


class SweptInto(unittest.TestCase):
    def folder(self, packs, **kw):
        folder = Folder(packs, **kw)
        self.addCleanup(folder.close)
        return folder

    def test_the_address_three_sweeps_pay_is_taken(self):
        _, results, both = self.folder({"x": pack("x", [("OkLink.com", [A, B])])}).run()
        self.assertEqual(both, 0)
        r = results["OkLink.com"]
        self.assertEqual(r["new"], {C: (3, 2)})
        self.assertEqual((r["sweeps"], r["refused"], r["same"], r["other"], r["few"]), (3, 0, 0, 0, 0))
        self.assertTrue(sw.built(r))

    def test_one_labelled_address_is_not_enough(self):
        # A alone labelled: were A mislabelled, its holder's other wallet would take the name.
        _, results, _ = self.folder({"x": pack("x", [("OkLink.com", [A])])}).run()
        self.assertEqual(results["OkLink.com"]["new"], {})
        self.assertEqual(results["OkLink.com"]["few"], 1)
        # The same for an address emptied four times, each time alone.
        _, results, _ = self.folder({"x": pack("x", [("Cash App", [LONE])])}).run()
        self.assertEqual(results["Cash App"]["new"], {})
        self.assertEqual((results["Cash App"]["sweeps"], results["Cash App"]["few"]), (4, 1))

    def test_fewer_than_three_sweeps_name_nothing(self):
        rows = copy.deepcopy(sw.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == A:
                r["spends"] = r["spends"][:sw.MIN_SWEEPS - 1]
        _, results, _ = self.folder({"x": pack("x", [("OkLink.com", [A, B])])}).run(rows)
        self.assertEqual(results["OkLink.com"]["new"], {})
        self.assertEqual(results["OkLink.com"]["few"], 1)

    def test_a_low_label_or_another_kind_of_service_anchors_nothing(self):
        low = pack("x", [("OkLink.com", [A, B])], confidence="low")
        _, results, _ = self.folder({"x": low}).run()
        self.assertEqual(results, {})
        mixer = pack("x", [("Some mixer", [A, B])], category="mixer")
        _, results, _ = self.folder({"x": mixer}).run()
        self.assertEqual(results, {})

    def test_an_address_already_labelled_is_the_measurement(self):
        same_pack = pack("x", [("OkLink.com", [A, B, C])])
        _, results, _ = self.folder({"x": same_pack}).run()
        r = results["OkLink.com"]
        self.assertEqual((r["new"], r["same"], r["apart"], r["other"]), ({}, 1, 0, 0))
        # Another source's label, spelled its own way.
        packs = {"x": pack("x", [("OkLink.com", [A, B])]), "y": pack("y", [("oklink.com", [C])])}
        _, results, _ = self.folder(packs).run()
        r = results["OkLink.com"]
        self.assertEqual((r["new"], r["same"], r["apart"], r["other"]), ({}, 1, 1, 0))

    def test_another_owners_label_on_the_address_leaves_the_exchange_out(self):
        packs = {"x": pack("x", [("OkLink.com", [A, B])]),
                 "y": pack("y", [("Somebody Else", [C])], category="gambling")}
        _, results, _ = self.folder(packs).run()
        r = results["OkLink.com"]
        self.assertEqual((r["new"], r["same"], r["other"]), ({}, 0, 1))
        self.assertFalse(sw.built(dict(r, new={"other address": (3, 2)})))

    def test_another_owners_label_on_an_input_refuses_the_sweep(self):
        packs = {"x": pack("x", [("OkLink.com", [A, B])]), "y": pack("y", [("Somebody Else", [OTHER_INPUT])], category="gambling")}
        _, results, both = self.folder(packs).run()
        self.assertEqual(both, 0)
        r = results["OkLink.com"]
        self.assertEqual((r["sweeps"], r["refused"], r["new"], r["few"]), (1, 2, {}, 1))

    def test_a_label_in_an_address_set_counts_too(self):
        form, program = sw.bitcoin_program(OTHER_INPUT)
        block = ('\n[[set]]\nentity = "Poloniex"\nchain = "bitcoin"\n'
                 f'form = "{form}"\nfile = "s.bin"\ncount = 1\nkey_bytes = 8\n')
        packs = {"x": pack("x", [("OkLink.com", [A, B])]), "we": pack("we", [], sets=block)}
        _, results, _ = self.folder(packs, files={"s.bin": program[:8]}).run()
        self.assertEqual(results["OkLink.com"]["refused"], 2)
        self.assertEqual(results["OkLink.com"]["new"], {})

    def test_an_address_two_exchanges_sweep_into_is_left_out(self):
        rows = copy.deepcopy(sw.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == LONE:
                for s in r["spends"]:
                    s["to"] = C
        packs = {"x": pack("x", [("OkLink.com", [A, B])]), "y": pack("y", [("Cash App", [LONE])])}
        _, results, both = self.folder(packs).run(rows)
        self.assertEqual(both, 1)
        self.assertEqual(results["OkLink.com"]["new"], {})
        self.assertEqual(results["Cash App"]["new"], {})

    def test_two_exchanges_addresses_in_one_sweep_infer_nothing(self):
        packs = {"x": pack("x", [("OkLink.com", [A])]), "y": pack("y", [("Kraken", [B])])}
        _, results, _ = self.folder(packs).run()
        self.assertEqual(results["OkLink.com"]["sweeps"], 0)
        self.assertEqual(results["OkLink.com"]["new"], {})

    def test_a_sweep_back_to_an_address_it_spends_is_not_one(self):
        rows = copy.deepcopy(sw.read_saved(FIXTURE))
        for r in rows:
            if r["anchor"] == A:
                for s in r["spends"]:
                    s["to"] = B
        _, results, _ = self.folder({"x": pack("x", [("OkLink.com", [A, B])])}).run(rows)
        self.assertEqual(results["OkLink.com"]["sweeps"], 0)

    def test_a_saved_page_of_an_address_no_longer_labelled_is_not_used(self):
        _, results, both = self.folder({"x": pack("x", [("OkLink.com", ["1BoatSLRHtKNngkdXEeobR76b53LETtpyT"])])}).run()
        self.assertEqual((results, both), ({}, 0))

    def test_sweeps_of_one_address_alone_name_nothing(self):
        _, results, _ = self.folder({"x": pack("x", [("OrderBook.net", [SOLO])])}).run()
        self.assertEqual(list(results), ["OrderBook.net"])
        r = results["OrderBook.net"]
        # SOLO's four sweeps: three to SOLO_TO, which only SOLO itself was spent for.
        self.assertEqual((r["anchors"], r["sweeps"], r["new"], r["few"]), (1, 4, {}, 2))

    def test_the_pack_is_written_as_our_match_with_a_caution(self):
        folder = self.folder({"x": pack("x", [("OkLink.com", [A, B])])})
        anchors, results, _ = folder.run()
        kept, total, same, apart, other = sw.write(results, anchors, folder.path, "2026-12-22")
        self.assertEqual((sorted(kept), total, same, apart, other), (["OkLink.com"], 1, 0, 0, 0))
        with open(os.path.join(folder.path, sw.PACK_ID + ".toml"), "rb") as f:
            d = tomllib.load(f)
        self.assertEqual(d["pack"]["basis"], "derived")
        self.assertEqual(d["pack"]["confidence"], "medium")
        self.assertIn("Inferred", d["pack"]["caution"])
        self.assertEqual(d["group"][0]["entity"], "OkLink.com")
        self.assertEqual(d["group"][0]["bitcoin"], [C])
        self.assertIn("inferred", d["group"][0]["role"])
        # Written again from a folder that now holds the pack: its own addresses are no anchors
        # and no labels, so the result is the same.
        anchors, results, _ = folder.run()
        self.assertEqual(results["OkLink.com"]["new"], {C: (3, 2)})

    def test_the_sample_of_a_long_list_is_fixed(self):
        anchors = {f"a{i:04d}": ("X", "ex-x") for i in range(400)}
        anchors["b"] = ("Y", "ex-y")
        first = sw.choose(anchors, 150)
        self.assertEqual(len(first), 151)
        self.assertEqual(first, sw.choose(anchors, 150))

    def test_what_is_kept_of_a_page(self):
        def tx(txid, ins, outs, confirmed=True):
            return {"txid": txid, "status": {"confirmed": confirmed, "block_height": 5 if confirmed else None},
                    "vin": [{"prevout": {"scriptpubkey_address": a} if a else None} for a in ins],
                    "vout": [{"scriptpubkey_address": a, "value": v} if a else {"value": v} for a, v in outs]}
        page = [
            tx("sweep", ["A", "B", "A", None], [("T", 9), (None, 0)]),      # a data output of no value
            tx("payment", ["A"], [("T", 5), ("U", 4)]),                     # two outputs: change or two payees
            tx("receipt", ["Z"], [("A", 5)]),                               # does not spend the anchor
            tx("waiting", ["A"], [("T", 9)], confirmed=False),
            tx("unaddressed", ["A"], [(None, 9)]),
        ]
        kept = sw.slim("A", page)
        self.assertEqual(kept["n"], 5)
        self.assertEqual(kept["spends"], [{"txid": "sweep", "ins": ["A", "B"], "nin": 4, "to": "T",
                                           "value": 9, "h": 5}])


if __name__ == "__main__":
    unittest.main()
