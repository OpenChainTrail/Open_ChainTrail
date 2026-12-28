#!/usr/bin/env python3
"""Tests of tools/import_exchanges.py on trimmed copies of the exchanges' real files
(tools/fixtures/exchanges). Run: python3 -B tools/test_import_exchanges.py"""

import io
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


def fixture(source):
    with open(os.path.join(FIXTURES, SPECS[source]["file"]), "rb") as f:
        return f.read()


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
        # Read off the fixture by hand (not from the importer's own constants): two rows per
        # network and coin kept, 18 in all.
        self.assertEqual(len(p.rows), 18)
        for address in ("13jTtHxBPFwZkaCdm6BwJMMJkqvTpBZccw",  # BTC, Non Staking, OKX
                        "0x08f619716db7c6245401b543e59acac1d25cb483",  # USDC above the minimum
                        "TA98tGZaBJbkgEp7uJ7axN2LMDNcneUbss"):  # USDT-TRC20 above the minimum
            self.assertIn(address.lower(), taken)
        for address in ("bc1qnsxwx2l93fuph34qv7s0yykhy8r602d2rey3yeq47g55t8hg3fqsacglv8",  # staking
                        "TAmZD3sFs7vQY2XRbn7SCvwEonymFiXosv",  # TRX Native Staking
                        "0x00038b73e7322d7f4ad657060082530193092941",  # USDC 2.42, under the minimum
                        "T9yDAetscsguc98na99GfA77WpiRahPFB4",  # USDT-TRC20 225, under the minimum
                        "361SutatvucBNkTBZvmNPaXThLbDm1XK5i",  # signed as Okcoin
                        "1217WGT7RzfLP2bJ7ZAeCAVUdKYW2cEG4k2UeJdFKRLB"):  # SOL, not our network
            self.assertNotIn(address.lower(), taken)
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
        self.assertEqual(len(p.rows), 69)
        self.assertTrue(all(r.role == "reserve wallet" for r in p.rows))
        # A `<COIN>(ALL)` total row is never read, even one that carries an address.
        totals = ie.parse_bybit({"bybit.csv": b"Coin,Height,Amount,Address\n"
                                 b"A(ALL),-,1,0xf89d7b9c864f589bbF53a82105107622B35EaA40\n"
                                 b"USDT-Ethereum(ALL),-,1,0xf89d7b9c864f589bbF53a82105107622B35EaA40\n"})
        self.assertEqual(totals.rows, [])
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

    def test_bitget_takes_the_protection_funds_bitcoin_wallets(self):
        p = parse("bitget")
        self.assertEqual([(r.chain, r.address) for r in p.rows], [
            ("bitcoin", "3AZHcgLnJL5C5xKo33mspyHpQX7x4H5bBw"),
            ("bitcoin", "3KUwtHc5UhWQ76z6WrZRQHHVTZMuUWiZcU"),
            ("bitcoin", "3H6JnFoz5jcoATKQ83BuQ3cUUCHswqfgtG"),
        ])
        self.assertEqual(p.invalid, [])
        self.assertIn("Protection Fund", p.rows[0].role)
        script = fixture("bitget")
        # No list, or a link of another form in it: an error, never an empty or partial pack.
        with self.assertRaises(ValueError):
            ie.parse_bitget({"bitget.js": script.replace(b"walletList", b"wallets")})
        with self.assertRaises(ValueError):
            ie.parse_bitget({"bitget.js": script.replace(
                b"https://blockchair.com/bitcoin/address/3KUw", b"https://example.org/address/3KUw")})

    def test_bitget_finds_the_script_the_fund_page_names(self):
        asked = []

        def get(url):
            asked.append(url)
            if url.endswith("/protection-fund"):
                return b'<script src="/general-landing-static/client/js/pages-protection-fund.c412f16f7e2d244cc4d6.chunk.js">'
            return b"the script"

        saved, ie.PAUSE_SECONDS = ie.PAUSE_SECONDS, 0
        try:
            self.assertEqual(ie.fetch_bitget(None, get), {"bitget.js": b"the script"})
            with self.assertRaises(ValueError):
                ie.fetch_bitget(None, lambda _url: b"<html>no script</html>")
        finally:
            ie.PAUSE_SECONDS = saved
        self.assertEqual(asked[1], "https://www.bitget.com/general-landing-static/client/js/"
                                   "pages-protection-fund.c412f16f7e2d244cc4d6.chunk.js")

    def test_coinswitch_takes_our_chains_and_leaves_other_companies_out(self):
        p = parse("coinswitch")
        self.assertEqual(p.as_of, "2026-05-25")  # the post's own day, not the run's
        self.assertEqual(p.invalid, [])
        self.assertTrue({"ethereum", "bitcoin"} <= chains(p) <= set(ie.CHAINS))
        page = read(os.path.join(FIXTURES, "coinswitch.html"))
        taken = {r.address.lower() for r in p.rows}
        self.assertEqual(len(taken), len(p.rows))
        for left in ie.COINSWITCH_NOT:
            self.assertIn(left, page.lower())
            self.assertNotIn(left, taken)
        for other in ("another post", "<p>Proof of Reserves</p> without a link"):
            with self.assertRaises(ValueError):
                ie.parse_coinswitch({"coinswitch.html": other.encode()})

    def test_hotcoin_takes_the_fund_but_not_the_disputed_address(self):
        p = parse("hotcoin")
        self.assertEqual(p.invalid, [])
        by_chain = {c: sum(r.chain == c for r in p.rows) for c in chains(p)}
        self.assertEqual(by_chain, {"bitcoin": 3, "ethereum": 2, "tron": 4})
        with self.assertRaises(ValueError):
            ie.parse_hotcoin({"hotcoin.html": b"<html>something else</html>"})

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

    def test_a_binance_address_listed_again_starts_on_the_run_date(self):
        # Binance states a creation date for each wallet (`since`). A wallet the pack saw end and
        # now sees again is listed from the run's date, not from that creation date: the pack
        # never hides the time it recorded the wallet as no longer listed.
        r = parse("binance").rows[0]
        self.assertTrue(r.since)
        parsed = ie.Parsed()
        parsed.add(r.chain, r.address, r.role, since=r.since)
        key = (r.chain, parsed.rows[0].address)
        ended = {key: {"role": r.role, "listed_from": "2026-10-01", "listed_to": "2026-11-01"}}
        now, _ = ie.merge(ended, "2026-12-01", parsed, "2027-01-01")
        self.assertEqual(now[key], {"role": r.role, "listed_from": "2027-01-01", "listed_to": None})
        # Never ended: the first date kept; new to the pack: Binance's own date.
        listed = {key: {"role": r.role, "listed_from": "2026-10-01", "listed_to": None}}
        self.assertEqual(ie.merge(listed, "2026-12-01", parsed, "2027-01-01")[0][key]["listed_from"], "2026-10-01")
        self.assertEqual(ie.merge({}, None, parsed, "2027-01-01")[0][key]["listed_from"], r.since)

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


