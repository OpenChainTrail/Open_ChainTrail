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
CHANGENOW = "0xeba88149813bec1cccccfdb0dacefaaa5de94cb1"  # tagged on Avalanche's and World Chain's pages only
CONTRACT = "0x000000000000d5775ff7721cefb8097af62e52dd"  # the same, and a contract on Ethereum
UNUSED = "0x001ceb373c83ae75b9f5cf78fc2aba3e185d09e2"  # the same, and never sent anything on Ethereum
MEXC = "0x0162cd2ba40e23378bf0fd41f919e1be075f025f"  # tagged on Ethereum's page and on the others
ANSWERS = {CHANGENOW: [False, 1312307], CONTRACT: [True, 1], UNUSED: [False, 0]}


def rows():
    with open(os.path.join(CLONE, et.FILE), encoding="utf-8") as f:
        return f.read()


def _report(groups):
    return {"agree": 1, "differ": [], "elsewhere": 0, "not_taken": 0, "deposits": 0}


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

    def test_the_services_read_name_by_name_in_december_2026(self):
        for tag, entity, category in (
                ("Stake.com 12", "Stake.com", "gambling"), ("1xBet", "1xBet", "gambling"), ("eXch.sc 2", "eXch", "swap_service"),
                ("Bitrefill: Deposit Funder 1", "Bitrefill", "payment_processor"), ("Oobit 3", "Oobit", "wallet_service"),
                ("Ceffu: Custody Hot Wallet 2", "Ceffu", "wallet_service"), ("Cobo: Custody 4", "Cobo", "wallet_service"),
                ("YouBank: Deposits 1", "YouBank", "exchange"), ("Coinbase: Cold Migration 3", "Coinbase", "exchange"),
                ("CoinsPaid Deposit Funder 2", "CoinsPaid", "payment_processor"), ("Huobi 1", "Huobi (HTX)", "exchange")):
            self.assertEqual(et.classify(tag)[:2] + et.classify(tag)[3:], (entity, category, "wallet"), tag)
        # A trading firm, a name two services share, a company's own money, its account at another exchange.
        for tag in ("FalconX 3", "Biconomy 2", "Binance Internal", "Celsius: CEL Treasury", "AltCoinTrader: Binance Deposit 1",
                    "Coinbase: Deposit 1", "Coinbase: Commerce Fee 1"):
            self.assertIsNone(et.classify(tag), tag)
        self.assertFalse(et.NOT_PLACED & set(et.SERVICES))

    def test_a_run_says_which_services_the_table_does_not_hold(self):
        a = ["0x" + str(i) * 40 for i in range(1, 8)]
        text = "address,chainId,label,nameTag\n" + "".join(f'"{x}",{c},"{page}","{tag}"\n' for x, c, page, tag in (
            (a[0], 1, "exchange", "Newcomer 1"), (a[0], 480, "exchange", "Newcomer 1"), (a[1], 480, "exchange", "Newcomer: Hot Wallet"),
            (a[2], 1, "gambling", f"Second Dep: {a[2]}"), (a[3], 1, "exchange", "Newcomer: Token"), (a[4], 1, "exchange", "Kraken 4"),
            (a[5], 1, "exchange", "Falconx 9"), (a[6], 1, "exchange", "Third 1"), (a[4], 1, "aave", "Fourth 1")))
        found = et.not_in_table(text, {("ethereum", a[6]): [("ex-third", "Third")]})
        self.assertEqual(found, {"Newcomer": 2, "Second": 1})
        self.assertEqual(et.listed(found), "Newcomer (2), Second (1)")

    def test_a_custodians_wallet_on_the_exchanges_own_list_is_no_contradiction(self):
        self.assertTrue(et.same_service("Ceffu", ["Binance", "Binance"]))
        self.assertTrue(et.same_service("Huobi (HTX)", ["Huobi (HTX)"]))
        self.assertFalse(et.same_service("Ceffu", ["OKX"]))
        self.assertFalse(et.same_service("Kraken", ["Kraken", "Binance"]))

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

    def test_a_tag_on_another_chains_page_is_taken_for_an_account_that_signed_on_ethereum(self):
        elsewhere = et.parse_elsewhere(rows())
        # Only addresses without a row for Ethereum; an address tagged there is Etherscan's own page's.
        self.assertEqual(set(elsewhere), {CHANGENOW, CONTRACT, UNUSED})
        self.assertEqual(elsewhere[CHANGENOW], ("ChangeNOW 16", ["World Chain", "Avalanche"]))
        groups, report = et.select_elsewhere(elsewhere, ANSWERS, et.other_packs(self.out))
        self.assertEqual((report["taken"], report["contract"], report["unused"], report["unread"]), (1, 1, 1, 0))
        (key, by), = groups.items()
        self.assertEqual(key[:4], ("ChangeNOW", "swap_service", "ChangeNOW", "elsewhere"))
        self.assertEqual(by, {"ethereum": [CHANGENOW]})
        # Without the node's answer nothing is taken, and the run says how many it lacks.
        groups, report = et.select_elsewhere(elsewhere, {}, et.other_packs(self.out))
        self.assertEqual((groups, report["unread"]), ({}, 3))
        # An address another pack names on Ethereum is left to it, after the agreement is counted.
        with open(os.path.join(self.out, "ex-other.toml"), "w", encoding="utf-8") as f:
            f.write(f'[pack]\nid = "ex-other"\n\n[[group]]\nentity = "Other"\nethereum = ["{CHANGENOW}"]\n')
        groups, report = et.select_elsewhere(elsewhere, ANSWERS, et.other_packs(self.out))
        self.assertEqual((groups, report["elsewhere"], report["agree"]), ({}, 1, 0))
        self.assertEqual(report["differ"][0][:2], (CHANGENOW, "ChangeNOW 16"))

    def test_a_tag_of_another_kind_or_of_two_services_is_not_carried_over(self):
        text = rows() + f'"{CHANGENOW}",56,"exchange","Kraken 7"\n'
        self.assertNotIn(CHANGENOW, et.parse_elsewhere(text))
        text = rows() + f'"{CHANGENOW}",56,"exchange","ChangeNOW: Deployer"\n'
        self.assertNotIn(CHANGENOW, et.parse_elsewhere(text))
        text = rows() + f'"{CHANGENOW}",1,"exchange","Fund: 0xeba...cb1"\n'
        self.assertNotIn(CHANGENOW, et.parse_elsewhere(text))

    def test_both_pages_are_compared_where_both_tag_a_wallet(self):
        same, differing = et.same_on_both(rows())
        self.assertEqual(same, 1)  # MEXC 14 on both
        self.assertEqual(differing, [(TWO, ["FTX", "FTX US"], ["FTX"])])

    def test_the_node_is_asked_only_for_what_the_saved_answers_lack(self):
        asked = []

        def post(url, body):
            asked.append([b["params"][0] for b in body if b["method"] == "eth_getCode"])
            return [{"id": b["id"], "result": "0x" if b["method"] == "eth_getCode" else "0x5"} for b in body]

        path = os.path.join(self.out, "accounts.json")
        accounts = et.check_chain([CHANGENOW, UNUSED], {UNUSED: [False, 0]}, "http://node", path, 0, post)
        self.assertEqual(asked, [[CHANGENOW]])
        self.assertEqual(accounts[CHANGENOW], [False, 5])
        self.assertEqual(et.read_accounts(path), {CHANGENOW: [False, 5], UNUSED: [False, 0]})
        with self.assertRaises(SystemExit):
            et.check_chain([CONTRACT], {}, "http://node", path, 0, lambda url, body: [{"id": 0, "error": {}}])

    def test_the_pack_says_where_the_tag_stands_and_why_it_holds_on_ethereum(self):
        tags, _ = et.parse(rows())
        groups, report = et.select(tags, et.other_packs(self.out))
        other, other_report = et.select_elsewhere(et.parse_elsewhere(rows()), ANSWERS, et.other_packs(self.out))
        et.write(groups, report, "2026-09-25", self.out, "medium", (other, other_report, 1, [("x", [], [])]))
        with open(os.path.join(self.out, "etherscan-tags.toml"), "rb") as f:
            d = tomllib.load(f)
        (g,) = [g for g in d["group"] if g["entity"] == "ChangeNOW"]
        self.assertEqual(g["ethereum"], [CHANGENOW])
        self.assertIn("on its page for Avalanche and World Chain", g["role"])
        self.assertIn("the same key holds it on Ethereum", g["role"])
        self.assertIn("carried no tag", g["caution"])
        self.assertIn("1 of 2", d["pack"]["description"])
        with open(os.path.join(self.out, "SOURCES.md"), encoding="utf-8") as f:
            self.assertIn("1 contracts, 1 that never sent anything", f.read())

    def test_a_wallet_that_signed_on_ethereum_is_carried_to_the_rollups(self):
        tags, _ = et.parse(rows())
        known = et.other_packs(self.out)
        groups, _ = et.select(tags, known)
        other, _ = et.select_elsewhere(et.parse_elsewhere(rows()), ANSWERS, known)
        answers = dict(ANSWERS, **{KRAKEN: [False, 7], MEXC: [True, 1]})
        carried, report = et.select_rollups(groups, other, tags, answers, known)
        by = {key[0]: chains for key, chains in carried.items()}
        # Kraken 55 by Etherscan's own tag and ChangeNOW 16 by another chain's page: accounts that signed.
        self.assertEqual(set(by), {"Kraken", "ChangeNOW"})
        self.assertEqual(by["Kraken"], {c: [KRAKEN] for c in et.ROLLUPS})
        self.assertEqual(report["taken"], 2)
        # A contract (MEXC here), an address without an answer and a deposit address are not carried.
        self.assertNotIn(MEXC, [a for chains in carried.values() for l in chains.values() for a in l])
        # A rollup where another pack names the address is left to that pack, and the agreement counted.
        with open(os.path.join(self.out, "ex-kraken.toml"), "w", encoding="utf-8") as f:
            f.write(f'[pack]\nid = "ex-kraken"\n\n[[group]]\nentity = "Kraken"\nbase = ["{KRAKEN}"]\n')
        carried, report = et.select_rollups(groups, other, tags, answers, et.other_packs(self.out))
        kraken = [chains for key, chains in carried.items() if key[0] == "Kraken"][0]
        self.assertEqual(sorted(kraken), ["arbitrum", "optimism"])
        self.assertEqual((report["own_agree"], report["own_differ"]), (1, []))
        et.write(groups, {**_report(groups), "wallets": 100}, "2026-09-25", self.out, "medium",
                 (other, {"taken": 1, "contract": 1, "unused": 1, "elsewhere": 0, "unread": 0, "agree": 0,
                          "differ": []}, 1, [], carried, report))
        with open(os.path.join(self.out, "etherscan-tags.toml"), "rb") as f:
            d = tomllib.load(f)
        g = [g for g in d["group"] if g["entity"] == "Kraken" and "the same key as" in g["role"]][0]
        self.assertEqual((g["arbitrum"], g.get("base")), ([KRAKEN], None))
        self.assertIn("has signed transactions on Ethereum", g["caution"])

    def test_too_few_wallets_write_nothing(self):
        self.run_tool()
        with self.assertRaises(SystemExit):
            et.main()
        self.assertFalse(os.path.exists(os.path.join(self.out, "etherscan-tags.toml")))


if __name__ == "__main__":
    unittest.main()
