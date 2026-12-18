#!/usr/bin/env python3
"""Tests of tools/import_wbtc.py on the contract calls it made on 2026-12-13
(tools/fixtures/wbtc/calls.json). Run: python3 -B tools/test_import_wbtc.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_wbtc as iw  # noqa: E402
import label_addresses as la  # noqa: E402

with open(os.path.join(HERE, "fixtures", "wbtc", "calls.json"), encoding="utf-8") as f:
    SAVED = json.load(f)


class Wbtc(unittest.TestCase):
    def test_deposit_addresses_come_from_the_factory(self):
        custodian, deposits = iw.read(iw.saved_calls(SAVED["calls"]))
        self.assertEqual(custodian, "0xb0f42d187145911c2ad1755831aded125619bd27")
        self.assertEqual(len(deposits), 41)  # 48 merchants, 7 without an address set
        self.assertEqual(len({a for _m, a in deposits}), 40)  # two merchant accounts share one
        self.assertTrue(all(la.bitcoin(a) == a for _m, a in deposits))
        self.assertTrue(all(la.ethereum(m) for m, _a in deposits))

    def test_pack_states_ledger_basis_and_roles(self):
        out = tempfile.mkdtemp()
        try:
            custodian, deposits = iw.read(iw.saved_calls(SAVED["calls"]))
            self.assertEqual(iw.write_pack(custodian, deposits, SAVED["as_of"], out), 40)
            with open(os.path.join(out, "wbtc-custody.toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual(d["pack"]["basis"], "ledger")
            self.assertEqual(d["pack"]["category"], "token_issuer")
            roles = [g["role"] for g in d["group"]]
            self.assertEqual(roles.count("custodian"), 1)
            self.assertEqual(roles.count("deposit address"), 40)
            shared = [g for g in d["group"] if g["role"] == "deposit address" and " and " in g["note"]]
            self.assertEqual(len(shared), 1)
        finally:
            shutil.rmtree(out)

    def test_an_invalid_address_stops_the_run(self):
        calls = dict(SAVED["calls"])
        key = next(k for k, v in calls.items() if len(v) > 200 and "getMerchants" not in k
                   and k.startswith(iw.FACTORY))
        body = bytes.fromhex(calls[key][2:])
        calls[key] = "0x" + (body[:64] + bytes([body[64] ^ 1]) + body[65:]).hex()
        with self.assertRaises(SystemExit):
            iw.read(iw.saved_calls(calls))

    def test_decoders_refuse_malformed_answers(self):
        with self.assertRaises(ValueError):
            iw.word_address("0x" + "11" * 32)
        with self.assertRaises(ValueError):
            iw.address_list("0x" + "00" * 31 + "20" + "00" * 31 + "02" + "00" * 32)
        self.assertEqual(iw.string("0x" + "00" * 31 + "20" + "00" * 32), "")


class SharedHelpers(unittest.TestCase):
    def test_keccak_pads_a_block_with_one_byte_left(self):
        # 135 bytes leave one byte in the 136-byte block: the domain byte and the final bit
        # share it. With SHA3's domain byte the sponge must equal hashlib's SHA3-256.
        import hashlib
        for n in range(0, 410):
            msg = bytes(i % 251 for i in range(n))
            self.assertEqual(la._sponge(msg, 0x06), hashlib.sha3_256(msg).digest(), n)
        self.assertEqual(la.keccak256(b"").hex(),
                         "c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470")

    def test_write_text_replaces_the_file_whole(self):
        out = tempfile.mkdtemp()
        try:
            path = os.path.join(out, "p.toml")
            la.write_text(path, "old\n")
            la.write_text(path, "new\n")
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.read(), "new\n")
            self.assertEqual(os.listdir(out), ["p.toml"])  # no temporary file left
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