class Replay(unittest.TestCase):
    """--replay: a pack's history rebuilt from the exchange's earlier files, oldest first."""

    def setUp(self):
        self.out = tempfile.mkdtemp()
        write(os.path.join(self.out, "SOURCES.md"), "# Sources\n")
        self.dir = tempfile.mkdtemp()
        lines = read(os.path.join(FIXTURES, "bybit.csv")).splitlines()
        self.dropped = [line for line in lines if "-TRX," in line][0]
        # Newest last: the second file lists one Tron row less, the third has it back.
        write(os.path.join(self.dir, "2025-06-01.bybit.csv"), "\n".join(lines) + "\n")
        write(os.path.join(self.dir, "2025-07-01.bybit.csv"),
              "\n".join(line for line in lines if line != self.dropped) + "\n")
        write(os.path.join(self.dir, "2025-08-01.bybit.csv"), "\n".join(lines) + "\n")
        write(os.path.join(self.dir, "2025-08-01.okx.csv"), "not Bybit's\n")  # another source

    def tearDown(self):
        shutil.rmtree(self.out)
        shutil.rmtree(self.dir)

    def pack(self):
        with open(os.path.join(self.out, "ex-bybit.toml"), "rb") as f:
            return tomllib.load(f)

    def test_files_are_read_oldest_first_each_on_its_date(self):
        self.assertEqual([d for d, _ in ie.replay_files(self.dir, SPECS["bybit"])],
                         ["2025-06-01", "2025-07-01", "2025-08-01"])
        lines = ie.replay(SPECS["bybit"], self.out, self.dir)
        self.assertEqual(len(lines), 3)
        self.assertTrue(lines[1].startswith("2025-07-01: ex-bybit:") and "1 newly" not in lines[0])
        d = self.pack()
        self.assertEqual(d["pack"]["as_of"], "2025-08-01")
        # Ended in July, listed again in August: a new listing from then; the rest since June.
        self.assertEqual({g["listed_from"] for g in d["group"]}, {"2025-06-01", "2025-08-01"})
        self.assertFalse([g for g in d["group"] if "listed_to" in g])

    def test_an_address_last_listed_in_an_earlier_file_ends_on_that_files_date(self):
        os.remove(os.path.join(self.dir, "2025-08-01.bybit.csv"))
        ie.replay(SPECS["bybit"], self.out, self.dir)
        ended = [g for g in self.pack()["group"] if "listed_to" in g]
        self.assertTrue(ended)
        for g in ended:
            self.assertEqual((g["listed_from"], g["listed_to"], g["confidence"]),
                             ("2025-06-01", "2025-06-01", "medium"))

    def test_a_pack_newer_than_the_files_is_refused(self):
        ie.run(SPECS["bybit"], self.out, "2026-12-01", FIXTURES)
        before = read(os.path.join(self.out, "ex-bybit.toml"))
        with self.assertRaises(ValueError):
            ie.replay(SPECS["bybit"], self.out, self.dir)
        self.assertEqual(read(os.path.join(self.out, "ex-bybit.toml")), before)

    def test_a_file_refused_halfway_leaves_no_pack(self):
        write(os.path.join(self.dir, "2025-07-01.bybit.csv"),
              read(os.path.join(FIXTURES, "bybit.csv")).replace("0x", "0y"))
        with self.assertRaises(ValueError):
            ie.replay(SPECS["bybit"], self.out, self.dir)
        self.assertFalse(os.path.exists(os.path.join(self.out, "ex-bybit.toml")))


