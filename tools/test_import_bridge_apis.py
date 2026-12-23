#!/usr/bin/env python3
"""Tests of tools/import_bridge_apis.py on the services' real answers of 2026-12-13, Wanchain's of 2026-12-23
(tools/fixtures/bridge_apis; Relay's cut to eight chains and without its token lists, rhino.fi's with one
token a chain, deBridge's page cut to its tables).
Run: python3 -B tools/test_import_bridge_apis.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_bridge_apis as ib  # noqa: E402

FIXTURES = os.path.join(HERE, "fixtures", "bridge_apis")


def data(key, ext="json"):
    with open(os.path.join(FIXTURES, key + "." + ext), "rb") as f:
        return f.read()


class BridgeApis(unittest.TestCase):
    def test_relay_states_solvers_depositories_and_routers(self):
        rows = {(r.chain, r.address, r.role) for r in ib.parse_relay(data("relay")).rows}
        self.assertIn(("bitcoin", "bc1qq2mvrp4g3ugd424dw4xv53rgsf8szkrv853jrc", ib.SOLVER), rows)
        self.assertIn(("bitcoin", "bc1qzmtn0q92ayejt2hpffvlktcpmyy7vvsd06sefu", ib.DEPOSITORY), rows)
        self.assertIn(("tron", "TYVWGh8XkmU49Hi9PkGAZXiiJPB3J5zJZy", ib.SOLVER), rows)
        self.assertIn(("ethereum", "0xf70da97812cb96acdf810712aa562db8dfa3dbef", ib.SOLVER), rows)
        self.assertIn(("ethereum", "0xa5f565650890fba1824ee0f21ebbbf660a179934", ib.CONTRACT), rows)
        self.assertIn(("ethereum", "0xb92fe925dc43a0ecde6c8b1a2709c170ec4fff4f", ib.CONTRACT), rows)  # an earlier version's
        # Multicall3 and the shared multicaller stand in the answer and are not Relay's.
        addresses = {a for _c, a, _r in rows}
        self.assertNotIn("0xca11bde05977b3631167028862be2a173976ca11", addresses)
        self.assertNotIn("0x0000000000002bdbf1bf3279983603ec279cc6df", addresses)
        # Solana and Polygon are in the fixture: chains the app does not read.
        self.assertEqual({c for c, _a, _r in rows}, {"bitcoin", "ethereum", "tron", "arbitrum", "optimism", "base"})

    def test_meson_states_one_address_a_chain(self):
        rows = {(r.chain, r.address) for r in ib.parse_meson(data("meson")).rows}
        self.assertEqual(rows, {
            ("bitcoin", "bc1qu4kt6vjzwsrvk46dlnk5q7vy4gk3reafff75su"),
            ("tron", "TKWqpzNucNNBMpfaE47F8CLhA8vzfNndH4"),
            ("ethereum", "0x25ab3efd52e6470681ce037cd546dc60726948d3"),
            ("arbitrum", "0x25ab3efd52e6470681ce037cd546dc60726948d3"),
            ("optimism", "0x25ab3efd52e6470681ce037cd546dc60726948d3"),
            ("base", "0x25ab3efd52e6470681ce037cd546dc60726948d3"),
        })

    def test_rhino_states_its_bridge_contract_a_chain(self):
        rows = {(r.chain, r.address) for r in ib.parse_rhino(data("rhino")).rows}
        self.assertEqual(rows, {
            ("tron", "TT3kgJohTQJNKDUWwTxtRDMHNNWNvNG3i4"),
            ("ethereum", "0xbca3039a18c0d2f2f84ba8a028c67290bc045afa"),
            ("arbitrum", "0x10417734001162ea139e8b044dfe28dbb8b28ad0"),
            ("optimism", "0x0bca65bf4b4c8803d2f0b49353ed57caaf3d66dc"),
            ("base", "0x2f59e9086ec8130e21bd052065a9e6b2497bb102"),
        })  # its Bitcoin entry states no address

    def test_debridge_documents_five_order_contracts_a_chain(self):
        page = data("debridge", "html")
        rows = {(r.chain, r.address): r.role for r in ib.parse_debridge(page).rows}
        self.assertEqual(len(rows), 25)
        self.assertTrue(rows[("tron", "TX2Ut1reF59i2WPzsYVoMfA25EkUkavnd5")].startswith("DlnSource contract"))
        self.assertIn("used to place orders on DLN", rows[("base", "0xef4fb24ad0916217251f553c0596f8edc630eb66")])
        self.assertTrue(rows[("ethereum", "0x663dc15d3c1ac63ff12e45ab68fea3f0a883c251")].startswith("DeBridgeRouter"))
        # The page's other chains (BNB Chain, Polygon and more) and its Solana table are not ours.
        self.assertEqual({c for c, _a in rows}, {"ethereum", "tron", "arbitrum", "optimism", "base"})
        # A column more, or a chain's row gone: not the table the tool knows.
        with self.assertRaises(ValueError):
            ib.parse_debridge(page.replace(b"DlnExternalCallAdapter", b"DlnAdapter"))
        with self.assertRaises(ValueError):
            ib.parse_debridge(page.replace(b"TRON", b"Tron (soon)"))

    def test_wanchain_states_its_asset_lock_address_a_chain(self):
        rows = {(r.chain, r.address) for r in ib.parse_wanchain(data("wanchain")).rows}
        self.assertEqual(rows, {
            ("bitcoin", "bc1pk3klyd7qx3phktnc5m8q5tyxfrurwzrpquhfj2egxswm5ewqlvaqfhzjj2"),
            ("tron", "TZ9grqg3LwBKiddGra3WGHPdddJz3tow8N"),
            ("ethereum", "0xfceaaaeb8d564a9d0e71ef36f027b9d162bc334e"),
            ("arbitrum", "0xf7ba155556e2cd4dfe3fe26e506a14d2f4b97613"),
            ("optimism", "0xc6ae1db6c66d909f7bfeeeb24f9adb8620bf9dbf"),
            ("base", "0x2715aa7156634256ae75240c2c5543814660cd04"),
        })
        with self.assertRaises(ValueError):
            ib.parse_wanchain(b'{"success": false}')

    def test_another_shape_stops_the_run(self):
        with self.assertRaises(ValueError):
            ib.parse_relay(b'{"chains": []}')
        with self.assertRaises(ValueError):
            ib.parse_meson(b'{"result": [{"id": "tron", "address": "TKWqpzNucNNBMpfaE47F8CLhA8vzfNndH4"}]}')
        with self.assertRaises(ValueError):
            ib.parse_rhino(b'{"TRON": {"contractAddress": "TT3kgJohTQJNKDUWwTxtRDMHNNWNvNG3i4"}}')

    def test_an_address_no_longer_listed_keeps_its_last_date(self):
        out, src = tempfile.mkdtemp(), tempfile.mkdtemp()
        try:
            ib.run(out, "2026-12-13", src_dir=FIXTURES)
            with open(os.path.join(out, "relay.toml"), "rb") as f:
                first = tomllib.load(f)
            self.assertEqual((first["pack"]["category"], first["pack"]["basis"]), ("bridge", "entity_published"))
            self.assertTrue(all("listed_to" not in g for g in first["group"]))
            # Later Relay's answer no longer names its Tron solver; a broken address stops Meson.
            relay = json.loads(data("relay"))
            for c in relay["chains"]:
                if c["name"] == "tron":
                    c["solverAddresses"] = []
            with open(os.path.join(src, "relay.json"), "w", encoding="utf-8") as f:
                json.dump(relay, f)
            ib.run(out, "2026-12-20", only=["relay"], src_dir=src)
            with open(os.path.join(out, "relay.toml"), "rb") as f:
                ended = [g for g in tomllib.load(f)["group"] if "listed_to" in g]
            self.assertEqual([(g["listed_to"], g["confidence"], g["tron"]) for g in ended],
                             [("2026-12-13", "medium", ["TYVWGh8XkmU49Hi9PkGAZXiiJPB3J5zJZy"])])
            with open(os.path.join(src, "meson.json"), "wb") as f:
                f.write(data("meson").replace(b"TKWqpzNucNNBMpfaE47F8CLhA8vzfNndH4", b"TKWqpzNucNNBMpfaE47F8CLhA8vzfNndH5"))
            with self.assertRaises(ValueError):
                ib.run(out, "2026-12-20", only=["meson"], src_dir=src)
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("- Meson (https://relayer.meson.fi/api/v1/list), as of 2026-12-13: 6 listed", f.read())
        finally:
            shutil.rmtree(out)
            shutil.rmtree(src)

    def test_an_answer_that_drops_most_addresses_is_refused(self):
        out, src = tempfile.mkdtemp(), tempfile.mkdtemp()
        try:
            ib.run(out, "2026-12-13", only=["relay"], src_dir=FIXTURES)
            with open(os.path.join(out, "relay.toml"), encoding="utf-8") as f:
                before = f.read()
            relay = json.loads(data("relay"))
            # Only Ethereum's entry left (18 of 89 addresses): a cut answer, not a change.
            relay["chains"] = [c for c in relay["chains"] if c["name"] == "ethereum"]
            self.assertEqual(len(relay["chains"]), 1)
            with open(os.path.join(src, "relay.json"), "w", encoding="utf-8") as f:
                json.dump(relay, f)
            with self.assertRaises(ValueError):
                ib.run(out, "2026-12-20", only=["relay"], src_dir=src)
            with open(os.path.join(out, "relay.toml"), encoding="utf-8") as f:
                self.assertEqual(f.read(), before)
            ib.run(out, "2026-12-20", only=["relay"], src_dir=src, allow_shrink=True)
        finally:
            shutil.rmtree(out)
            shutil.rmtree(src)


if __name__ == "__main__":
    unittest.main()
