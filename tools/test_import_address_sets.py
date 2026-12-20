#!/usr/bin/env python3
"""Tests of tools/import_address_sets.py on a real excerpt of OKX's proof-of-reserves file of
2026-12-03 (tools/fixtures/address_sets/okx.csv: the first lines of its totals, its header and
a few rows of each kind), and on real excerpts of WalletExplorer.com's CSV exports of HitBTC's two
wallets, a pool's, a ransomware's and a dice site's of 2026-12-18 and of its front page
(tools/fixtures/address_sets/walletexplorer: each export's first lines, in HitBTC's larger one two later P2SH rows
and the row of the WannaCry trace's end, and the front page's lists cut to those wallets).
Run: python3 -B tools/test_import_address_sets.py"""

import hashlib
import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_address_sets as sets  # noqa: E402
import label_addresses as la  # noqa: E402

with open(os.path.join(HERE, "fixtures", "address_sets", "okx.csv"), "rb") as _f:
    DATA = _f.read()
URL = "https://static.okx.com/cdn/okx/por/chain/por_csv_2026120300_V1.zip"


def records(path):
    with open(path, "rb") as f:
        data = f.read()
    return [data[i:i + 20] for i in range(0, len(data), 20)]


class OkxDeposits(unittest.TestCase):
    def test_only_the_small_signed_rows_of_the_two_coins(self):
        found, bad = sets.parse_okx(DATA)
        self.assertEqual(bad, [])
        self.assertEqual(len(found["tron"]), 6)
        self.assertEqual(len(found["ethereum"]), 4)
        self.assertIn(bytes.fromhex(la.tron_to_hex("T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAv")), found["tron"])
        # A large row is a wallet (ex-okx has it); TRX and ether rows are not these coins;
        # Okcoin signs its own rows.
        self.assertNotIn(bytes.fromhex(la.tron_to_hex("TANDVH7dktzZNWu3NxHd1qzWyJrc3Ai66o")), found["tron"])
        self.assertNotIn(bytes.fromhex(la.tron_to_hex("T9yViTH9SkW5EZMpx7kQoQKiWSEeUu4xvo")), found["tron"])
        self.assertNotIn(bytes.fromhex("003a8958094564a24ae6fd4faf2032f28838a85e"), found["ethereum"])
        self.assertNotIn(bytes.fromhex("08f619716db7c6245401b543e59acac1d25cb483"), found["ethereum"])
        self.assertNotIn(bytes.fromhex("000b011a46c25f4ad21520f5070b0eb652fdad57"), found["ethereum"])

    def test_a_changed_file_or_a_wrong_address_stops_the_run(self):
        with self.assertRaises(ValueError):
            sets.parse_okx(DATA.replace(b"coin,Type,Network", b"coin,Kind,Network"))
        with self.assertRaises(ValueError):
            sets.parse_okx(b"coin,amount\nUSDC,1\n")
        _, bad = sets.parse_okx(DATA.replace(b"T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAv", b"T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAw"))
        self.assertEqual(bad, ["T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAw"])
        with tempfile.TemporaryDirectory() as out:
            with self.assertRaises(ValueError):
                sets.write_okx(out, DATA.replace(b"T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAv", b"T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAw"), URL)
            self.assertEqual(os.listdir(os.path.join(out, "sets")) if os.path.exists(os.path.join(out, "sets")) else [], [])

    def test_sets_are_sorted_stated_and_never_shrink(self):
        with tempfile.TemporaryDirectory() as out:
            # Another pack already labels one of the addresses: it is left to that pack.
            with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "other"\n[[group]]\nentity = "X"\n'
                        'tron = ["T9yDAetscsguc98na99GfA77WpiRahPFB4"]\n'
                        'ethereum = ["0x0010213664496c8e4f92f22888d4037f535c0076"]\n')
            line = sets.write_okx(out, DATA, URL)
            self.assertEqual(line, "okx-deposits (2026-12-03): tron 5 (+5), ethereum 3 (+3)")
            with open(os.path.join(out, "okx-deposits.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["as_of"], "2026-12-03")
            self.assertEqual(pack["pack"]["basis"], "entity_published")
            self.assertNotIn("group", pack)
            self.assertEqual([s["chain"] for s in pack["set"]], ["tron", "ethereum"])
            for s in pack["set"]:
                path = os.path.join(out, "sets", s["file"])
                recs = records(path)
                self.assertEqual(len(recs), s["count"])
                self.assertEqual(recs, sorted(set(recs)))
                with open(path, "rb") as f:
                    self.assertEqual(hashlib.sha3_256(f.read()).hexdigest(), s["sha3_256"])
                self.assertIn("customer deposit address", s["role"])
            tron = records(os.path.join(out, "sets", "okx-deposits.tron.bin"))
            self.assertNotIn(bytes.fromhex(la.tron_to_hex("T9yDAetscsguc98na99GfA77WpiRahPFB4")), tron)

            # Next month's file lists fewer of them (the swept ones are gone) and a new one:
            # nothing is removed, the new one is added, the date moves on.
            later = DATA.replace(b"USDT-TRC20,Non Staking,TRON,88517595,T9yD1b8rsiQQ4CxKAbacNnkEiK3VRRtdAv,182.660000,I am an OKX address\n", b"")
            later = later.replace(b"TANDVH7dktzZNWu3NxHd1qzWyJrc3Ai66o,18490.290000", b"TANDVH7dktzZNWu3NxHd1qzWyJrc3Ai66o,90.000000")
            self.assertNotEqual(later, DATA)
            line = sets.write_okx(out, later, URL.replace("2026120300", "2027010200"))
            self.assertEqual(line, "okx-deposits (2027-01-02): tron 6 (+1), ethereum 3 (+0)")
            again = records(os.path.join(out, "sets", "okx-deposits.tron.bin"))
            self.assertTrue(set(tron) < set(again))

    def test_bitmex_sets_by_address_form(self):
        p2sh = ["3BMEXbSSrK2K7cRgqxrtqUWfxowBBrW1BE", "3BMEX95VgAacEZRJksocYrPzJ328pcSFXG",
                "3BitMEXjLgKQHNMUsnmdbiVb462EP8jxi5"]
        p2wsh = "bc1qmexvw97zhh6w4d6cfdczsgmtxzafa9xjtkg0gxvvkyu4ewqzy65qnuyu8p"
        p2wpkh = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
        self.assertEqual(sets.bitcoin_program(p2sh[0])[0], "p2sh")
        self.assertEqual(len(sets.bitcoin_program(p2sh[0])[1]), 20)
        self.assertEqual((sets.bitcoin_program(p2wsh)[0], len(sets.bitcoin_program(p2wsh)[1])), ("p2wsh", 32))
        self.assertEqual(sets.bitcoin_program(p2wpkh)[0], "p2wpkh")
        self.assertEqual(sets.bitcoin_program(p2wpkh)[1].hex(), "751e76e8199196d454941c45d1b3a323f1433bd6")
        self.assertIsNone(sets.bitcoin_program(p2sh[0][:-1] + "F"))
        head = ("title: Bitmex reserve wallets\nlabel: bitmex reserve wallet\n"
                "source: https://example.org/data/porl/20221115-reserves-1.yaml\nlastmod: 2022-11-16\ntags:\n")
        with tempfile.TemporaryDirectory() as tmp:
            out, gs = os.path.join(tmp, "labels"), os.path.join(tmp, "gs")
            os.makedirs(out)
            os.makedirs(os.path.join(gs, "packs"))
            for i, part in enumerate(([p2sh[0], p2sh[1], p2wsh], [p2sh[2], p2wpkh, p2sh[0]])):
                with open(os.path.join(gs, "packs", f"exchange-wallets-bitmex_{i}.yaml"), "w") as f:
                    f.write(head + "".join(f"- address: {a}\n" for a in part))
            # An address another pack labels is left to that pack.
            with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
                f.write(f'[pack]\nid = "other"\n[[group]]\nentity = "X"\nbitcoin = ["{p2sh[1]}"]\n')
            line = sets.write_bitmex(out, gs)
            self.assertEqual(line, "bitmex-reserves (2022-11-15): p2sh 2, p2wsh 1, p2wpkh 1 (group)")
            with open(os.path.join(out, "bitmex-reserves.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertIn("GraphSense", pack["pack"]["via"])
            self.assertEqual([(s["form"], s["count"]) for s in pack["set"]], [("p2sh", 2), ("p2wsh", 1)])
            self.assertEqual(pack["group"][0]["bitcoin"], [p2wpkh])
            for s in pack["set"]:
                with open(os.path.join(out, "sets", s["file"]), "rb") as f:
                    data = f.read()
                width = 32 if s["form"] == "p2wsh" else 20
                self.assertEqual(len(data), width * s["count"])
                self.assertEqual(hashlib.sha3_256(data).hexdigest(), s["sha3_256"])
            # A tag with fields of its own is not skipped silently.
            with open(os.path.join(gs, "packs", "exchange-wallets-bitmex_2.yaml"), "w") as f:
                f.write(head + f"- address: {p2sh[0]}\n  label: something else\n")
            with self.assertRaises(ValueError):
                sets.write_bitmex(out, gs)

    def test_held_sets_from_a_graphsense_checkout(self):
        legacy = ["16Sg7k6eZaQ9WZifokXMZnUEDdDRo6dyiu", "1KD6jtQ96HD5GmGuiuBDA71J3qHiT1F9XP"]
        spec = dict(id="sextortion-spam", files=("a_one.yaml", "b_two.yaml"), title="T", entity="E",
                    category="scam", confidence="medium", basis="research", caution="C", description="D.")
        head = "title: X\ncurrency: BTC\nlastmod: 2021-11-15\nsource: https://example.org/{}\ntags:\n"
        with tempfile.TemporaryDirectory() as tmp:
            out, gs = os.path.join(tmp, "labels"), os.path.join(tmp, "gs")
            os.makedirs(out)
            os.makedirs(os.path.join(gs, "packs"))
            with open(os.path.join(gs, "packs", "a_one.yaml"), "w") as f:
                f.write(head.format("a") + f"- address: {legacy[0]}\n  is_cluster_definer: false\n")
            # The second list repeats the first's address: it is labelled once.
            with open(os.path.join(gs, "packs", "b_two.yaml"), "w") as f:
                f.write(head.format("b") + "".join(f"- address: {a}\n" for a in legacy))
            line = sets.write_gs_set(out, gs, spec)
            self.assertEqual(line, "sextortion-spam: a-one p2pkh 1, b-two p2pkh 1")
            with open(os.path.join(out, "sextortion-spam.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["caution"], "C")
            self.assertEqual([(s["source"], s["count"]) for s in pack["set"]],
                             [("https://example.org/a", 1), ("https://example.org/b", 1)])
            # A tag with a label of its own is not read as a bare address.
            with open(os.path.join(gs, "packs", "a_one.yaml"), "a") as f:
                f.write(f"- address: {legacy[1]}\n  label: other\n")
            with self.assertRaises(ValueError):
                sets.write_gs_set(out, gs, spec)

    def test_walletexplorer_wallets_by_service_and_form(self):
        fixtures = os.path.join(HERE, "fixtures", "address_sets", "walletexplorer")
        with open(os.path.join(fixtures, "HitBtc.com.csv"), encoding="utf-8") as f:
            text = f.read()
        addresses, wallet_id, block, date = sets.parse_walletexplorer(text, "HitBtc.com")
        self.assertEqual((wallet_id, block, date), ("000029d0149cb5ce", 980709, "2026-12-18"))
        self.assertIn("1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe", addresses)
        # The export of another wallet, or a changed layout, stops the run.
        with self.assertRaises(ValueError):
            sets.parse_walletexplorer(text, "HitBtc.com-old")
        with self.assertRaises(ValueError):
            sets.parse_walletexplorer(text.replace("incoming txs", "txs"), "HitBtc.com")
        # The front page's Exchanges list names the wallets; a wallet's older half is the same service.
        with open(os.path.join(fixtures, "index.html"), encoding="utf-8") as f:
            front = f.read()
        self.assertEqual(sets.we_wallets(front), [("HitBtc.com", "exchange"), ("HitBtc.com-old", "exchange"),
                                                  ("BTCCPool", "mining_pool"), ("CryptoLocker", None),
                                                  ("Just-Dice.com-cold2", None)])
        self.assertEqual(sets.we_wallets(front, {"Pools": "mining_pool"}), [("BTCCPool", "mining_pool")])
        self.assertEqual({sets.we_entity(w) for w in ("HitBtc.com", "HitBtc.com-old")}, {"HitBTC"})
        self.assertEqual(sets.we_entity("Bter.com-old3"), "Bter")
        self.assertEqual(sets.we_entity("FoxBit.com.br-cold"), "Foxbit")
        self.assertEqual(sets.we_entity("Coingi.com"), "Coingi.com")
        self.assertEqual(sets.we_base("Just-Dice.com-cold2"), "Just-Dice.com")
        with tempfile.TemporaryDirectory() as tmp:
            out, src = os.path.join(tmp, "labels"), os.path.join(tmp, "we")
            os.makedirs(out)
            os.makedirs(src)
            for name in os.listdir(fixtures):
                with open(os.path.join(fixtures, name), encoding="utf-8") as f, \
                        open(os.path.join(src, name), "w", encoding="utf-8") as g:
                    g.write(f.read())
            # A seed another pack names is left to that pack.
            with open(os.path.join(out, "gs-walletexplorer.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "gs-walletexplorer"\n\n[[group]]\nentity = "HitBtc.com"\n'
                        'bitcoin = ["19n49Jd8qN5zoKCoQhNMBbTZ3KPa5q7peD"]\n\n'
                        '[[group]]\nentity = "Just-Dice.com"\ncategory = "gambling"\n'
                        'bitcoin = ["14o7zMMUJkG6De24r3JkJ6USgChq7iWF86"]\n')
            line = sets.write_walletexplorer(out, src)
            self.assertEqual(line, "walletexplorer-wallets: 18 addresses of 4 services: HitBTC p2pkh 8, HitBTC p2sh 3, "
                                   "BTCCPool p2pkh 3, CryptoLocker p2pkh 3, Just-Dice.com p2pkh 1")
            with open(os.path.join(out, "walletexplorer-wallets.toml"), "rb") as f:
                pack = tomllib.load(f)
            meta = pack["pack"]
            self.assertEqual((meta["category"], meta["confidence"], meta["basis"]),
                             ("unknown_service", "medium", "third_party"))
            self.assertIn("a third party", meta["caution"])
            self.assertEqual(meta["as_of"], "2026-12-18")
            self.assertEqual([(s["entity"], s["category"], s["form"], s["count"], s["key_bytes"]) for s in pack["set"]],
                             [("HitBTC", "exchange", "p2pkh", 8, 8), ("HitBTC", "exchange", "p2sh", 3, 8),
                              ("BTCCPool", "mining_pool", "p2pkh", 3, 8), ("CryptoLocker", "ransomware", "p2pkh", 3, 8),
                              ("Just-Dice.com", "gambling", "p2pkh", 1, 8)])
            # A service of a mixed section takes its kind from the tool's list, else from GraphSense's copy
            # of the site's names; the source is the page of the wallet read.
            self.assertEqual(pack["set"][-1]["source"],
                             "https://www.walletexplorer.com/wallet/Just-Dice.com-cold2/addresses")
            self.assertEqual(pack["set"][0]["source"], "https://www.walletexplorer.com/wallet/HitBtc.com/addresses")
            self.assertIn("HitBtc.com (000029d0149cb5ce), HitBtc.com-old (000729812e50ac48)", pack["set"][0]["note"])
            for s in pack["set"]:
                with open(os.path.join(out, "sets", s["file"]), "rb") as f:
                    data = f.read()
                keys = [data[i:i + 8] for i in range(0, len(data), 8)]
                self.assertEqual(len(keys), s["count"])
                self.assertEqual(keys, sorted(set(keys)))
                self.assertEqual(hashlib.sha3_256(data).hexdigest(), s["sha3_256"])
                # Each sample address is in its set by its first 8 bytes.
                for a in s["sample"]:
                    self.assertIn(sets.bitcoin_program(a)[1][:8], keys)
            end = sets.bitcoin_program("1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQe")[1][:8]
            with open(os.path.join(out, "sets", pack["set"][0]["file"]), "rb") as f:
                data = f.read()
            self.assertIn(end, [data[i:i + 8] for i in range(0, len(data), 8)])
            # A large set is written in equal sorted parts, each a set of its own with its own sample.
            kept = sets.WE_SET_MAX
            try:
                sets.WE_SET_MAX = 5
                sets.write_walletexplorer(out, src)
            finally:
                sets.WE_SET_MAX = kept
            with open(os.path.join(out, "walletexplorer-wallets.toml"), "rb") as f:
                parted = [s for s in tomllib.load(f)["set"] if s["entity"] == "HitBTC" and s["form"] == "p2pkh"]
            self.assertEqual([(s["file"], s["count"]) for s in parted],
                             [("walletexplorer-wallets.hitbtc.p2pkh.1.bin", 4),
                              ("walletexplorer-wallets.hitbtc.p2pkh.2.bin", 4)])
            halves = []
            for s in parted:
                with open(os.path.join(out, "sets", s["file"]), "rb") as f:
                    halves.append(f.read())
                self.assertEqual(hashlib.sha3_256(halves[-1]).hexdigest(), s["sha3_256"])
                for a in s["sample"]:
                    self.assertIn(sets.bitcoin_program(a)[1][:8],
                                  [halves[-1][i:i + 8] for i in range(0, len(halves[-1]), 8)])
            self.assertLess(halves[0][-8:], halves[1][:8])
            self.assertFalse(os.path.exists(os.path.join(out, "sets", "walletexplorer-wallets.hitbtc.p2pkh.bin")))
            # An address that fails its checks means a changed export: nothing is guessed.
            with open(os.path.join(src, "HitBtc.com.csv"), "a", encoding="utf-8") as f:
                f.write("1ETWkyQUY9nRpVMyGwha4vRhwKgMbomMQf,0,1,1\n")
            with self.assertRaises(ValueError):
                sets.write_walletexplorer(out, src)

    def test_the_newest_link_and_its_date(self):
        self.assertEqual(sets.snapshot_date(URL), "2026-12-03")
        with self.assertRaises(ValueError):
            sets.snapshot_date("https://example.org/file.zip")


class Prune(unittest.TestCase):
    """--prune: an address a pack now lists leaves the sets that held it (each address once)."""

    def test_an_address_a_pack_lists_leaves_the_set(self):
        fixtures = os.path.join(HERE, "fixtures", "address_sets", "walletexplorer")
        with tempfile.TemporaryDirectory() as tmp:
            out, src = os.path.join(tmp, "labels"), os.path.join(tmp, "we")
            os.makedirs(out)
            os.makedirs(src)
            for name in os.listdir(fixtures):
                with open(os.path.join(fixtures, name), encoding="utf-8") as f, \
                        open(os.path.join(src, name), "w", encoding="utf-8") as g:
                    g.write(f.read())
            sets.write_walletexplorer(out, src)
            self.assertEqual(sets.prune_sets(out), [])  # nothing listed twice yet
            path = os.path.join(out, "walletexplorer-wallets.toml")
            with open(path, "rb") as f:
                before = tomllib.load(f)
            hitbtc = before["set"][0]
            total = sum(x["count"] for x in before["set"])
            self.assertIn(f"{total} addresses", before["pack"]["description"])
            # An exchange's own pack now lists one of HitBTC's addresses, a sample one.
            listed = hitbtc["sample"][0]
            with open(os.path.join(out, "ex-test.toml"), "w", encoding="utf-8") as f:
                f.write(f'[pack]\nid = "ex-test"\n\n[[group]]\nentity = "HitBTC"\nbitcoin = ["{listed}"]\n')
            n = hitbtc["count"] - 1
            self.assertEqual(sets.prune_sets(out), [f"{hitbtc['file']}: 1 listed by a pack, {n} left"])
            with open(path, "rb") as f:
                after = tomllib.load(f)
            s = after["set"][0]
            with open(os.path.join(out, "sets", s["file"]), "rb") as f:
                data = f.read()
            keys = [data[i:i + 8] for i in range(0, len(data), 8)]
            self.assertEqual((s["count"], len(keys)), (n, n))
            self.assertEqual(keys, sorted(keys))
            self.assertNotIn(sets.bitcoin_program(listed)[1][:8], keys)
            self.assertEqual(hashlib.sha3_256(data).hexdigest(), s["sha3_256"])
            self.assertEqual(s["sample"], hitbtc["sample"][1:])
            self.assertIn(f"{total - 1} addresses", after["pack"]["description"])
            # The other sets are untouched, and a second run changes nothing.
            self.assertEqual(after["set"][1:], before["set"][1:])
            self.assertEqual(sets.prune_sets(out), [])


if __name__ == "__main__":
    unittest.main()
