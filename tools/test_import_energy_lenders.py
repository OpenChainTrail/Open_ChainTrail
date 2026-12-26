#!/usr/bin/env python3
"""Tests of tools/import_energy_lenders.py on a few rows in the form of the study's table, and of the pack it wrote
(data/labels/energy-lenders.toml).
Run: python3 -B tools/test_import_energy_lenders.py"""

import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_energy_lenders as el  # noqa: E402

PACKS = os.path.join(os.path.dirname(HERE), "data", "labels")
A = "TSCsF4wVuwvYKfVtTnzsTrfjRYs2m11rAy"
B = "TYevfS3BsQXj3LhpEs7wtju9JNVKnwmjU6"


def row(address=A, name="HTX", **more):
    return {
        "address": address,
        "name": name,
        "served_that_pay_usdt": 1000,
        "pay_only_company_wallets": 999,
        "share": 0.999,
        "periods_seen": 8,
        "first_seen": "2026-04-20",
        "last_seen": "2026-12-23",
        "verdict": "keep",
        **more,
    }


def rows(*rs, named=None):
    return el.rows({"rows": list(rs)}, {A: {"Huobi (HTX)"}, B: {"XT.com"}} if named is None else named)


class EnergyLenders(unittest.TestCase):
    def test_a_lender_is_taken_with_the_name_its_own_label_has(self):
        found, left = rows(row(), row(B, "XT.com", verdict="may be added"))
        self.assertEqual([r["name"] for r in found], ["Huobi (HTX)", "XT.com"])
        self.assertEqual((found[0]["periods"], found[0]["addresses"], left), (8, 1000, []))

    def test_one_judged_out_or_not_named_by_a_label_is_left_out(self):
        for r, named, why in [
            (row(verdict="out"), None, "verdict"),
            (row(verdict="leave out: close to the line"), None, "verdict"),
            (row(), {}, "no label"),
            (row(), {A: {"OKX"}}, "labelled OKX"),
            (row(), {A: {"OKX", "Huobi (HTX)"}}, "labelled Huobi (HTX), OKX"),
        ]:
            found, left = rows(r, named=named)
            self.assertEqual(found, [])
            self.assertIn(why, left[0][2])

    def test_a_row_that_cannot_be_right_stops_the_run(self):
        for bad in [
            {"address": A[:-1] + "z"},
            {"first_seen": "2026-12-24"},
            {"last_seen": "today"},
            {"periods_seen": 0},
            {"pay_only_company_wallets": 1001},
            {"pay_only_company_wallets": 949},
        ]:
            with self.assertRaises(ValueError, msg=bad):
                rows(row(**bad))
        with self.assertRaisesRegex(ValueError, "twice"):
            rows(row(), row())

    def test_a_weak_label_names_no_lender(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "p.toml"), "w", encoding="utf-8") as f:
                f.write(f'[pack]\nconfidence = "medium"\n[[group]]\nentity = "X"\ntron = ["{A}"]\n'
                        f'[[group]]\nentity = "Y"\nconfidence = "low"\ntron = ["{A}", "{B}"]\n')
            self.assertEqual(el.labels(d), {A: {"X"}})

    def test_the_built_in_pack_labels_nothing_and_every_lender_has_one_name(self):
        with open(os.path.join(PACKS, "energy-lenders.toml"), "rb") as f:
            pack = tomllib.load(f)
        self.assertEqual(set(pack), {"pack", "lender"})
        self.assertEqual(set(pack["lender"][0]), {"address", "first", "last", "periods", "addresses"})
        named = el.labels(PACKS)
        for r in pack["lender"]:
            self.assertEqual(len(named.get(r["address"], ())), 1, r["address"])


if __name__ == "__main__":
    unittest.main()