class OkxHistory(unittest.TestCase):
    """An OKX address the pack holds stays listed while OKX lists it, even when its balance falls
    under the bulk-coin threshold; it ends only when the file no longer lists it."""

    ADDRESS = "0x11b113383ce08e84001dc614f141ae4c27221e31"  # one USDC row, 41,144.5179

    def setUp(self):
        self.out = tempfile.mkdtemp()
        write(os.path.join(self.out, "SOURCES.md"), "# Sources\n")
        self.src = tempfile.mkdtemp()
        shutil.copy(os.path.join(FIXTURES, "okx.csv"), self.src)
        self.csv = os.path.join(self.src, "okx.csv")

    def tearDown(self):
        shutil.rmtree(self.out)
        shutil.rmtree(self.src)

    def group_of(self):
        with open(os.path.join(self.out, "ex-okx.toml"), "rb") as f:
            d = tomllib.load(f)
        found = [g for g in d["group"] if self.ADDRESS in g.get("ethereum", [])]
        self.assertEqual(len(found), 1)
        return found[0]

    def test_a_balance_under_the_threshold_does_not_end_a_listing(self):
        ie.run(SPECS["okx"], self.out, "2026-11-01", self.src)
        self.assertNotIn("listed_to", self.group_of())
        write(self.csv, read(self.csv).replace(f"{self.ADDRESS},41144.517900", f"{self.ADDRESS},12.5"))
        ie.run(SPECS["okx"], self.out, "2026-12-01", self.src)
        g = self.group_of()
        self.assertNotIn("listed_to", g)
        self.assertEqual(g["listed_from"], "2026-11-01")
        # The row gone from the file: now it ends, with the last date that listed it.
        lines = [line for line in read(self.csv).splitlines() if self.ADDRESS not in line]
        write(self.csv, "\n".join(lines) + "\n")
        ie.run(SPECS["okx"], self.out, "2027-01-01", self.src)
        self.assertEqual(self.group_of()["listed_to"], "2026-12-01")

    def test_a_new_address_under_the_threshold_is_not_admitted(self):
        write(self.csv, read(self.csv).replace(f"{self.ADDRESS},41144.517900", f"{self.ADDRESS},12.5"))
        ie.run(SPECS["okx"], self.out, "2026-11-01", self.src)
        self.assertNotIn(self.ADDRESS, read(os.path.join(self.out, "ex-okx.toml")))


