#!/usr/bin/env python3
"""Tests of tools/import_israel_elliptic.py, without a request.
Run: python3 -B tools/test_import_israel_elliptic.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_israel_elliptic as ie  # noqa: E402

BTC, BTC2 = "1NDyJtNTjmwk5xPNhjgAMu4HDHigtobu1s", "1P7o14PYsuiaj57DUDWoeD8f36fsc4VgVf"
TRON = "TSCsF4wVuwvYKfVtTnzsTrfjRYs2m11rAy"
ETH, ETH2 = "0x28c6c06298d514db089934071355e5743bf21d60", "0x83acd655d64350024b7b0d57d49887b633a2d56e"


def wallet(address, currency, order="fo-1226", **more):
    return json.dumps({"schema": "CryptoWallet", "properties": {
        "publicKey": [address], "currency": [currency], "sourceUrl": [f"{ie.ORDERS}{order}/"], **more}})


class Lists(unittest.TestCase):
    def setUp(self):
        self.out = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.out)

    def pack(self, name):
        with open(os.path.join(self.out, name + ".toml"), "rb") as f:
            return tomllib.load(f)

    def names_no_source(self, d):
        """What a person reads of a label says what it is, never whose list it comes from."""
        shown = d["pack"]["caution"] + "".join(g["entity"] + g.get("role", "") for g in d.get("group", []) + d.get("set", []))
        for source in ("Israel", "Elliptic", "OpenSanctions"):
            self.assertNotIn(source, shown)

    def test_israel_keeps_the_order_and_never_the_holder(self):
        body = "\n".join([wallet(TRON, "USDT", holder=["Somebody"]), wallet(ETH, "ETH", "aso-0126"), wallet(ETH2, "BNB"),
                          wallet("not an address", "BTC"), json.dumps({"schema": "Person", "properties": {"name": ["Somebody"]}})])
        with mock.patch.dict(ie.LEAST, israel=3):
            self.assertEqual(ie.write_israel(self.out, body.encode(), "2026-12-28"), (2, 2))
        d = self.pack("israel-seizure-orders")
        self.assertEqual((d["pack"]["category"], d["pack"]["confidence"]), ("forfeiture", "low"))
        self.assertEqual([(g["entity"], g["source"]) for g in d["group"]],
                         [("Named in a seizure order", f"{ie.ORDERS}{o}/") for o in ("aso-0126", "fo-1226")])
        self.names_no_source(d)
        self.assertNotIn("Somebody", json.dumps(d))

    def test_a_link_elsewhere_is_not_kept(self):
        self.assertEqual(ie.order_of(["https://evil.invalid/fo-1226/", ie.ORDERS + 'x" y']), (ie.ORDERS, None))

    def test_elliptic_leaves_out_what_another_pack_labels(self):
        with open(os.path.join(self.out, "other.toml"), "w", encoding="utf-8") as f:
            f.write(f'[pack]\nid = "other"\ncategory = "exchange"\n[[group]]\nentity = "Binance"\nethereum = ["{ETH}"]\n')
        body = "\n".join([ETH, ETH2.upper().replace("0X", "0x"), TRON, BTC, BTC2, "address", "So11111111111111111111111111111111111111112"])
        with mock.patch.dict(ie.LEAST, elliptic=5):
            self.assertEqual(ie.write_elliptic(self.out, body.encode(), "2026-12-28"), (4, 1))
            self.assertEqual(ie.write_elliptic(self.out, body.encode(), "2026-12-28"), (4, 1))  # its own set is not another's
        d = self.pack("elliptic-theft-list")
        self.assertEqual((d["pack"]["category"], d["pack"]["confidence"], d["pack"]["basis"]), ("hack", "low", "third_party"))
        self.names_no_source(d)
        self.assertEqual({(s["chain"], s["count"], s["entity"]) for s in d["set"]},
                         {("bitcoin", 2, ie.ELLIPTIC_NAME), ("ethereum", 1, ie.ELLIPTIC_NAME), ("tron", 1, ie.ELLIPTIC_NAME)})

    def test_a_short_list_is_refused(self):
        for write in (ie.write_israel, ie.write_elliptic):
            with self.assertRaises(ValueError):
                write(self.out, wallet(TRON, "USDT").encode(), "2026-12-28")
        self.assertEqual(os.listdir(self.out), [])


if __name__ == "__main__":
    unittest.main()
