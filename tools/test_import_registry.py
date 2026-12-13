#!/usr/bin/env python3
"""Tests of tools/import_registry.py on a few real entries of Ledger's clear-signing registry
(tools/fixtures/registry). Run: python3 -B tools/test_import_registry.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_registry as ir  # noqa: E402

CLONE = os.path.join(HERE, "fixtures", "registry")


class Registry(unittest.TestCase):
    def test_only_listed_projects_contracts_with_an_owner_are_taken(self):
        rows, skipped = ir.read_registry(CLONE)
        taken = {(folder, chain) for folder, _f, chain, _a, _n, _o in rows}
        self.assertEqual(taken, {("railgun", "ethereum"), ("kiln", "ethereum"), ("morpho", "base")})
        self.assertEqual(skipped.get("blur"), 1)  # a project this tool does not place
        self.assertEqual(skipped.get("kiln (no owner stated)"), 1)
        self.assertNotIn("circle", skipped)  # an eip712 entry is not a contract description
        self.assertTrue(all(a.startswith("0x") and len(a) == 42 for _f, _x, _c, a, _n, _o in rows))

    def test_pack_carries_category_role_and_owner(self):
        out = tempfile.mkdtemp()
        try:
            rows, _ = ir.read_registry(CLONE)
            seen = ir.build(rows, "c" * 40, "2026-12-10", out)
            with open(os.path.join(out, "ledger-clear-signing.toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual(d["pack"]["basis"], "third_party")
            self.assertEqual(d["pack"]["confidence"], "medium")
            self.assertEqual(d["pack"]["licence"], "CC0-1.0")
            groups = {g["entity"]: g for g in d["group"]}
            self.assertEqual(groups["RAILGUN"]["category"], "mixer")
            self.assertEqual(groups["RAILGUN"]["role"], "RAILGUN Smart Wallet")
            self.assertNotIn("category", groups["Kiln"])  # the pack's default, defi
            self.assertIn("owner per the registry: 9Summits", groups["Morpho"]["role"])
            self.assertEqual(len(seen), 3)
        finally:
            shutil.rmtree(out)

    def test_one_address_under_two_entities_is_refused(self):
        rows, _ = ir.read_registry(CLONE)
        folder, file, chain, address, name, owner = rows[0]
        other = next(f for f in ir.PROJECTS if ir.PROJECTS[f][0] != ir.PROJECTS[folder][0])
        out = tempfile.mkdtemp()
        try:
            with self.assertRaises(ValueError):
                ir.build(rows + [(other, file, chain, address, name, owner)], "c" * 40, "2026-12-10", out)
        finally:
            shutil.rmtree(out)

    def test_every_category_is_one_the_app_knows(self):
        known = {"defi", "dex", "bridge", "swap_service", "mixer"}
        self.assertTrue({c for _e, c in ir.PROJECTS.values()} <= known)


if __name__ == "__main__":
    unittest.main()
