#!/usr/bin/env python3
"""Tests of tools/import_etherscan_tags.py on rows cut from the real file (tools/fixtures/
etherscan_tags). Run: python3 -B tools/test_import_etherscan_tags.py"""
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_etherscan_tags as et  # noqa: E402

CLONE = os.path.join(HERE, "fixtures", "etherscan_tags")
KRAKEN = "0x012480c08d20a14cf3cb495e942a94dd926dcc8f"
BITSTAMP = "0x00bdb5699745f5b860228c8f939abf1b9ae374ed"
TWO = "0x3701f04e25b57e549a2a348c18e2d925c2805602"


def rows():
    with open(os.path.join(CLONE, et.FILE), encoding="utf-8") as f:
        return f.read()


class Classify(unittest.TestCase):
    def test_only_a_wallet_of_a_listed_service_is_taken(self):
        self.assertEqual(et.classify("Kraken 55"), ("Kraken", "exchange", "Kraken", "wallet"))
        self.assertEqual(et.classify("Kraken: Hot Wallet 4"), ("Kraken", "exchange", "Kraken: Hot Wallet", "wallet"))
        self.assertEqual(et.classify("Coinbase: Deposit Funder 9")[2:], ("Coinbase: Deposit Funder", "wallet"))
        self.assertEqual(et.classify("Coinbase: LINK Hot 12")[2], "Coinbase: LINK Hot")
        self.assertEqual(et.classify("Coinbase Cold 14")[0], "Coinbase")
        self.assertEqual(et.classify("Gate.io 3")[0], "Gate")
        self.assertEqual(et.classify("Upay: Hot Wallet 2")[:2], ("UPay", "payment_processor"))
        self.assertEqual(et.classify("Nexo 3")[1], "wallet_service")
        for tag in ("MEXC: Deployer", "Gemini: GUSD Token", "Kraken: Eth2 Depositor", "Bitfinex: Contract 2",
                    "Binance: BNB Token", "Alameda Research 1", "Wintermute 1", "Bybit Exploiter 33",
                    "0x: Allowance Holder", "Binance Charity", "FTX: 3X Short Bitcoin Token (BEAR)", "null", ""):
            self.assertIsNone(et.classify(tag), tag)

    def test_a_deposit_tag_names_the_exchange_and_says_what_it_is(self):
        tag = "Bitget Dep: 0x000483C56FE99127fbd62da5D8b899a159116dc1"
        self.assertEqual(et.classify(tag), ("Bitget", "exchange", "Bitget Dep", "deposit"))
        self.assertIsNone(et.classify("Nobody Dep: 0x000483C56FE99127fbd62da5D8b899a159116dc1"))


class Parse(unittest.TestCase):
    def test_rows_of_the_apps_chains_with_a_whole_address(self):
        tags, two = et.parse(rows())
        self.assertEqual(tags[("ethereum", KRAKEN)], "Kraken 55")
        self.assertEqual(tags[("arbitrum", "0x05e3a758fdd29d28435019ac453297ea37b61b62")], "Coinbase 1")
        self.assertFalse([k for k in tags if k[0] not in ("ethereum", "arbitrum", "optimism", "base")])
        self.assertFalse([k for k in tags if "..." in k[1]])  # the copy cuts some addresses short
        self.assertNotIn("null", tags.values())
        # One address, tags of two services (FTX and FTX US): left out, counted.
        self.assertEqual(two, 1)
        self.assertNotIn(("ethereum", TWO), tags)

    def test_a_deposit_tag_on_another_address_is_not_read(self):
        text = rows().replace('"0x000483c56fe99127fbd62da5d8b899a159116dc1",1', '"' + KRAKEN[:-1] + '0",1')
        tags, _ = et.parse(text)
        self.assertNotIn(("ethereum", KRAKEN[:-1] + "0"), tags)

    def test_a_changed_format_stops_the_run(self):
        with self.assertRaises(ValueError):
            et.parse("address,chainId,label,nameTag\n" + "".join(f'"0x12{i}",1,"kraken","Kraken {i}"\n' for i in range(30)))


class Pack(unittest.TestCase):
    def setUp(self):
        self.out = tempfile.mkdtemp()
        with open(os.path.join(self.out, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Label sources\n")
        # An exchange's own list that names one tagged wallet.
        with open(os.path.join(self.out, "ex-bitstamp.toml"), "w", encoding="utf-8") as f:
            f.write('[pack]\nid = "ex-bitstamp"\n\n[[group]]\nentity = "Bitstamp"\n'
                    f'ethereum = ["{BITSTAMP}"]\n')
        self.argv = sys.argv

    def tearDown(self):
        sys.argv = self.argv
        shutil.rmtree(self.out)

    def run_tool(self, *more):
        et_main_min = et.main
        sys.argv = ["import_etherscan_tags.py", CLONE, self.out, "--date", "2026-09-25", *more]
        return et_main_min

    def test_selection_counts_and_leaves_listed_addresses_to_their_pack(self):
        tags, _ = et.parse(rows())
        groups, report = et.select(tags, et.other_packs(self.out))
        self.assertEqual((report["agree"], report["differ"], report["elsewhere"]), (1, [], 1))
        taken = {a for by in groups.values() for addresses in by.values() for a in addresses}
        self.assertIn(KRAKEN, taken)
        self.assertNotIn(BITSTAMP, taken)
        self.assertEqual(report["deposits"], 3)
        # A tag that names another exchange than the exchange's own list is reported.
        tags[("ethereum", BITSTAMP)] = "Kraken 99"
        _, report = et.select(tags, et.other_packs(self.out))
        self.assertEqual(report["agree"], 0)
        self.assertEqual(report["differ"][0][:3], ("ethereum", BITSTAMP, "Kraken 99"))

    def test_the_pack_says_source_basis_caution_and_roles(self):
        tags, _ = et.parse(rows())
        groups, report = et.select(tags, et.other_packs(self.out))
        report = dict(report, wallets=max(report["wallets"], 100))
        et.write(groups, report, "2026-09-25", self.out, "low")
        with open(os.path.join(self.out, "etherscan-tags.toml"), "rb") as f:
            d = tomllib.load(f)
        pack = d["pack"]
        self.assertEqual((pack["basis"], pack["confidence"], pack["as_of"]), ("third_party", "medium", "2026-09-25"))
        self.assertIn("does not say how it knows", pack["caution"])
        self.assertIn("1 of 1", pack["description"])
        by_role = {g["role"]: g for g in d["group"]}
        self.assertEqual(by_role['tagged "Kraken: Hot Wallet" by Etherscan']["ethereum"],
                         ["0x05ff6964d21e5dae3b1010d5ae0465b3c450f381"])
        deposit = [g for g in d["group"] if g["entity"] == "Bitget"][0]
        self.assertIn("deposit address of a customer", deposit["role"])
        self.assertEqual(deposit["confidence"], "low")
        self.assertIn("one customer's", deposit["caution"])
        self.assertEqual(len(deposit["ethereum"]), 2)
        self.assertTrue(any(g.get("arbitrum") for g in d["group"] if g["entity"] == "Coinbase"))
        with open(os.path.join(self.out, "SOURCES.md"), encoding="utf-8") as f:
            self.assertIn("Etherscan's name tags of exchange and service wallets", f.read())

    def test_too_few_wallets_write_nothing(self):
        self.run_tool()
        with self.assertRaises(SystemExit):
            et.main()
        self.assertFalse(os.path.exists(os.path.join(self.out, "etherscan-tags.toml")))


if __name__ == "__main__":
    unittest.main()
