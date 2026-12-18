#!/usr/bin/env python3
"""Tests of tools/import_official.py's chain-check plumbing, offline (stubbed node answers).
Run: python3 -B tools/test_import_official.py"""

import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_official as official  # noqa: E402

ADDRESS = "0xdac17f958d2ee523a2206206994597c13d831ec7"


class NoSleep(unittest.TestCase):
    def setUp(self):
        self.sleep, self.post = official.time.sleep, official.post
        official.time.sleep = lambda _s: None

    def tearDown(self):
        official.time.sleep, official.post = self.sleep, self.post


class Codes(NoSleep):
    def test_an_entry_answered_with_an_error_is_asked_again(self):
        asked = []

        def post(_url, body):
            asked.append([x["id"] for x in body])
            if len(asked) == 1:  # a rate limit inside the batch for the second entry
                return [{"id": 0, "result": "0x6080"},
                        {"id": 1, "error": {"code": 429, "message": "slow down"}},
                        {"id": 2, "result": "0x"}]
            return [{"id": x["id"], "result": "0x60"} for x in body]

        official.post = post
        self.assertEqual(official.codes("u", ["a", "b", "c"]), ["0x6080", "0x60", "0x"])
        self.assertEqual(asked, [[0, 1, 2], [1]])

    def test_an_entry_never_answered_stops_the_run(self):
        official.post = lambda _url, body: [{"id": x["id"], "error": {"code": -32000}} for x in body]
        with self.assertRaises(SystemExit):
            official.codes("u", ["a", "b"])
        official.post = lambda _url, body: {"error": {"code": -32600, "message": "batch refused"}}
        with self.assertRaises(SystemExit):
            official.codes("u", ["a"])

    def test_a_batch_too_large_is_halved(self):
        def post(_url, body):
            if len(body) > 1:
                raise official.TooLarge()
            return [{"id": body[0]["id"], "result": "0x" + body[0]["params"][0]}]

        official.post = post
        self.assertEqual(official.codes("u", ["aa", "bb", "cc"]), ["0xaa", "0xbb", "0xcc"])


class Main(unittest.TestCase):
    """A pack the chain check refuses is never written (audit PY-6)."""

    def setUp(self):
        self.out = tempfile.mkdtemp()
        self.root = tempfile.mkdtemp()
        self.saved = (official.PACKS, official.check_chain, sys.argv)
        entry = official.Entry("Tether", "USDT token", "ethereum", ADDRESS, source="https://example.org/x")
        official.PACKS = [dict(id="test-pack", title="t", publisher="p", category="token_issuer",
                               description="d", as_of="2026-12-17", licence="l",
                               extract=lambda _src: [entry])]

    def tearDown(self):
        official.PACKS, official.check_chain, sys.argv = self.saved
        shutil.rmtree(self.out)
        shutil.rmtree(self.root)

    def run_main(self):
        sys.argv = ["import_official.py", self.root, self.out, "--only", "test-pack", "--check-chain"]
        official.main()

    def test_a_refused_check_leaves_the_out_folder_untouched(self):
        official.check_chain = lambda entries, _rpc: [f"{entries[0].address} has no contract code"]
        with self.assertRaises(SystemExit):
            self.run_main()
        self.assertEqual(os.listdir(self.out), [])

    def test_a_passed_check_writes_the_pack(self):
        official.check_chain = lambda _entries, _rpc: []
        self.run_main()
        self.assertTrue(os.path.exists(os.path.join(self.out, "test-pack.toml")))
        self.assertTrue(os.path.exists(os.path.join(self.out, "SOURCES.md")))


if __name__ == "__main__":
    unittest.main()
