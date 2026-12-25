#!/usr/bin/env python3
"""Tests of tools/import_ledger_wallets.py on small exports written for each test.
Run: python3 -B tools/test_import_ledger_wallets.py"""

import hashlib
import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_ledger_wallets as lw  # noqa: E402
from import_address_sets import bitcoin_program  # noqa: E402
from test_import_swept_into import A, B, C, LONE, OTHER_INPUT, SOLO, Folder, pack  # noqa: E402


def export(packs, as_of="2026-12-22"):
    """An export folder: {pack id: [(entity, category, confidence, [addresses])]}."""
    path = tempfile.mkdtemp()
    out = {"as_of": as_of, "packs": {}}
    for pack_id, entries in packs.items():
        os.mkdir(os.path.join(path, pack_id))
        out["packs"][pack_id] = []
        for entity, category, confidence, addresses in entries:
            file = f"{pack_id}/{lw.stem(entity)}.{confidence}.txt"
            with open(os.path.join(path, file), "w", encoding="utf-8") as f:
                f.write("\n".join(addresses) + "\n")
            out["packs"][pack_id].append({"entity": entity, "category": category, "confidence": confidence,
                                          "note": f"what the name {entity} rests on", "wallet_addresses": 1000,
                                          "file": file})
    with open(os.path.join(path, "wallets.json"), "w", encoding="utf-8") as f:
        json.dump(out, f)
    return path


