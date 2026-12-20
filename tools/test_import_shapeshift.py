#!/usr/bin/env python3
"""Tests of tools/import_shapeshift.py on the real treasury file of shapeshift/web (MIT, commit 2ce8f18
of 2026-12-18; tools/fixtures/shapeshift/treasury.ts).
Run: python3 -B tools/test_import_shapeshift.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_shapeshift as ss  # noqa: E402

with open(os.path.join(HERE, "fixtures", "shapeshift", "treasury.ts"), encoding="utf-8") as _f:
    TEXT = _f.read()


class ShapeShift(unittest.TestCase):
    def test_the_treasuries_on_our_chains_and_no_other(self):
        rows = ss.parse(TEXT)
        self.assertEqual(rows, [
            ("ethereum", "0x90a48d5cf7343b08da12e067680b4c6dbfe551be"),
            ("optimism", "0x6268d07327f4fb7380732dc6d63d95f88c0e083b"),
            ("arbitrum", "0x38276553f8fbf2a027d901f8be45f00373d8dd48"),
            ("base", "0x9c9aa90363630d4ab1d9dbf416cc3bbc8d3ed502"),
            ("bitcoin", "bc1q9xrjfet2a05r3jvsxx66rru7pysevk5dvqasdw9eeea3rfqlk33qr4hghh"),
        ])
        # The file's treasuries on chains the app does not read (Polygon, the shared one of the newer chains).
        taken = {a for _c, a in rows}
        self.assertNotIn("0xb5f944600785724e31edb90f9dfa16dbf01af000", taken)
        self.assertNotIn("0xf5aa59151be6515c4ca68a0282cf68b3ea4846fc", taken)

    def test_another_shape_or_a_wrong_address_stops_the_run(self):
        for changed in (
            TEXT.replace("DAO_TREASURY_BASE =", "DAO_TREASURY_BASE_MAINNET ="),  # a constant renamed
            TEXT.replace("0x6268d07327f4fb7380732dc6d63d95F88c0E083b",
                         "0x6268d07327f4fb7380732dc6d63d95F88c0E083B"),  # fails EIP-55
            TEXT.replace("r4hghh'", "r4hghg'"),  # fails Bech32
            TEXT.replace("ShapeShift DAO Treasury", "fee receivers"),  # not the file expected
            TEXT + "\nexport const DAO_TREASURY_BITCOIN = 'bc1q9xrjfet2a05r3jvsxx66rru7pysevk5dvqasdw9eeea3rfqlk33qr4hghh'\n",
        ):
            with self.assertRaises(ValueError):
                ss.parse(changed)

    def test_pack_and_sources(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            ss.write(ss.parse(TEXT), "2ce8f18dce5098bfaa081ebae25decd9710b416f", "2026-12-18", out)
            with open(os.path.join(out, "shapeshift-dao-treasury.toml"), "rb") as f:
                pack = tomllib.load(f)
            p = pack["pack"]
            # The DAO's own statement, and not an exchange: a caution says what the label does not establish.
            self.assertEqual((p["category"], p["confidence"], p["basis"]), ("defi", "high", "entity_published"))
            self.assertIn("not the ShapeShift exchange", p["caution"])
            self.assertIn("/blob/2ce8f18dce5098bfaa081ebae25decd9710b416f/packages/utils/src/treasury.ts", p["source"])
            self.assertEqual(len(pack["group"]), 5)
            self.assertEqual({g["entity"] for g in pack["group"]}, {"ShapeShift DAO (treasury)"})
            self.assertEqual(sum(len(g.get(c, [])) for g in pack["group"]
                                 for c in ("ethereum", "optimism", "arbitrum", "base", "bitcoin")), 5)
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                sources = f.read()
            self.assertIn("5 addresses (4 multisig contracts", sources)
            self.assertTrue(sources.startswith("# Sources\n"))
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
