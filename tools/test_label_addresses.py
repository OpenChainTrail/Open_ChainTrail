#!/usr/bin/env python3
"""Tests of tools/label_addresses.py, the address checks the label importers share: the cases of
its import-time self-test as unit tests (the self-test stays), plus Bitcoin and the classifier.
Run: python3 -B tools/test_label_addresses.py"""

import hashlib
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import label_addresses as la  # noqa: E402


class Keccak(unittest.TestCase):
    def test_empty_input(self):
        self.assertEqual(la.keccak256(b"").hex(),
                         "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470")

    def test_sponge_with_sha3_domain_equals_hashlib_at_block_edges(self):
        for n in (0, 1, 134, 135, 136, 137, 271, 272):
            msg = bytes(range(256))[:n] if n <= 256 else bytes(n)
            self.assertEqual(la._sponge(msg, 0x06), hashlib.sha3_256(msg).digest(), n)


class Ethereum(unittest.TestCase):
    def test_eip55_examples_from_the_specification(self):
        for good in ("5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
                     "fB6916095ca1df60bB79Ce92cE3Ea74c37c5d359"):
            self.assertEqual(la.ethereum("0x" + good), "0x" + good.lower())

    def test_a_wrong_mixed_case_checksum_is_refused(self):
        self.assertIsNone(la.ethereum("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAeD"))

    def test_one_case_needs_no_checksum_and_bad_lengths_are_refused(self):
        a = "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed"
        self.assertEqual(la.ethereum(a), a)
        self.assertEqual(la.ethereum(a.upper().replace("0X", "0x")), a)
        self.assertIsNone(la.ethereum(a[:-1]))
        self.assertIsNone(la.ethereum(a + "0"))
        self.assertIsNone(la.ethereum("0x" + "g" * 40))


class Tron(unittest.TestCase):
    def test_checksum(self):
        self.assertEqual(la.tron("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
                         "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t")
        self.assertIsNone(la.tron("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6u"))


class Bitcoin(unittest.TestCase):
    def test_base58_and_bech32(self):
        self.assertEqual(la.bitcoin("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
                         "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa")
        self.assertEqual(la.bitcoin("BC1QW508D6QEJXTDG4Y5R3ZARVARY0C5XW7KV8F3T4"),
                         "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")
        self.assertIsNone(la.bitcoin("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb"))
        self.assertIsNone(la.bitcoin("bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5"))


class Classify(unittest.TestCase):
    def test_by_format(self):
        self.assertEqual(la.classify("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"),
                         ("ethereum", "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed"))
        self.assertEqual(la.classify(" TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t "),
                         ("tron", "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"))
        self.assertEqual(la.classify("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"),
                         ("bitcoin", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa"))
        self.assertIsNone(la.classify("not an address"))


if __name__ == "__main__":
    unittest.main()
