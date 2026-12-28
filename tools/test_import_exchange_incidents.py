#!/usr/bin/env python3
"""Tests of tools/import_exchange_incidents.py on the nodes' real answers for KuCoin's notice of
2020-09-26 and CoinEx's of 2023-09-12 (tools/fixtures/exchange_incidents/incidents.json, saved by the
tool's --save).
Run: python3 -B tools/test_import_exchange_incidents.py"""

import copy
import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_exchange_incidents as xi  # noqa: E402
import plain_words  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "exchange_incidents", "incidents.json")
COINEX = xi.INCIDENTS[1]
COINEX_HOT = ["0x33ddd548fe3a082d753e5fe721a26e1ab43e3598", "0x53eb3ea47643e87e8f25dd997a37b3b5260e7336",
              "0xd782e53a49d564f5fce4ba99555dd25d16d02a75"]
# CoW Protocol's settlement contract, among the addresses CoinEx's notice lists: many wallets pay it.
COW = "0x9008d19f58aabd9ed0d60971565aa8510560ab41"
KUCOIN = xi.INCIDENTS[0]
HOT_1 = "0x2b5634c42055806a59e9107ed44d43c426e58258"
HOT_2 = "0x689c56aef474df92d44a1b70850f808488f9769c"
# Paid the attacker over a hundred times in the first hour, but had sent 61 transactions before:
# it may be a wallet KuCoin used little, or one the attacker made; the rule cannot tell, so it is out.
YOUNG = "0x6e9c171a95ed3b67bd299135f70c967d1231e24c"


class Unsaved(xi.Rpc):
    """Answers a transaction the saved run never read (a changed answer makes the tool read on) as
    unknown; every other answer as saved."""

    def call(self, method, params):
        if method == "eth_getTransactionByHash" and self.key(method, params) not in self.saved:
            return None
        return super().call(method, params)


def saved():
    with open(FIXTURE, encoding="utf-8") as f:
        return json.load(f)


class Reading(unittest.TestCase):
    def test_the_printed_transactions_found_and_missing(self):
        seen = xi.read_incident(xi.Rpc(saved=saved()), KUCOIN)
        # Only the first hash KuCoin printed is on the chain; the other six are never corrected.
        self.assertEqual(list(seen["named"]), [KUCOIN["transactions"][0]])
        self.assertEqual(seen["missing"], KUCOIN["transactions"][1:])
        self.assertEqual(seen["named"][KUCOIN["transactions"][0]]["from"], HOT_1)

    def test_the_two_busy_wallets_are_kept_and_the_young_one_left_out(self):
        seen = xi.read_incident(xi.Rpc(saved=saved()), KUCOIN)
        kept, left = xi.decide(KUCOIN, seen, {})
        self.assertEqual([a for a, _w, _ in kept], [HOT_1, HOT_2])
        hot = dict((a, w) for a, w, _ in kept)
        self.assertEqual(hot[HOT_1]["named"], [KUCOIN["transactions"][0]])
        self.assertGreaterEqual(hot[HOT_1]["transfers"], xi.MIN_TRANSFERS)
        self.assertGreaterEqual(hot[HOT_2]["prior"], xi.MIN_PRIOR_TXS)
        reasons = {a: why for a, _w, why in left}
        self.assertIn("before the incident", reasons[YOUNG])
        # A sender of a few transfers is never even read.
        self.assertTrue(seen["small"])
        self.assertFalse(set(seen["small"]) & set(seen["wallets"]))

    def test_a_wallet_another_pack_names_is_left_out(self):
        seen = xi.read_incident(xi.Rpc(saved=saved()), KUCOIN)
        kept, left = xi.decide(KUCOIN, seen, {("ethereum", HOT_2): "Binance (ex-binance.toml)"})
        self.assertEqual([a for a, _w, _ in kept], [HOT_1])
        self.assertIn("Binance", dict((a, why) for a, _w, why in left)[HOT_2])

    def test_a_contract_is_left_out(self):
        answers = saved()
        key = xi.Rpc.key("eth_getCode", [HOT_2, hex(KUCOIN["window"][0] - 1)])
        answers[key] = "0x6080"
        seen = xi.read_incident(xi.Rpc(saved=answers), KUCOIN)
        kept, _left = xi.decide(KUCOIN, seen, {})
        self.assertEqual([a for a, _w, _ in kept], [HOT_1])

    def test_a_transfer_outside_the_window_does_not_count(self):
        inc = copy.deepcopy(KUCOIN)
        answers = saved()
        # The first window chunk answers with no log: HOT_2's transfers there are gone.
        first = xi.Rpc.key("eth_getLogs", [{"fromBlock": hex(inc["window"][0]),
                                             "toBlock": hex(inc["window"][0] + xi.LOG_SPAN - 1),
                                             "topics": [xi.TRANSFER, None, [xi.topic(a) for a in inc["attackers"]]]}])
        self.assertIn(first, answers)
        answers[first] = []
        seen = xi.read_incident(Unsaved(saved=answers), inc)
        self.assertLess(seen["wallets"].get(HOT_2, {"transfers": 0})["transfers"],
                        xi.read_incident(xi.Rpc(saved=saved()), inc)["wallets"][HOT_2]["transfers"])


