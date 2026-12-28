#!/usr/bin/env python3
"""Tests of tools/plain_words.py: a label's shown texts name no source, the source's words are kept, and every built-in
pack has been through it (ADR-0169).
Run: python3 -B tools/test_plain_words.py"""

import os
import sys
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import plain_words as pw  # noqa: E402

PACKS = os.path.join(os.path.dirname(HERE), "data", "labels")
TAGS = '''[pack]
id = "etherscan-tags"
caution = "Etherscan, a block explorer, showed this name tag."

[[group]]
entity = "Binance"
role = "tagged \\"Binance 14\\" by Etherscan"
ethereum = ["0x00"]

[[group]]
entity = "Property in a US forfeiture notice (FBI, asset 26-FBI-004588)"
role = "named in an official forfeiture notice"
note = "Seen 2026-12-13."
'''


class PlainWords(unittest.TestCase):
    def test_the_shown_texts_name_no_source_and_the_record_does(self):
        text = pw.rewrite(TAGS)
        d = tomllib.loads(text)
        self.assertEqual(pw.said(text), [])
        self.assertEqual(d["pack"]["caution"], pw.TAG)
        self.assertIn("# In its source's words: Etherscan, a block explorer", text)
        first, second = d["group"]
        self.assertEqual((first["entity"], first["role"]), ("Binance", 'known as "Binance 14"'))
        self.assertEqual(first["note"], pw.KEEP + 'tagged "Binance 14" by Etherscan')
        self.assertEqual(first["ethereum"], ["0x00"])
        self.assertRegex(second["entity"], rf"^{pw.FORFEIT} \(2026, our no\. \d{{5}}\)$")
        self.assertTrue(second["note"].startswith("Seen 2026-12-13. "))

    def test_twice_changes_nothing(self):
        once = pw.rewrite(TAGS)
        self.assertEqual(pw.rewrite(once), once)

    def test_an_import_tool_finds_the_sources_words_again(self):
        old, new = (tomllib.loads(t)["group"] for t in (TAGS, pw.rewrite(TAGS)))
        self.assertEqual([pw.restore(g) for g in new], old)

    def test_two_forfeiture_cases_never_share_a_name(self):
        named = {}
        for pack in ("court-case-captions", "court-defendant-property", "forfeiture-notices"):
            with open(os.path.join(PACKS, f"{pack}.toml"), "rb") as f:
                for group in tomllib.load(f)["group"]:
                    if group["entity"].startswith(pw.FORFEIT):
                        named.setdefault(group["entity"], set()).add(pw.restore(group)["entity"])
        self.assertGreater(len(named), 60)
        self.assertEqual([old for old in named.values() if len(old) > 1], [])
        same = [pw._first(pw.ENTITIES, t) for t in ("Defendant property, D.D.C. 1:26-cv-01922",
                "Property in a US forfeiture notice (US Attorney's Offices, court case 1:26-CV-01922)")]
        self.assertEqual(same[0], same[1])

    def test_a_finding_stays(self):
        for key in ("matched-company-wallets", "gs-tornado-cash"):
            self.assertNotRegex(pw.CAUTIONS[key], pw.SOURCES)
        self.assertIn("sanctions list", pw.CAUTIONS["gs-tornado-cash"])
        for pack, text in pw.CAUTIONS.items():
            self.assertNotRegex(text, pw.SOURCES, pack)
        for _, text in pw.GROUP_CAUTIONS:
            self.assertNotRegex(text, pw.SOURCES)

    def test_a_deposit_address_is_still_worded_as_one(self):
        # crates/ct-labels reads this opening: it ends a trace at the service (ADR-0165).
        self.assertEqual(pw._first(pw.ROLES, 'deposit address of a customer, tagged "X" by Etherscan'),
                         'deposit address of a customer, known as "X"')
        self.assertFalse(pw._first(pw.ROLES, "address OKX lists as its own, holding under 10,000 USDT when listed "
                                             "(a customer deposit address, as a rule)").startswith("deposit"))

    def test_every_built_in_pack_has_been_through_it(self):
        self.assertEqual(pw.check(PACKS), [])
        for name in os.listdir(PACKS):
            if name.endswith(".toml"):
                with open(os.path.join(PACKS, name), encoding="utf-8") as f:
                    text = f.read()
                self.assertEqual(pw.rewrite(text), text, f"{name}: run tools/plain_words.py")


if __name__ == "__main__":
    unittest.main()
