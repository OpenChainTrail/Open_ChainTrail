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

    def test_listing_dates_and_caution_go_on_every_group(self):
        # A source that listed the addresses for a time (OFAC's Tornado Cash designation, lifted).
        ig.PACKS = [dict(file="test.yaml", id="gs-test", listed_from="2022-08-08",
                         listed_to="2025-03-21", caution="Listed for a time only.")]
        ig.main()
        import tomllib
        with open(self.pack(), "rb") as f:
            d = tomllib.load(f)
        self.assertEqual(d["pack"]["caution"], "Listed for a time only.")
        self.assertTrue(d["group"])
        for g in d["group"]:
            self.assertEqual((g["listed_from"], g["listed_to"]), ("2022-08-08", "2025-03-21"))
        tornado = [p for p in self.saved[0] if p["id"] == "gs-tornado-cash"][0]
        self.assertEqual((tornado["listed_from"], tornado["listed_to"]), ("2022-08-08", "2025-03-21"))
        self.assertIn("not that they are sanctioned now", tornado["caution"])

    def test_a_pack_states_the_date_of_its_tags_not_of_a_later_edit(self):
        # GraphSense's file of Etherscan exchange names is dated 2023-08-16, the day "actors" were linked;
        # its tags are those added on 2022-09-06. The pack says the tags' date, and its caution the same.
        self.write_tags(PACK.replace("title: test pack", "title: test pack\nlastmod: 2023-08-16 12:18:52.619444"))
        ig.PACKS = [dict(file="test.yaml", id="gs-test", drop={DROPPED: "reviewed"}, **ig.ETHERSCAN_2022)]
        ig.main()
        import tomllib
        with open(self.pack(), "rb") as f:
            pack = tomllib.load(f)["pack"]
        self.assertEqual(pack["as_of"], "2022-09-06")
        self.assertIn("by September 2022", pack["caution"])
        self.assertEqual(pack["confidence"], "low")
        by_id = {p["id"]: p for p in self.saved[0]}
        self.assertEqual(by_id["gs-etherscan-exchanges"]["as_of"], "2022-09-06")
        self.assertIn("in 2021", by_id["gs-etherscan-labels"]["caution"])
        self.assertNotIn("as_of", by_id["gs-etherscan-labels"])  # that file's own date, 2021-11-04, is the tags'

    def test_only_an_exchange_wallet_tag_of_etherscan_is_raised(self):
        # ADR-0101 point 6: a wallet tag ("Binance 14") is Medium; a token's contract, a deployer or
        # another account that carries an exchange's name stays Low.
        wallet = ig.ETHERSCAN_EXCHANGE_WALLET
        for label in ("Binance 14", "Bithumb", "Gate.io 3", "FTX Exchange", "XT.com Hot Wallet", "bitFlyer"):
            self.assertTrue(wallet.match(label), label)
        for label in ("Binance: BNB Token", "ZB Token (ZB)", "KuCoin Contract", "KuCoin: Deployer",
                      "Binance Charity", "Binance Pool", "Binance USD", "Wintermute", "Poloniex: BAT",
                      "Wintermute: Binance Deposit", "flexUSD (flexUSD)"):
            self.assertFalse(wallet.match(label), label)
        tags = PACK.replace("label: Example exchange\n", "").replace(
            f'  - address: "{KEPT}"', f'  - address: "{KEPT}"\n    label: Example 2').replace(
            f'  - address: "{DROPPED}"\n  - address: "{DROPPED}"',
            f'  - address: "{DROPPED}"\n    label: "Example: EXM Token"')
        self.write_tags(tags)
        spec = dict(ig.ETHERSCAN_2022, raise_labels=(wallet, "medium"))
        ig.PACKS = [dict(file="test.yaml", id="gs-test", **spec)]
        ig.main()
        import tomllib
        with open(self.pack(), "rb") as f:
            d = tomllib.load(f)
        confidence = {g["entity"]: g.get("confidence", d["pack"]["confidence"]) for g in d["group"]}
        self.assertEqual(confidence, {"Example 2": "medium", "Example: EXM Token": "low"})
        by_id = {p["id"]: p for p in self.saved[0]}
        self.assertIn("raise_labels", by_id["gs-etherscan-exchanges"])
        for other in ("gs-etherscan-labels", "gs-etherscan-gambling", "gs-etherscan-mixers"):
            self.assertNotIn("raise_labels", by_id[other])

    def groups(self, spec, tags):
        self.write_tags("title: t\nsource: https://example.org\nconfidence: web_crawl\ncurrency: ETH\n" + tags)
        ig.PACKS = [dict(file="test.yaml", id="gs-test", **spec)]
        ig.main()
        import tomllib
        with open(self.pack(), "rb") as f:
            d = tomllib.load(f)
        return {g["entity"]: g.get("category", d["pack"]["category"]) for g in d["group"]}

    def test_a_market_is_never_a_darknet_market_by_itself(self):
        # GraphSense's "market" means a darknet market in one file and Etherscan's marketplaces in
        # another, so a pack has to say which: the tool stops where none does.
        tags = f'category: market\ntags:\n  - address: "{KEPT}"\n    label: "Axie Infinity: Ronin Bridge"\n'
        self.write_tags("title: t\nsource: https://example.org\ncurrency: ETH\n" + tags)
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        with self.assertRaises(SystemExit) as stop:
            ig.main()
        self.assertIn("market", str(stop.exception))
        by_id = {p["id"]: p for p in self.saved[0]}
        spec = {k: v for k, v in by_id["gs-etherscan-markets"].items() if k not in ("file", "id")}
        self.assertEqual(self.groups(spec, tags), {"Axie Infinity: Ronin Bridge": "bridge"})
        self.assertEqual(self.groups(spec, tags.replace("Axie Infinity: Ronin Bridge", "OpenSea: Wallet")),
                         {"OpenSea: Wallet": "unknown_service"})
        self.assertEqual([p["id"] for p in self.saved[0] if "darknet" in p.get("tag_category", {}).values()],
                         ["gs-walletexplorer"])

    def test_a_tokens_contract_is_not_the_service_it_is_named_after(self):
        for label in ("BNB (BNB)", "Binance: BNB Token", "FTT (FTX Token)", "Tornado.Cash: TORN Token", "Binance USD"):
            self.assertTrue(ig.ETHERSCAN_TOKEN.search(label), label)
        for label in ("Binance 14", "Tornado.Cash: 1,000 USDC", "Poloniex: BAT", "F2Pool Old", "LAToken 2"):
            self.assertFalse(ig.ETHERSCAN_TOKEN.search(label), label)
        by_id = {p["id"]: p for p in self.saved[0]}
        spec = {k: v for k, v in by_id["gs-etherscan-exchanges"].items() if k not in ("file", "id")}
        tags = (f'category: exchange\ntags:\n  - address: "{KEPT}"\n    label: "ShapeShift 2"\n'
                f'  - address: "{DROPPED}"\n    label: "OKB (OKB)"\n')
        self.assertEqual(self.groups(spec, tags), {"ShapeShift 2": "swap_service", "OKB (OKB)": "unknown_service"})

    def test_a_named_theft_is_a_theft_and_a_platform_is_no_scam(self):
        by_id = {p["id"]: p for p in self.saved[0]}
        spec = {k: v for k, v in by_id["gs-defi-fraud-thesis"].items() if k not in ("file", "id", "drop", "skip_labels")}
        tags = (f'tags:\n  - address: "{KEPT}"\n    label: "wormhole network xploit"\n'
                f'  - address: "{DROPPED}"\n    label: "defi fraud"\n')
        self.assertEqual(self.groups(spec, tags), {"wormhole network xploit": "hack", "defi fraud": "scam"})
        self.assertNotIn("Telegram", by_id["gs-cryptoscamdb"]["rename"].values())

    def test_a_contact_address_is_never_a_name(self):
        spec = {"basis": "third_party", "confidence": "low"}
        tags = (f'tags:\n  - address: "{KEPT}"\n    label: "mailto:someone@example.org"\n    abuse: scam\n'
                f'  - address: "{DROPPED}"\n    label: "medium.com/@someone/a-giveaway"\n    abuse: scam\n')
        self.assertEqual(set(self.groups(spec, tags)),
                         {"Reported scam address (the report names only a contact address)", "medium.com/@someone/a-giveaway"})
        for text in ("someone@example.org", "tel:0123", "+1 416 555 0100"):
            self.assertTrue(ig.PERSONAL.search(text), text)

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

    TOKEN = "0x28c6c06298d514db089934071355e5743bf21d60"
    TRON = "TQrY8tryqsYVCYS3MFbtffiPp2ccyn4STm"

    def token_pack(self, currency="USDT", address=None):
        return PACK.replace(f'  - address: "{DROPPED}"\n  - address: "{DROPPED}"\n',
                            f'  - address: "{address or self.TOKEN}"\n    currency: {currency}\n')

    def test_a_new_usdt_tag_on_an_evm_address_stops_the_run(self):
        # USDT and USDC run on many EVM chains: the tag does not say the address is used on
        # Ethereum, where the pack would file it.
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        for currency in ("USDT", "USDC"):
            self.write_tags(self.token_pack(currency))
            with self.assertRaises(SystemExit) as stop:
                ig.main()
            self.assertIn(self.TOKEN, str(stop.exception))
            self.assertFalse(os.path.exists(self.pack()))

    def test_a_usdt_tag_already_in_the_pack_or_reviewed_is_kept(self):
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        with open(self.pack(), "w", encoding="utf-8") as f:  # the pack as written before
            f.write(f'[pack]\nid = "gs-test"\n\n[[group]]\nentity = "x"\nethereum = ["{self.TOKEN}"]\n')
        self.write_tags(self.token_pack())
        ig.main()
        with open(self.pack(), encoding="utf-8") as f:
            self.assertIn(self.TOKEN, f.read())
        os.remove(self.pack())
        saved = dict(ig.REVIEWED_TOKEN_TAGS)
        ig.REVIEWED_TOKEN_TAGS[self.TOKEN] = "used on Ethereum by the exchange (test)"
        try:
            ig.main()
        finally:
            ig.REVIEWED_TOKEN_TAGS.clear()
            ig.REVIEWED_TOKEN_TAGS.update(saved)
        with open(self.pack(), encoding="utf-8") as f:
            self.assertIn(self.TOKEN, f.read())

    def test_a_usdt_tag_on_a_tron_address_needs_no_review(self):
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        self.write_tags(self.token_pack(address=self.TRON))
        ig.main()
        with open(self.pack(), encoding="utf-8") as f:
            self.assertIn(f'tron = [\n    "{self.TRON}"', f.read())

    def test_a_btc_or_trx_tag_on_an_evm_address_is_skipped(self):
        ig.PACKS = [dict(file="test.yaml", id="gs-test")]
        for currency in ("BTC", "TRX"):
            self.write_tags(self.token_pack(currency))
            ig.main()
            with open(self.pack(), encoding="utf-8") as f:
                text = f.read()
            self.assertIn(KEPT, text)
            self.assertNotIn(self.TOKEN, text)


if __name__ == "__main__":
    unittest.main()