class SeveralAddresses(unittest.TestCase):
    def test_a_named_contract_is_not_read_and_the_three_busy_wallets_are_kept(self):
        seen = xi.read_incident(xi.Rpc(saved=saved()), COINEX)
        self.assertEqual(seen["contracts"], [COW])
        self.assertNotIn(COW, seen["attackers"])
        kept, left = xi.decide(COINEX, seen, {})
        self.assertEqual([a for a, _w, _ in kept], COINEX_HOT)
        self.assertEqual(left, [])
        for _a, w, _ in kept:
            self.assertEqual(len(w["to"]), 1)
            self.assertIn(w["to"][0], seen["attackers"])

    def test_transfers_in_transactions_others_sent_do_not_count(self):
        answers = saved()
        hot = COINEX_HOT[0]
        # Every transaction of hot's transfers now says another address sent it.
        for k, v in answers.items():
            if k.startswith("eth_getTransactionByHash") and v and v.get("from", "").lower() == hot:
                v["from"] = "0x" + "11" * 20
        other = "0x" + "11" * 20

        class Others(xi.Rpc):
            # The transactions not saved (the tool reads on past the first ten) were sent by others too.
            def call(self, method, params):
                if method == "eth_getTransactionByHash" and self.key(method, params) not in self.saved:
                    return {"hash": params[0], "from": other}
                return super().call(method, params)

        seen = xi.read_incident(Others(saved=answers), COINEX)
        kept, left = xi.decide(COINEX, seen, {})
        self.assertEqual(seen["wallets"][hot]["own"], 0)
        self.assertNotIn(hot, [a for a, _w, _ in kept])
        self.assertIn("sent itself", dict((a, why) for a, _w, why in left)[hot])


class Pack(unittest.TestCase):
    def test_pack_is_derived_medium_with_its_date_and_caution(self):
        seen = xi.read_incident(xi.Rpc(saved=saved()), KUCOIN)
        kept, _ = xi.decide(KUCOIN, seen, {})
        out = tempfile.mkdtemp()
        try:
            self.assertEqual(xi.write([(KUCOIN, kept)], out), 2)
            with open(os.path.join(out, xi.PACK_ID + ".toml"), "rb") as f:
                d = tomllib.load(f)
            p = d["pack"]
            self.assertEqual((p["category"], p["confidence"], p["basis"]), ("exchange", "medium", "derived"))
            self.assertEqual(p["as_of"], "2020-09-26")
            for g in d["group"]:
                self.assertEqual(g["entity"], "KuCoin")
                self.assertEqual(g["listed_to"], "2020-09-26")
                self.assertIn("matched", g["role"])
                self.assertTrue(g["source"].startswith("https://www.kucoin.com/"))
                self.assertIn("OpenChainTrail's match", g["caution"])
                self.assertIn(KUCOIN["attackers"][0], g["note"])
            self.assertEqual(sorted(a for g in d["group"] for a in g["ethereum"]), [HOT_1, HOT_2])
            self.assertIn(KUCOIN["transactions"][0][:12], d["group"][0]["note"])
        finally:
            shutil.rmtree(out)

    def test_the_built_in_pack_is_what_the_tool_writes_from_the_fixture(self):
        out = tempfile.mkdtemp()
        try:
            rpc = xi.Rpc(saved=saved())
            labels = os.path.join(HERE, "..", "data", "labels")
            results = []
            for inc in xi.INCIDENTS:
                kept, _ = xi.decide(inc, xi.read_incident(rpc, inc), xi.other_owners(labels, inc["entity"]))
                results.append((inc, kept))
            self.assertEqual(xi.write(results, out), 5)
            with open(os.path.join(out, xi.PACK_ID + ".toml"), encoding="utf-8") as f:
                written = plain_words.rewrite(f.read())
            with open(os.path.join(HERE, "..", "data", "labels", xi.PACK_ID + ".toml"), encoding="utf-8") as f:
                self.assertEqual(f.read(), written)
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
