#!/usr/bin/env python3
"""Tests of tools/import_swept_together.py on three labelled addresses' real history pages as
tools/import_swept_into.py keeps them (tools/fixtures/swept_into/txs.jsonl), against small label
folders written for each test.
Run: python3 -B tools/test_import_swept_together.py"""

import hashlib
import os
import sys
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_swept_together as st  # noqa: E402
from import_address_sets import bitcoin_program  # noqa: E402
from test_import_swept_into import A, B, C, FIXTURE, LONE, OTHER_INPUT, SOLO, Folder, pack  # noqa: E402

# The three transactions that spend A and B spend 29 addresses between them.
TOGETHER = 29


class SweptTogether(unittest.TestCase):
    def folder(self, packs, **kw):
        folder = Folder(packs, **kw)
        self.addCleanup(folder.close)
        return folder

    def run_tool(self, folder):
        anchors, listed, sets = st.read_packs(folder.path)
        results, mixed = st.select(st.read_saved(FIXTURE), anchors, listed, sets)
        return anchors, results, mixed

    def test_addresses_spent_with_two_labelled_ones_are_taken(self):
        _, results, mixed = self.run_tool(self.folder({"x": pack("x", [("OkLink.com", [A, B])])}))
        r = results["OkLink.com"]
        self.assertEqual(mixed, 0)
        self.assertEqual((r["used"], r["refused"], r["groups"], r["labelled"], r["alone"]), (3, 0, 1, 2, 0))
        self.assertEqual(len(r["new"]), TOGETHER - 2)
        self.assertIn(OTHER_INPUT, r["new"])
        # The address the sweeps pay is not an input: it is ADR-0109's to name, not this tool's.
        self.assertNotIn(C, r["new"])
        self.assertFalse({A, B} & r["new"])
        self.assertTrue(st.built(r))

    def test_one_labelled_address_names_nothing(self):
        # Were A mislabelled, every address spent with it would take the wrong name.
        _, results, _ = self.run_tool(self.folder({"x": pack("x", [("OkLink.com", [A])])}))
        r = results["OkLink.com"]
        self.assertEqual((r["new"], r["groups"], r["alone"]), (set(), 0, 1))
        # An address emptied alone has nothing spent with it.
        _, results, _ = self.run_tool(self.folder({"x": pack("x", [("Cash App", [LONE])])}))
        self.assertEqual(results["Cash App"]["new"], set())
        # Two labels in two groups that share no input do not confirm each other.
        _, results, _ = self.run_tool(self.folder({"x": pack("x", [("OkLink.com", [A, SOLO])])}))
        self.assertEqual((results["OkLink.com"]["new"], results["OkLink.com"]["alone"]), (set(), 2))

    def test_a_second_label_from_an_address_set_counts(self):
        program = bitcoin_program(B)[1]
        sets = ('\n[[set]]\nentity = "OKLink"\nchain = "bitcoin"\nform = "p2pkh"\nfile = "s.bin"\n'
                'count = 1\nsha3_256 = "x"\n')
        # B is in another pack's set, under another spelling of the name.
        folder = self.folder({"x": pack("x", [("OkLink.com", [A])]),
                              "y": pack("y", [], confidence="low", sets=sets)}, files={"s.bin": program})
        _, results, _ = self.run_tool(folder)
        self.assertEqual(len(results["OkLink.com"]["new"]), TOGETHER - 2)
        # The same set under another owner's name refuses the transactions that spend B.
        folder = self.folder({"x": pack("x", [("OkLink.com", [A])]),
                              "y": pack("y", [], confidence="low", sets=sets.replace("OKLink", "Somebody Else"))},
                             files={"s.bin": program})
        _, results, _ = self.run_tool(folder)
        self.assertEqual((results["OkLink.com"]["refused"], results["OkLink.com"]["new"]), (3, set()))

    def test_a_low_label_or_another_kind_of_service_anchors_nothing(self):
        _, results, _ = self.run_tool(self.folder({"x": pack("x", [("OkLink.com", [A, B])], confidence="low")}))
        self.assertEqual(results, {})
        _, results, _ = self.run_tool(self.folder({"x": pack("x", [("Some mixer", [A, B])], category="mixer")}))
        self.assertEqual(results, {})

    def test_a_transaction_with_another_owners_label_is_refused(self):
        folder = self.folder({"x": pack("x", [("OkLink.com", [A, B])]),
                              "y": pack("y", [("Somebody Else", [OTHER_INPUT])], category="gambling")})
        _, results, _ = self.run_tool(folder)
        r = results["OkLink.com"]
        self.assertEqual((r["used"], r["refused"]), (1, 2))
        # What the one transaction left spends is found, but two refused of three leave the exchange out.
        self.assertEqual(len(r["new"]), 2)
        self.assertFalse(st.built(r))
        r = dict(r, used=sw_used(st.REFUSED_ONE_IN, 2), refused=2)
        self.assertTrue(st.built(r))
        r["refused"] = 3
        self.assertFalse(st.built(r))

    def test_labelled_addresses_of_two_exchanges_in_one_transaction_name_nothing(self):
        folder = self.folder({"x": pack("x", [("OkLink.com", [A]), ("Another Exchange", [B])])})
        _, results, mixed = self.run_tool(folder)
        self.assertEqual(mixed, 3)
        self.assertEqual(results, {})

    def test_the_pack_and_its_sets_are_written_and_a_second_run_is_the_same(self):
        folder = self.folder({"x": pack("x", [("OkLink.com", [A, B])])})
        anchors, results, mixed = self.run_tool(folder)
        kept, total = st.write(results, mixed, anchors, folder.path, "2026-12-23")
        self.assertEqual((sorted(kept), total), (["OkLink.com"], TOGETHER - 2))
        path = os.path.join(folder.path, st.PACK_ID + ".toml")
        with open(path, "rb") as f:
            first = f.read()
        d = tomllib.loads(first.decode())
        self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"], d["pack"]["category"]),
                         ("derived", "medium", "exchange"))
        self.assertIn("Inferred", d["pack"]["caution"])
        self.assertEqual(len(d["set"]), 1)
        s = d["set"][0]
        self.assertEqual((s["entity"], s["form"], s["count"]), ("OkLink.com", "p2pkh", TOGETHER - 2))
        with open(os.path.join(folder.path, "sets", s["file"]), "rb") as f:
            data = f.read()
        records = [data[i:i + 20] for i in range(0, len(data), 20)]
        self.assertEqual(records, sorted(set(records)))
        self.assertEqual(len(records), s["count"])
        self.assertEqual(hashlib.sha3_256(data).hexdigest(), s["sha3_256"])
        self.assertIn(bitcoin_program(OTHER_INPUT)[1], records)
        self.assertNotIn(bitcoin_program(A)[1], records)
        # The tool does not read its own sets as labels: a second run finds the same.
        anchors, results, mixed = self.run_tool(folder)
        st.write(results, mixed, anchors, folder.path, "2026-12-23")
        with open(path, "rb") as f:
            self.assertEqual(f.read(), first)

    def test_an_exchange_left_out_leaves_no_set_file_behind(self):
        folder = self.folder({"x": pack("x", [("OkLink.com", [A, B])])})
        anchors, results, mixed = self.run_tool(folder)
        st.write(results, mixed, anchors, folder.path, "2026-12-23")
        results["OkLink.com"]["refused"] = 5
        kept, total = st.write(results, mixed, anchors, folder.path, "2026-12-23")
        self.assertEqual((kept, total), ({}, 0))
        self.assertEqual([n for n in os.listdir(os.path.join(folder.path, "sets"))
                          if n.startswith(st.PACK_ID)], [])


def sw_used(one_in, refused):
    """The fewest used transactions that still carry `refused` refused ones."""
    return refused * one_in - refused


if __name__ == "__main__":
    unittest.main()
