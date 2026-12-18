#!/usr/bin/env python3
"""Tests of tools/check_licences.py's `allowed()` on SPDX expressions (ADR-0007).
Run: python3 -B tools/test_check_licences.py"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_licences as cl  # noqa: E402


class Allowed(unittest.TestCase):
    def test_single_licences(self):
        self.assertTrue(cl.allowed("MIT"))
        self.assertTrue(cl.allowed("Apache-2.0 WITH LLVM-exception"))
        self.assertFalse(cl.allowed("GPL-3.0-only"))
        self.assertFalse(cl.allowed("MPL-2.0"))
        self.assertFalse(cl.allowed(""))  # no licence stated

    def test_or_needs_one_allowed_option(self):
        self.assertTrue(cl.allowed("MIT OR Apache-2.0"))
        self.assertTrue(cl.allowed("GPL-2.0 OR MIT"))
        self.assertTrue(cl.allowed("MIT/Apache-2.0"))  # the old slash form
        self.assertFalse(cl.allowed("GPL-2.0 OR LGPL-2.1"))

    def test_and_needs_every_term_allowed(self):
        self.assertTrue(cl.allowed("MIT AND BSD-3-Clause"))
        self.assertFalse(cl.allowed("MIT AND GPL-3.0"))
        self.assertFalse(cl.allowed("GPL-3.0 AND MIT"))

    def test_parentheses(self):
        self.assertTrue(cl.allowed("(MIT OR Apache-2.0) AND Unicode-3.0"))
        self.assertTrue(cl.allowed("Unicode-3.0 AND (MIT OR Apache-2.0)"))
        self.assertTrue(cl.allowed("(Apache-2.0 OR MIT) AND (BSD-3-Clause OR GPL-2.0)"))
        self.assertFalse(cl.allowed("(MIT OR Apache-2.0) AND (GPL-2.0 OR LGPL-2.1)"))

    def test_an_or_around_an_and_group_is_judged_strictly(self):
        # Pinned as it is today, on the safe side: "MIT OR (Apache-2.0 AND GPL-3.0)" would be
        # allowed under MIT alone, but the term split refuses it, so such a crate needs a person.
        self.assertFalse(cl.allowed("MIT OR (Apache-2.0 AND GPL-3.0)"))

    def test_allow_extends_the_list(self):
        saved = set(cl.ALLOWED)
        try:
            cl.ALLOWED.add("MPL-2.0")
            self.assertTrue(cl.allowed("MPL-2.0"))
        finally:
            cl.ALLOWED.clear()
            cl.ALLOWED.update(saved)


if __name__ == "__main__":
    unittest.main()
