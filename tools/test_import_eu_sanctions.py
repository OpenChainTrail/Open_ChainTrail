#!/usr/bin/env python3
"""Tests of tools/import_eu_sanctions.py on a cut of the EU's real consolidated list of 2026-12-10
(tools/fixtures/eu_sanctions: the two entries that name a crypto address and two entities that name
none). Run: python3 -B tools/test_import_eu_sanctions.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_eu_sanctions as eu  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "eu_sanctions", "eu.xml")


class EuSanctions(unittest.TestCase):
    def test_the_list_as_published(self):
        rows, left_out, as_of = eu.read(FIXTURE, min_entities=1)
        self.assertEqual(as_of, "2026-12-10")
        by_id = {r["id"]: r for r in rows}
        self.assertEqual(sorted(by_id), ["EU.12747.39", "EU.13770.38"])
        garantex = by_id["EU.12747.39"]
        self.assertEqual((garantex["name"], garantex["kind"], garantex["designated"], garantex["programme"]),
                         ("Garantex", "Entity", "2025-02-24", "UKR"))
        self.assertEqual(garantex["addresses"], [
            ("ethereum", "0x002471b8a185f9980708d0eaec5b289714f56f8d"),
            ("bitcoin", "bc1qwtz3zv95x2flu4w26kgfepf529z50r2sqc5zml"),
            ("bitcoin", "bc1qwxqxd25yk2dtw2ml04vxj9atq3huv4rdytf6vt"),
            ("bitcoin", "3My1ffQr5qQzmq4aBFgRqwRYqfB5zPAt8t"),
            ("tron", "TA1hsikRfsgGiW9nEBpT4tEXEySTNYLr2d"),
        ])
        # Grinex's third address is printed over two lines; joined, it passes Tron's checksum.
        self.assertEqual(by_id["EU.13770.38"]["addresses"], [
            ("tron", "TEcuHDQthTmULe8fFLUccBPpjfXaTmJuuD"),
            ("tron", "TNZxGWCwvsHr6JxQxzoeDXV597Yf7Zb7nV"),
            ("tron", "TC8axQvzJEVR3NKN6mZnJtGy7537GEmh38"),
        ])
        # The remark gives one more EVM address under "BSC": a chain the app does not read.
        self.assertEqual(left_out, ["0x3051ca7cb7f6c599fa2f27385ad75010cf0f2bbf"])

    def test_a_short_file_is_refused(self):
        with self.assertRaises(ValueError):
            eu.read(FIXTURE)

    def test_pack_and_sources(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            rows, left_out, as_of = eu.read(FIXTURE, min_entities=1)
            eu.write(rows, left_out, as_of, out)
            with open(os.path.join(out, "eu-sanctions.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual((pack["pack"]["category"], pack["pack"]["basis"]), ("sanctioned", "official_act"))
            self.assertEqual([g["entity"] for g in pack["group"]], ["Garantex", "Grinex"])
            self.assertEqual(pack["group"][0]["note"].split("; ")[1], "Entity")
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("8 addresses (3 Bitcoin, 1 Ethereum, 4 Tron) of 2 entries", f.read())
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
