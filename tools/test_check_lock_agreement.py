#!/usr/bin/env python3
"""Tests of tools/check_lock_agreement.py on small lockfiles.
Run: python3 -B tools/test_check_lock_agreement.py"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_lock_agreement as cla  # noqa: E402


def pkg(name, version, *deps):
    return {"name": name, "version": version, "dependencies": list(deps)}


ROOT = [
    pkg("ct-core", "0.5.0", "idna"),
    pkg("idna", "1.1.0", "idna_adapter"),
    pkg("idna_adapter", "1.2.1", "icu"),
    pkg("icu", "2.1.1"),
]


class Agreement(unittest.TestCase):
    def test_the_same_resolution_agrees(self):
        self.assertEqual(cla.disagreements(ROOT, ROOT), [])

    def test_a_dependency_at_another_version_is_named(self):
        shell = [
            pkg("ct-core", "0.5.0", "idna"),
            pkg("idna", "1.1.0", "idna_adapter"),
            pkg("idna_adapter", "1.2.2", "icu"),
            pkg("icu", "2.4.0"),
            pkg("tauri", "2.0.0", "icu"),
        ]
        self.assertEqual(cla.disagreements(ROOT, shell), [("idna 1.1.0", "idna_adapter", ["1.2.1"], ["1.2.2"])])

    def test_tauri_only_packages_and_added_features_are_not_compared(self):
        shell = ROOT + [
            pkg("tauri", "2.0.0", "base64 0.21.7"),
            pkg("base64", "0.21.7"),
            pkg("futures-io", "0.3.34"),
        ]
        # A feature the shell turns on adds a dependency the root lock does not list.
        shell[1] = pkg("idna", "1.1.0", "idna_adapter", "futures-io")
        self.assertEqual(cla.disagreements(ROOT, shell), [])

    def test_two_versions_of_a_name_are_told_apart(self):
        root = [pkg("ct-a", "0.5.0", "syn 2.0.1"), pkg("syn", "2.0.1"), pkg("syn", "1.0.9")]
        shell = [pkg("ct-a", "0.5.0", "syn 1.0.9"), pkg("syn", "2.0.1"), pkg("syn", "1.0.9")]
        self.assertEqual(cla.disagreements(root, shell), [("ct-a 0.5.0", "syn", ["2.0.1"], ["1.0.9"])])


if __name__ == "__main__":
    unittest.main()
