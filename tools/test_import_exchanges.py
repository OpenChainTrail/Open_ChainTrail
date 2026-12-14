#!/usr/bin/env python3
"""Tests of tools/import_exchanges.py on trimmed copies of the exchanges' real files
(tools/fixtures/exchanges). Run: python3 -B tools/test_import_exchanges.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_exchanges as ie  # noqa: E402

FIXTURES = os.path.join(HERE, "fixtures", "exchanges")
SPECS = {s["id"]: s for s in ie.SOURCES}


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def write(path, text):
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)


def parse(source):
    spec = SPECS[source]
    with open(os.path.join(FIXTURES, spec["file"]), "rb") as f:
        return spec["parse"]({spec["file"]: f.read()})


def chains(parsed):
    return {r.chain for r in parsed.rows}


class Parsers(unittest.TestCase):
    def test_binance_takes_our_networks_with_custodian_and_date(self):
        p = parse("binance")
        self.assertEqual(chains(p), set(ie.CHAINS))
        self.assertEqual(len(p.rows), 22)  # DOGE and SOL rows left out
        self.assertEqual(p.invalid, [])
        roles = {r.role for r in p.rows}
        self.assertIn("reserve wallet", roles)
        self.assertTrue(any(r.startswith("reserve wallet held with ") for r in roles))
        self.assertTrue(all(r.since and len(r.since) == 10 for r in p.rows))

    def test_okx_takes_only_its_own_signed_non_staking_wallets(self):
        p = parse("okx")
        self.assertEqual(p.invalid, [])  # staking rows (validator keys) are never tried
        self.assertEqual(chains(p), set(ie.CHAINS))
        text = read(os.path.join(FIXTURES, "okx.csv"))
        taken = {r.address.lower() for r in p.rows}
        import csv
        import io
        for row in csv.reader(io.StringIO(text)):
            if len(row) < 7 or row[0] == "coin":
                continue
            coin, kind, network, _h, address, amount, message = row[:7]
            ours = (network in ie.OKX_NETWORKS and message.strip() == ie.OKX_MESSAGE
                    and kind == "Non Staking"
                    and not (coin in ie.OKX_BULK_COINS and float(amount) < ie.OKX_BULK_MIN))
            if not ours:
                # An address may also be listed in a row that is taken; only rows are judged.
                continue
            self.assertIn(address.lower(), taken)
        okcoin = [row for row in csv.reader(io.StringIO(text))
                  if len(row) >= 7 and row[6].startswith("I am an Okcoin")]
        self.assertTrue(okcoin)
        also_okx = {row[4].lower() for row in csv.reader(io.StringIO(text))
                    if len(row) >= 7 and row[6].strip() == ie.OKX_MESSAGE}
        for row in okcoin:
            if row[4].lower() not in also_okx:
                self.assertNotIn(row[4].lower(), taken)

    def test_okx_refuses_another_table(self):
        with self.assertRaises(ValueError):
            ie.parse_okx({"okx.csv": b"coin,amount\nBTC,1\n"})
        with self.assertRaises(ValueError):
            ie.parse_okx({"okx.csv": b"a,b,c,d,e,f,g\n1,2,3,4,5,6,7\n"})

    def test_bybit_splits_addresses_and_skips_totals(self):
        p = parse("bybit")
        self.assertEqual(chains(p), {"ethereum", "tron", "arbitrum", "optimism", "base"})
        self.assertTrue(all(r.role == "reserve wallet" for r in p.rows))
        with self.assertRaises(ValueError):
            ie.parse_bybit({"bybit.csv": b"Coin,Amount\n"})

    def test_htx_tells_the_chain_from_the_address(self):
        p = parse("htx")
        self.assertTrue({"bitcoin", "ethereum", "tron"} <= chains(p))
        for r in p.rows:
            self.assertEqual(r.address.startswith("T"), r.chain == "tron")
            self.assertEqual(r.address.startswith("0x"), r.chain == "ethereum")

    def test_swissborg_labels_evm_addresses_on_ethereum_only(self):
        p = parse("swissborg")
        self.assertEqual(chains(p), {"bitcoin", "ethereum", "tron"})
        self.assertTrue(all(r.role.startswith("wallet ") for r in p.rows))

    def test_bitstamp_takes_its_own_date(self):
        p = parse("bitstamp")
        self.assertRegex(p.as_of, r"^\d{4}-\d{2}-\d{2}$")
        self.assertTrue(p.rows)

    def test_kraken_takes_only_the_custody_wallet_link(self):
        p = parse("kraken")
        self.assertEqual([(r.chain, r.address) for r in p.rows],
                         [("bitcoin", "bc1q56p075cgup705urqy2w8hwggcf7h7k039afh0g")])
        self.assertIn("kBTC", p.rows[0].role)
        with self.assertRaises(ValueError):
            ie.parse_kraken({"kraken.html": b"<p>kBTC contracts only</p>"})

    def test_block_takes_the_real_inputs_of_its_proofs(self):
        p = parse("block")
        self.assertEqual(p.invalid, [])
        self.assertEqual(p.as_of, "2026-09-23")
        by_role = {}
        for r in p.rows:
            self.assertEqual((r.chain, r.since), ("bitcoin", "2026-09-23"))
            by_role.setdefault(r.role.split(",")[0].split(" in Block")[0], set()).add(r.address)
        counts = sorted(len(v) for v in by_role.values())
        self.assertEqual(counts, [9, 29, 79])  # SQUARE, TREASURY, CUSTOMER
        every = set().union(*by_role.values())
        self.assertEqual(len(every), 117)  # no address in two reserves
        # the address the freshness and null inputs carry is not a reserve address
        self.assertNotIn("3MaNkMGRDhiiZQsJZxhXpC8MzPQFh7vUt8", every)
        self.assertTrue(all(a.startswith("3") for a in every))

    def test_block_refuses_a_transaction_of_another_shape(self):
        import io as _io, json as _json, zipfile as _zip
        buf = _io.BytesIO()
        with _zip.ZipFile(buf, "w") as z:
            z.writestr("x.json", _json.dumps({
                "cold_wallet_type": "CUSTOMER", "status": "COMPLETE", "created_at": "2026-09-23T00:00:00",
                "transactions": [{"signed_transaction_hex": "0100000001" + "11" * 32 + "00000000" + "00" + "ffffffff" + "00" + "00000000"}]}))
        with self.assertRaises(ValueError):
            ie.parse_block({"block.zip": buf.getvalue()})
        buf = _io.BytesIO()
        with _zip.ZipFile(buf, "w") as z:
            z.writestr("x.json", _json.dumps({"cold_wallet_type": "OTHER", "status": "COMPLETE",
                                              "created_at": "2026-09-23T00:00:00", "transactions": []}))
        with self.assertRaises(ValueError):
            ie.parse_block({"block.zip": buf.getvalue()})

    def test_a_bad_checksum_is_counted_not_stored(self):
        p = ie.Parsed()
        p.add("ethereum", "0x265cF1f73D2C49133D3FE4Ad76416072FC914042", "x")  # last digit changed
        p.add("bitcoin", "1BoatSLRHtKNngkdXEeobR76b53LETtpyX", "x")
        self.assertEqual(len(p.invalid), 2)
        self.assertEqual(p.rows, [])


class History(unittest.TestCase):
    def setUp(self):
        self.out = tempfile.mkdtemp()
        with open(os.path.join(self.out, "SOURCES.md"), "w") as f:
            f.write("# Sources\n\nkept text\n")
        self.src = tempfile.mkdtemp()
        shutil.copy(os.path.join(FIXTURES, "bybit.csv"), self.src)

    def tearDown(self):
        shutil.rmtree(self.out)
        shutil.rmtree(self.src)

    def pack(self):
        with open(os.path.join(self.out, "ex-bybit.toml"), "rb") as f:
            return tomllib.load(f)

    def test_an_address_dropped_by_the_exchange_is_kept_with_its_last_date(self):
        ie.run(SPECS["bybit"], self.out, "2026-11-01", self.src)
        first = self.pack()
        self.assertEqual(first["pack"]["basis"], "entity_published")
        self.assertEqual(first["pack"]["as_of"], "2026-11-01")
        self.assertTrue(all(g["listed_from"] == "2026-11-01" and "listed_to" not in g for g in first["group"]))
        total = sum(len(g.get(c, [])) for g in first["group"] for c in ie.CHAINS)

        # The next file lists one Tron row less.
        path = os.path.join(self.src, "bybit.csv")
        lines = read(path).splitlines()
        dropped = [line for line in lines if "-TRX," in line][0]
        lines.remove(dropped)
        write(path, "\n".join(lines) + "\n")
        summary = ie.run(SPECS["bybit"], self.out, "2026-12-01", self.src)
        self.assertIn("newly", summary)
        second = self.pack()
        ended = [g for g in second["group"] if "listed_to" in g]
        self.assertTrue(ended)
        for g in ended:
            self.assertEqual(g["listed_to"], "2026-11-01")  # the last file that listed it
            self.assertEqual(g["listed_from"], "2026-11-01")
            self.assertEqual(g["confidence"], "medium")
        still = [g for g in second["group"] if "listed_to" not in g]
        self.assertTrue(all(g["listed_from"] == "2026-11-01" for g in still))  # first date kept
        self.assertEqual(sum(len(g.get(c, [])) for g in second["group"] for c in ie.CHAINS), total)

        # Listed again later: a new listing from that date; and a third run changes nothing else.
        shutil.copy(os.path.join(FIXTURES, "bybit.csv"), self.src)
        ie.run(SPECS["bybit"], self.out, "2027-01-01", self.src)
        third = self.pack()
        self.assertFalse([g for g in third["group"] if "listed_to" in g])
        self.assertEqual({g["listed_from"] for g in third["group"]}, {"2026-11-01", "2027-01-01"})

    def test_a_file_that_drops_most_addresses_is_refused(self):
        ie.run(SPECS["bybit"], self.out, "2026-11-01", self.src)
        before = read(os.path.join(self.out, "ex-bybit.toml"))
        path = os.path.join(self.src, "bybit.csv")
        lines = read(path).splitlines()
        kept = [lines[0]] + [line for line in lines[1:] if "-TRX," in line]
        write(path, "\n".join(kept) + "\n")
        with self.assertRaises(ValueError):
            ie.run(SPECS["bybit"], self.out, "2026-12-01", self.src)
        self.assertEqual(read(os.path.join(self.out, "ex-bybit.toml")), before)
        ie.run(SPECS["bybit"], self.out, "2026-12-01", self.src, allow_shrink=True)

    def test_a_changed_format_is_refused(self):
        path = os.path.join(self.src, "bybit.csv")
        text = read(path).replace("0x", "0y")
        write(path, text)
        with self.assertRaises(ValueError):
            ie.run(SPECS["bybit"], self.out, "2026-12-01", self.src)
        self.assertFalse(os.path.exists(os.path.join(self.out, "ex-bybit.toml")))

    def test_sources_section_is_replaced_not_appended(self):
        ie.run(SPECS["bybit"], self.out, "2026-11-01", self.src)
        ie.write_sources(self.out)
        ie.write_sources(self.out)
        text = read(os.path.join(self.out, "SOURCES.md"))
        self.assertEqual(text.count("## Exchanges' own wallet publications"), 1)
        self.assertIn("kept text", text)
        self.assertIn("`ex-bybit`", text)


if __name__ == "__main__":
    unittest.main()
