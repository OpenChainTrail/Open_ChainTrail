#!/usr/bin/env python3
"""Tests of tools/import_thorchain.py on a THORChain node's real answers of 2026-12-13
(tools/fixtures/thorchain). Run: python3 -B tools/test_import_thorchain.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_thorchain as it  # noqa: E402

FIXTURES = os.path.join(HERE, "fixtures", "thorchain")


def files():
    out = {}
    for name in it.FILES:
        with open(os.path.join(FIXTURES, name), "rb") as f:
            out[name] = f.read()
    return out


def pack(out_dir):
    with open(os.path.join(out_dir, "thorchain.toml"), "rb") as f:
        return tomllib.load(f)


class Thorchain(unittest.TestCase):
    def test_vaults_and_routers_on_our_chains_only(self):
        rows = {(r.chain, r.address, r.role) for r in it.parse(files()).rows}
        self.assertIn(("bitcoin", "bc1q3hewcfsdaec9s3exunylx3pjutmg8yqfrpavqp", it.VAULT), rows)
        self.assertIn(("tron", "TFcGRibu5hZYa3ma17SD7ZVvGnB5XSXJ9t", it.VAULT), rows)
        self.assertIn(("ethereum", "0xd37bbe5744d730a1d98d8dc97c42f0ca46ad7146", it.ROUTER), rows)
        self.assertIn(("base", "0x00dc6100103bc402d490aee3f9a5560cbd91f1d4", it.ROUTER), rows)
        self.assertEqual({c for c, _a, _r in rows}, {"bitcoin", "ethereum", "tron", "base"})
        # Nine vaults hold funds, one of them the address to pay into now: nine Bitcoin addresses.
        self.assertEqual(sum(1 for c, _a, r in rows if c == "bitcoin" and r == it.VAULT), 9)

    def test_maya_protocol_from_its_own_node(self):
        maya = it.NETWORKS["maya"]
        f = {}
        for name in it.FILES:
            with open(os.path.join(HERE, "fixtures", "mayachain", name), "rb") as fh:
                f[name] = fh.read()
        rows = {(r.chain, r.address, r.role) for r in it.parse(f, maya).rows}
        self.assertIn(("bitcoin", "bc1qje69q7dy0ttka3ss8r47uq094m2lh4fdlsjrtj", it.VAULT), rows)
        self.assertIn(("arbitrum", "0x700e97ef07219440487840dc472e7120a7ff11f4", it.ROUTER), rows)
        self.assertIn(("ethereum", "0xe3985e6b61b814f7cdb188766562ba71b446b46d", it.ROUTER), rows)
        # Its Dash, Zcash, Cardano and THORChain addresses are on chains the app does not read.
        self.assertEqual({c for c, _a, _r in rows}, {"bitcoin", "ethereum", "arbitrum"})
        out = tempfile.mkdtemp()
        try:
            it.run(out, "2026-12-13", src_dir=FIXTURES)
            it.run(out, "2026-12-13", src_dir=os.path.join(HERE, "fixtures", "mayachain"), net=maya)
            with open(os.path.join(out, "mayachain.toml"), "rb") as fh:
                p = tomllib.load(fh)
            self.assertEqual((p["pack"]["id"], p["pack"]["category"]), ("mayachain", "bridge"))
            self.assertEqual({g["entity"] for g in p["group"]}, {"Maya Protocol"})
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as fh:
                text = fh.read()
            self.assertIn("- THORChain, last run 2026-12-13: 38 listed", text)
            self.assertIn("- Maya Protocol, last run 2026-12-13:", text)
        finally:
            shutil.rmtree(out)

    def test_another_shape_stops_the_run(self):
        f = files()
        with self.assertRaises(ValueError):
            it.parse(dict(f, **{"vaults.json": b"[]"}))
        vaults = json.loads(f["vaults.json"])
        vaults[0]["type"] = "YggdrasilVault"
        with self.assertRaises(ValueError):
            it.parse(dict(f, **{"vaults.json": json.dumps(vaults).encode()}))
        vaults = json.loads(f["vaults.json"])
        for row in vaults[0]["addresses"]:
            if row["chain"] == "BTC":
                row["address"] = row["address"][:-1] + ("q" if row["address"][-1] != "q" else "p")
        with self.assertRaises(ValueError):
            it.parse(dict(f, **{"vaults.json": json.dumps(vaults).encode()}))

    def test_a_vault_no_longer_listed_keeps_its_last_date(self):
        out = tempfile.mkdtemp()
        src = tempfile.mkdtemp()
        try:
            it.run(out, "2026-12-13", src_dir=FIXTURES)
            first = pack(out)
            self.assertEqual(first["pack"]["basis"], "entity_published")
            self.assertTrue(all(g["listed_from"] == "2026-12-13" and "listed_to" not in g for g in first["group"]))
            # Three days later the first vault is gone from the node's answer.
            f = files()
            vaults = json.loads(f["vaults.json"])
            gone = next(r["address"] for r in vaults[0]["addresses"] if r["chain"] == "BTC")
            for name, body in dict(f, **{"vaults.json": json.dumps(vaults[1:]).encode()}).items():
                with open(os.path.join(src, name), "wb") as fh:
                    fh.write(body)
            it.run(out, "2026-12-16", src_dir=src)
            ended = [g for g in pack(out)["group"] if "listed_to" in g]
            self.assertEqual({g["listed_to"] for g in ended}, {"2026-12-13"})
            self.assertTrue(all(g["confidence"] == "medium" for g in ended))
            self.assertIn(gone, [a for g in ended for a in g.get("bitcoin", [])])
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as fh:
                self.assertIn("listed before", fh.read())
        finally:
            shutil.rmtree(out)
            shutil.rmtree(src)


if __name__ == "__main__":
    unittest.main()
