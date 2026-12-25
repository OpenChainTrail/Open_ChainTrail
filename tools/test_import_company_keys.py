#!/usr/bin/env python3
"""Tests of tools/import_company_keys.py on a few made-up rows in the form of the count's file, and of the
pack it wrote (data/labels/company-keys.toml).
Run: python3 -B tools/test_import_company_keys.py"""

import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_company_keys as ck  # noqa: E402

PACKS = os.path.join(os.path.dirname(HERE), "data", "labels")


def key(n, names="BitMEX", needs="3 of 4", seen=1000, named=900):
    return {
        "x": f"{n:064X}",
        "key": f"03{n:064X}",
        "addresses_seen": seen,
        "needs": needs,
        "named_addresses": named,
        "names": names,
        "example": "3BMEXYy8tYX3UNtGUMZhsP7PHVYHJKrGAq",
    }


class CompanyKeys(unittest.TestCase):
    def test_a_companys_keys_stand_in_one_row_and_unnamed_keys_in_none(self):
        found = ck.rows([key(2), key(1), key(3, None), key(4, "Roobet", "2 of 2", 5000)])
        self.assertEqual([(r["name"], [int(k, 16) for k in r["keys"]]) for r in found], [("Roobet", [4]), ("BitMEX", [1, 2])])
        self.assertEqual((found[1]["needs"], found[1]["of"]), (3, 4))

    def test_a_key_the_others_can_do_without_is_said(self):
        two_of_two, two_of_three = ck.rows([key(1, "Roobet", "2 of 2", 5000), key(2, "bitFlyer", "2 of 3")])
        self.assertTrue(ck.needed(two_of_two))
        self.assertFalse(ck.needed(two_of_three))

    def test_a_row_that_cannot_be_right_stops_the_run(self):
        for bad in [
            {"x": "12ab"},
            {"key": "03" + "0" * 64},
            {"needs": "3 of 2"},
            {"needs": "all"},
            {"named_addresses": ck.MIN_NAMED - 1},
            {"named_addresses": 1001},
            {"names": "Somebody"},
            {"names": "BitMEX / Roobet"},
        ]:
            with self.assertRaises(ValueError, msg=bad):
                ck.rows([{**key(1), **bad}])
        with self.assertRaisesRegex(ValueError, "do not stand in the same addresses"):
            ck.rows([key(1), key(2, seen=999)])
        with self.assertRaisesRegex(ValueError, "a key of two companies"):
            ck.rows([key(1), key(1, "Roobet")])

    def test_the_pack_names_nobody_and_says_what_it_rests_on(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            ck.write(ck.rows([key(1), key(2)]), "2026-12-24", d)
            with open(os.path.join(d, "company-keys.toml"), "rb") as f:
                pack = tomllib.load(f)
            with open(os.path.join(d, "SOURCES.md"), encoding="utf-8") as f:
                sources = f.read()
        self.assertEqual(set(pack), {"pack", "key"})
        self.assertEqual(set(pack["key"][0]), {"keys", "needs", "of", "named_by", "addresses", "named", "example"})
        head = pack["pack"]
        self.assertEqual((head["basis"], head["confidence"], head["category"]), ("derived", "medium", "unknown_service"))
        self.assertIn("The service has not confirmed", head["caution"])
        self.assertIn("2 keys of 1 companies, seen in 1000 addresses", head["description"])
        self.assertIn(ck.TOOL, sources)

    def test_the_built_in_pack_is_what_the_tool_writes(self):
        with open(os.path.join(PACKS, "company-keys.toml"), "rb") as f:
            rows = tomllib.load(f)["key"]
        self.assertEqual(sorted(r["named_by"] for r in rows), sorted(ck.NAMED_BY.values()))
        self.assertEqual(sum(len(r["keys"]) for r in rows), 9)


if __name__ == "__main__":
    unittest.main()
