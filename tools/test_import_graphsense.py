#!/usr/bin/env python3
"""Tests of tools/import_graphsense.py on a small tag pack written by the test (no GraphSense
checkout needed). Run: python3 -B tools/test_import_graphsense.py"""

import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
try:
    import import_graphsense as ig  # noqa: E402  (needs PyYAML)
except ImportError:  # pragma: no cover
    ig = None

KEPT = "0xdac17f958d2ee523a2206206994597c13d831ec7"
DROPPED = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48"

PACK = f"""title: test pack
creator: test
source: https://example.org/list
confidence: ledger_immanent
currency: ETH
label: Example exchange
tags:
  - address: "{KEPT}"
  - address: "{DROPPED}"
  - address: "{DROPPED}"
"""


@unittest.skipIf(ig is None, "PyYAML is not installed")
class Main(unittest.TestCase):
    def setUp(self):
        self.gs = tempfile.mkdtemp()
        self.out = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.gs, "packs"))
        self.write_tags(PACK)
        with open(os.path.join(self.out, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Label sources\n")
        self.saved = (ig.PACKS, sys.argv)
        sys.argv = ["import_graphsense.py", self.gs, self.out]

    def tearDown(self):
        ig.PACKS, sys.argv = self.saved
        shutil.rmtree(self.gs)
        shutil.rmtree(self.out)

    def write_tags(self, text):
        with open(os.path.join(self.gs, "packs", "test.yaml"), "w", encoding="utf-8") as f:
            f.write(text)

    def pack(self):
        return os.path.join(self.out, "gs-test.toml")

    def test_a_drop_is_matched_by_address_not_by_tag_count(self):
        # Two drops, one of which no tag names any more; the other is named by two tags.
        ig.PACKS = [dict(file="test.yaml", id="gs-test", drop={
            DROPPED: "reviewed", "0x0000000000000000000000000000000000000001": "gone"})]
        with self.assertRaises(SystemExit):
            ig.main()
        self.assertFalse(os.path.exists(self.pack()))  # checked before the pack is written

    def test_a_matching_drop_writes_the_pack_without_it(self):
        ig.PACKS = [dict(file="test.yaml", id="gs-test", drop={DROPPED: "reviewed"})]
        ig.main()
        with open(self.pack(), encoding="utf-8") as f:
            text = f.read()
        self.assertIn(KEPT, text)
        self.assertNotIn(DROPPED, text)

    def test_an_emptied_tag_pack_never_leaves_its_old_pack_unlisted(self):
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        ig.main()
        self.write_tags(PACK.replace("currency: ETH", "currency: XMR"))
        with self.assertRaises(SystemExit):
            ig.main()
        self.assertTrue(os.path.exists(self.pack()))
        os.remove(self.pack())
        ig.main()  # no old pack: nothing to decide, the tag pack is skipped
        self.assertFalse(os.path.exists(self.pack()))


if __name__ == "__main__":
    unittest.main()