class Fetching(unittest.TestCase):
    def setUp(self):
        self.sleep = ie.time.sleep
        ie.time.sleep = lambda _s: None

    def tearDown(self):
        ie.time.sleep = self.sleep

    def test_bybit_reads_an_earlier_month_only_when_the_file_is_not_there(self):
        import urllib.error
        asked = []

        def missing_then_found(url):
            asked.append(url)
            if len(asked) == 1:
                raise urllib.error.HTTPError(url, 404, "Not Found", {}, None)
            return b"file"

        self.assertEqual(ie.fetch_bybit("2026-12-17", missing_then_found), {"bybit.csv": b"file"})
        self.assertTrue(asked[0].endswith("_202612.csv") and asked[1].endswith("_202611.csv"))

        # Bybit's store answers a month it has no file for with 403 and an AccessDenied document.
        asked.clear()
        denied = (b'<?xml version="1.0" encoding="UTF-8"?>\n<Error><Code>AccessDenied</Code>'
                  b'<Message>Access Denied</Message></Error>')

        def not_published_yet(url):
            asked.append(url)
            if len(asked) == 1:
                raise urllib.error.HTTPError(url, 403, "Forbidden", {}, io.BytesIO(denied))
            return b"file"

        self.assertEqual(ie.fetch_bybit("2027-01-03", not_published_yet), {"bybit.csv": b"file"})
        self.assertTrue(asked[1].endswith("_202612.csv"))

        def forbidden(url):
            raise urllib.error.HTTPError(url, 403, "Forbidden", {}, io.BytesIO(b"blocked"))

        with self.assertRaises(urllib.error.HTTPError):
            ie.fetch_bybit("2026-12-17", forbidden)

        def timeout(_url):
            raise TimeoutError("timed out")

        with self.assertRaises(TimeoutError):
            ie.fetch_bybit("2026-12-17", timeout)

        def refused(url):
            raise urllib.error.HTTPError(url, 503, "Unavailable", {}, None)

        with self.assertRaises(urllib.error.HTTPError):
            ie.fetch_bybit("2026-12-17", refused)

    def test_bitstamp_refuses_a_list_longer_than_its_page_limit(self):
        import json
        pages = []

        def always_new(_url):
            pages.append(1)
            return json.dumps({"last_update": 1, "wallets": {"BTC": [
                {"address": f"a{len(pages)}", "network": "bitcoin"}]}}).encode()

        with self.assertRaises(ValueError):
            ie.fetch_bitstamp("2026-12-17", always_new)
        self.assertEqual(len(pages), ie.BITSTAMP_MAX_PAGES)

        def two_pages(url):
            n = int(url.rsplit("=", 1)[1])
            items = [{"address": f"a{min(n, 2)}", "network": "bitcoin"}]
            return json.dumps({"last_update": 1, "wallets": {"BTC": items}}).encode()

        got = json.loads(ie.fetch_bitstamp("2026-12-17", two_pages)["bitstamp.json"])
        self.assertEqual(len(got["wallets"]["BTC"]), 2)

    def test_okx_reads_the_highest_version_of_the_newest_snapshot_it_serves(self):
        import urllib.error
        import zipfile
        base = "https://static.okx.com/cdn/okx/por/chain/por_csv_"
        page = (f'<a href="{base}2026110100_V1.zip"></a><a href="{base}2026120300_V1.zip"></a>'
                f'"download":"{base}2026120300_V2.zip"').encode()
        archive = io.BytesIO()
        with zipfile.ZipFile(archive, "w") as z:
            z.writestr("por.csv", "coin,Type,Network,Snapshot Height,address,amount,message\n")
        asked = []

        def served(url, missing=("2026120300_V2",)):
            asked.append(url)
            if url.endswith("/download"):
                return page
            if any(m in url for m in missing):
                raise urllib.error.HTTPError(url, 404, "Not Found", {}, None)
            return archive.getvalue()

        got = ie.fetch_okx("2026-12-20", served)
        self.assertIn(b"Snapshot Height", got["okx.csv"])
        # The newest snapshot's V2 first, then its V1; never the month before.
        self.assertEqual([u.rsplit("_", 2)[-2:] for u in asked[1:]],
                         [["2026120300", "V2.zip"], ["2026120300", "V1.zip"]])

        def none_served(url):
            return served(url, missing=("2026120300",))

        with self.assertRaises(ValueError):
            ie.fetch_okx("2026-12-20", none_served)

        def refused(url):
            if url.endswith("/download"):
                return page
            raise urllib.error.HTTPError(url, 503, "Unavailable", {}, None)

        with self.assertRaises(urllib.error.HTTPError):
            ie.fetch_okx("2026-12-20", refused)


if __name__ == "__main__":
    unittest.main()
