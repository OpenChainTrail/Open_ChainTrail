#!/usr/bin/env python3
"""Tests of tools/import_change_addresses.py on made-up counts, and of the pack it wrote from the stored ones.
Run: python3 -B tools/test_import_change_addresses.py"""

import json
import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_change_addresses as ca  # noqa: E402

PACKS = os.path.join(os.path.dirname(HERE), "data", "labels")
COUNTS = os.path.join(HERE, "fixtures", "change_addresses", "counts.json")
A = "1ArG3JwEbF4WrCiEnXQXUAgQumAVzqnQHD"


def row(**over):
    return {"address": A, "name": "Changelly", "paid": 20, "left_over": 10, "named": 10, "other": 0, "paid_back": 10, **over}


class ChangeAddresses(unittest.TestCase):
    def test_an_address_exactly_on_every_line_is_taken_and_one_under_any_is_not(self):
        self.assertEqual(len(ca.rows([row()])), 1)
        for under in [
            {"paid": 19},
            {"left_over": 9, "named": 9},
            {"paid": 21},
            {"paid_back": 9},
            {"named": 9},
            {"left_over": 20, "other": 1},
        ]:
            self.assertEqual(ca.rows([row(**under)]), [], under)
        self.assertEqual(len(ca.rows([row(paid=101, left_over=101, named=100, other=1, paid_back=51)])), 1)

    def test_a_count_that_cannot_be_right_stops_the_run(self):
        for bad in [{"left_over": 21}, {"named": 11}, {"paid": -1}, {"paid": 20.0}, {"address": A[:-1] + "E"}, {"address": " " + A}]:
            with self.assertRaises(ValueError, msg=bad):
                ca.rows([row(**bad)])
        with self.assertRaisesRegex(ValueError, "stands twice"):
            ca.rows([row(), row()])

    def test_the_built_in_pack_is_what_the_tool_writes_and_it_names_nobody(self):
        with open(COUNTS, encoding="utf-8") as f:
            data = json.load(f)
        found = ca.rows(data)
        left = {r["name"] for r in data} - {r["name"] for r in found}
        self.assertEqual(left, {"SimpleCoin", "Bitcoin Exchange Thailand (BX.in.th)", "n.exchange", "NEAR Intents"})
        with open(os.path.join(PACKS, "change-addresses.toml"), encoding="utf-8") as f:
            text = f.read()
        pack = tomllib.loads(text)
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            ca.write(found, pack["pack"]["as_of"], d)
            with open(os.path.join(d, "change-addresses.toml"), encoding="utf-8") as f:
                self.assertEqual(f.read(), text)
        self.assertEqual(set(pack), {"pack", "change"})
        self.assertEqual(set(pack["change"][0]), {"address", "paid", "left_over", "paid_back", "named"})
        self.assertIn(A, {r["address"] for r in pack["change"]})
        self.assertIn("has not confirmed it", pack["pack"]["caution"])


if __name__ == "__main__":
    unittest.main()