class LedgerWallets(unittest.TestCase):
    def setUp(self):
        self.made = []

    def tearDown(self):
        for path in self.made:
            shutil.rmtree(path)

    def run_tool(self, packs, built_in=None, files=None):
        folder = Folder(built_in or {}, files=files)
        self.addCleanup(folder.close)
        source = export(packs)
        self.made.append(source)
        with open(os.path.join(folder.path, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Sources\n")
        summaries, results = lw.run(source, folder.path)
        return folder.path, summaries, results

    def read(self, path, pack_id):
        with open(os.path.join(path, pack_id + ".toml"), "rb") as f:
            return tomllib.load(f)

    def test_one_set_per_service_confidence_and_form_with_eight_byte_keys(self):
        path, summaries, _ = self.run_tool({"ledger-wallets": [("Paribu", "exchange", "medium", [A, B, C, LONE])]})
        d = self.read(path, "ledger-wallets")
        self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"]), ("derived", "medium"))
        self.assertNotIn("named_by", d["pack"])
        by_form = {s["form"]: s for s in d["set"]}
        self.assertEqual(sorted(by_form), ["p2pkh", "p2sh", "p2wpkh"])
        self.assertEqual(by_form["p2pkh"]["count"], 2)
        for form, s in by_form.items():
            self.assertEqual((s["entity"], s["chain"], s["key_bytes"]), ("Paribu", "bitcoin", 8))
            with open(os.path.join(path, "sets", s["file"]), "rb") as f:
                data = f.read()
            self.assertEqual(len(data), 8 * s["count"])
            self.assertEqual(hashlib.sha3_256(data).hexdigest(), s["sha3_256"])
            keys = [data[i:i + 8] for i in range(0, len(data), 8)]
            self.assertEqual(keys, sorted(keys))
            for a in s["sample"]:
                got = bitcoin_program(a)
                self.assertEqual(got[0], form)
                self.assertIn(got[1][:8], keys)
        self.assertEqual((summaries[0]["addresses"], summaries[0]["services"]), (4, 1))

    def test_a_reported_name_is_a_third_partys_and_a_low_one_says_it_never_ends_a_trace(self):
        path, _, _ = self.run_tool({"ledger-wallets-reported": [("Roobet", "gambling", "medium", [A]),
                                                                ("CoinExchange.io", "exchange", "low", [B])]})
        d = self.read(path, "ledger-wallets-reported")
        self.assertEqual((d["pack"]["basis"], d["pack"]["named_by"]), ("third_party", "Arkham Intelligence"))
        sets = {s["entity"]: s for s in d["set"]}
        self.assertNotIn("confidence", sets["Roobet"])
        self.assertEqual(sets["Roobet"]["category"], "gambling")
        self.assertEqual(sets["CoinExchange.io"]["confidence"], "low")
        self.assertIn("never ends a trace", sets["CoinExchange.io"]["caution"])
        self.assertTrue(sets["CoinExchange.io"]["file"].endswith(".low.p2pkh.bin"))

    def test_a_market_for_illegal_goods_carries_its_caution(self):
        path, _, _ = self.run_tool({"ledger-wallets": [("Hydra Market", "darknet", "low", [A])]})
        s = self.read(path, "ledger-wallets")["set"][0]
        self.assertIn("says nothing about who was given this address", s["caution"])

    def test_an_address_another_pack_labels_is_left_to_that_pack_and_counted(self):
        built_in = {"x": pack("x", [("Paribu.com", [A]), ("Somebody Else", [B])])}
        path, summaries, results = self.run_tool(
            {"ledger-wallets": [("Paribu", "exchange", "medium", [A, B, C, LONE])]}, built_in)
        # Four listed addresses are too few to say that the wallet is mixed (OTHER_MIN).
        r = results[0]
        self.assertEqual((r["same"], r["other"], r["refused"]), (1, 1, False))
        self.assertEqual((summaries[0]["addresses"], summaries[0]["same"], summaries[0]["other"]), (2, 1, 1))
        d = self.read(path, "ledger-wallets")
        self.assertIn("1 carry the same service's name and 1 another's", d["pack"]["description"])
        written = set()
        for s in d["set"]:
            with open(os.path.join(path, "sets", s["file"]), "rb") as f:
                data = f.read()
            written |= {(s["form"], data[i:i + 8]) for i in range(0, len(data), 8)}
        for a in (A, B):
            form, program = bitcoin_program(a)
            self.assertNotIn((form, program[:8]), written)

    def test_an_address_in_another_packs_set_counts_too(self):
        form, program = bitcoin_program(A)
        sets = ('\n[[set]]\nentity = "Paribu"\nchain = "bitcoin"\nform = "p2pkh"\nfile = "x.p2pkh.bin"\ncount = 1\n'
                f'sha3_256 = "{hashlib.sha3_256(program[:8]).hexdigest()}"\nkey_bytes = 8\nsample = ["{A}"]\n')
        _, _, results = self.run_tool({"ledger-wallets": [("Paribu", "exchange", "medium", [A, B])]},
                                      {"x": pack("x", [], sets=sets)}, files={"x.p2pkh.bin": program[:8]})
        self.assertEqual((results[0]["same"], results[0]["other"]), (1, 0))

    def test_a_service_mixed_with_another_services_labels_is_left_out_whole(self):
        built_in = {"x": pack("x", [("Somebody Else", [A, B])])}
        path, summaries, results = self.run_tool(
            {"ledger-wallets": [("Paribu", "exchange", "medium", [A, B, OTHER_INPUT, SOLO, C]),
                                ("Foxbit", "exchange", "medium", [LONE])]}, built_in)
        self.assertTrue(results[0]["refused"])
        d = self.read(path, "ledger-wallets")
        self.assertEqual({s["entity"] for s in d["set"]}, {"Foxbit"})
        self.assertIn("Left out whole", d["pack"]["description"])
        self.assertIn("Paribu (2 of 5)", d["pack"]["description"])
        with open(os.path.join(path, "SOURCES.md"), encoding="utf-8") as f:
            self.assertIn("left out: mixed with another service's labels", f.read())

    def test_a_bad_address_or_one_under_two_services_stops_the_run(self):
        with self.assertRaisesRegex(ValueError, "fail their checks"):
            self.run_tool({"ledger-wallets": [("Paribu", "exchange", "medium", [A[:-1] + "x"])]})
        with self.assertRaisesRegex(ValueError, "stands under"):
            self.run_tool({"ledger-wallets": [("Paribu", "exchange", "medium", [A])],
                           "ledger-wallets-reported": [("Roobet", "gambling", "medium", [A])]})
        with self.assertRaisesRegex(ValueError, "medium or low"):
            self.run_tool({"ledger-wallets": [("Paribu", "exchange", "high", [A])]})

    def test_a_second_run_replaces_the_sets_and_its_section_of_the_sources(self):
        folder = Folder({})
        self.addCleanup(folder.close)
        with open(os.path.join(folder.path, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Sources\n")
        first = export({"ledger-wallets": [("Paribu", "exchange", "medium", [A, C])]})
        second = export({"ledger-wallets": [("Paribu", "exchange", "medium", [B])]})
        self.made += [first, second]
        lw.run(first, folder.path)
        lw.run(second, folder.path)
        files = sorted(n for n in os.listdir(os.path.join(folder.path, "sets")) if n.startswith("ledger-wallets."))
        self.assertEqual(files, ["ledger-wallets.paribu.p2pkh.bin"])
        with open(os.path.join(folder.path, "SOURCES.md"), encoding="utf-8") as f:
            text = f.read()
        self.assertEqual(text.count("## Services' Bitcoin wallets from the whole ledger"), 1)


if __name__ == "__main__":
    unittest.main()
