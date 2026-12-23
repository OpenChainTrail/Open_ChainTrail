#!/usr/bin/env python3
"""Tests of tools/import_shapeshift_deposits.py on seven real rows of the data set and two real
answers of mempool.space cut to the fields read (tools/fixtures/shapeshift_deposits).

Run: python3 -B tools/test_import_shapeshift_deposits.py"""

import json
import os
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_shapeshift_deposits as shapeshift  # noqa: E402

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "shapeshift_deposits")
CLONE = os.path.join(HERE, "clone")
LEDGER = os.path.join(HERE, "ledger")
WITH_OTHERS = "33FQNCG3xKT2C48e7UKqbvqHpX8JF4fWnA"
ALONE = "33wGVGJxEyugiDFSenb4fPqduyhLZyz1ku"
TWICE = "3Df35zxhp9DckjsfnsSH2DcQXdKXDgWJmQ"


def rows():
    with open(os.path.join(CLONE, shapeshift.FILE), encoding="utf-8") as f:
        return shapeshift.read(f.read())


class Import(unittest.TestCase):
    def test_rows_give_the_address_the_transaction_and_the_amount_in_satoshi(self):
        got = rows()
        self.assertEqual(len(got), 7)
        self.assertIn((WITH_OTHERS, "f426c35e" + got[4][1][8:], 4640462), got)
        self.assertEqual(got[5][2], 2732800)

    def test_another_layout_of_the_file_fails(self):
        with self.assertRaises(ValueError):
            shapeshift.read(json.dumps({"schema": {"fields": [{"name": "address"}]}, "data": []}))

    def test_an_address_is_taken_once_and_a_bad_one_counted(self):
        got = rows() + [("3Df35zxhp9DckjsfnsSH2DcQXdKXDgWJmX", "00", 1)]
        addresses, counts = shapeshift.select(got)
        self.assertEqual(counts, {"rows": 8, "taken": 6, "invalid": 1, "repeated": 1, "labelled_elsewhere": 0,
                                  "same": 0, "other": 0})
        self.assertEqual(addresses, sorted(set(a for a, _, _ in rows())))
        self.assertEqual(addresses.count(TWICE), 1)

    def test_an_address_another_pack_labels_is_left_out_and_the_names_compared(self):
        listed = {("bitcoin", WITH_OTHERS): {"ShapeShift 3"}, ("bitcoin", ALONE): {"Kraken"}}
        addresses, counts = shapeshift.select(rows(), listed)
        self.assertNotIn(WITH_OTHERS, addresses)
        self.assertNotIn(ALONE, addresses)
        self.assertEqual((counts["labelled_elsewhere"], counts["same"], counts["other"]), (2, 1, 1))

    def test_the_ledger_sample_counts_what_the_saved_answers_show(self):
        def never(url):
            raise AssertionError("no request without --fetch")
        total = shapeshift.check(rows(), LEDGER, fetch=0, get=never)
        self.assertEqual(total, {"addresses": 2, "amount": 2, "paid_once_spent_once": 2, "spent_with_others": 1,
                                 "others": total["others"], "others_known": 1})
        self.assertGreaterEqual(total["others"], 1)

    def test_a_wrong_amount_or_transaction_is_not_counted_as_matching(self):
        with open(os.path.join(LEDGER, ALONE + ".json"), encoding="utf-8") as f:
            txs = json.load(f)
        by = {a: (t, s) for a, t, s in rows()}
        txid, sats = by[ALONE]
        known = set(by)
        self.assertTrue(shapeshift.check_one(ALONE, txid, sats, txs, known)["amount"])
        self.assertFalse(shapeshift.check_one(ALONE, txid, sats + 1, txs, known)["amount"])
        self.assertFalse(shapeshift.check_one(ALONE, "00" * 32, sats, txs, known)["amount"])

    def test_fetch_reads_only_what_is_not_saved_and_stops_at_the_number_asked(self):
        asked = []

        def get(url):
            asked.append(url)
            return b"[]"
        with tempfile.TemporaryDirectory() as d:
            total = shapeshift.check(rows(), d, fetch=2, get=get, pause=0)
            self.assertEqual(len(asked), 2)
            self.assertTrue(all(u.startswith("https://mempool.space/api/address/") for u in asked))
            self.assertEqual((total["addresses"], total["amount"]), (2, 0))
            shapeshift.check(rows(), d, fetch=1, get=get, pause=0)
            self.assertEqual(len(set(asked)), 3)

    def test_the_pack_is_medium_third_party_with_a_caution_and_its_counts(self):
        with tempfile.TemporaryDirectory() as out:
            os.makedirs(os.path.join(out, "sets"))
            own, shapeshift.MIN_ADDRESSES = shapeshift.MIN_ADDRESSES, 5
            try:
                counts = shapeshift.write(CLONE, out)
            finally:
                shapeshift.MIN_ADDRESSES = own
            with open(os.path.join(out, shapeshift.PACK + ".toml"), "rb") as f:
                pack = tomllib.load(f)
        self.assertEqual(counts["taken"], 6)
        p = pack["pack"]
        self.assertEqual((p["category"], p["confidence"], p["basis"]), ("swap_service", "medium", "third_party"))
        self.assertIn("not by ShapeShift", p["caution"])
        self.assertIn("states no licence", p["licence"])
        with open(shapeshift.SAMPLE, encoding="utf-8") as f:
            sample = json.load(f)
        self.assertIn(f"for {sample['addresses']:,} addresses drawn", p["description"])
        self.assertEqual(len(pack["group"]), 1)
        self.assertEqual(pack["group"][0]["entity"], "ShapeShift")
        self.assertEqual(len(pack["group"][0]["bitcoin"]), 6)

    def test_too_few_addresses_fail_and_leave_no_pack(self):
        with tempfile.TemporaryDirectory() as out:
            os.makedirs(os.path.join(out, "sets"))
            with self.assertRaises(ValueError):
                shapeshift.write(CLONE, out)
            self.assertEqual(os.listdir(out), ["sets"])


if __name__ == "__main__":
    unittest.main()
