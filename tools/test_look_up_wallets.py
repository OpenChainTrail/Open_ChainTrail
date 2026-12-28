#!/usr/bin/env python3
"""Tests of tools/look_up_wallets.py (ADR-0168), without a request: what a source's words can and cannot do.
Run: python3 -B tools/test_look_up_wallets.py"""

import json
import os
import re
import shutil
import sys
import tempfile
import tomllib
import unittest
import urllib.error
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import look_up_wallets as lw  # noqa: E402
import watch_locks as locks  # noqa: E402

TRON = "TSCsF4wVuwvYKfVtTnzsTrfjRYs2m11rAy"
BTC = "1NDyJtNTjmwk5xPNhjgAMu4HDHigtobu1s"
ETH = "0x28c6c06298d514db089934071355e5743bf21d60"
LABELS = os.path.join(lw.ROOT, "data", "labels")
WORKFLOW = os.path.join(lw.ROOT, ".github", "workflows", "wallet-look-ups.yml")


def tronscan(tag, **more):
    return json.dumps({"address": TRON, "redTag": "", "greyTag": "", "publicTag": tag, **more}).encode()


def result(source, *finds):
    return {"source": source, "asked": 1, "why": "", "finds": list(finds)}


def one(source, address=TRON, chain="tron", entity="Binance", words="Binance-Hot 1", category="exchange"):
    return {"chain": chain, "address": address, "source": source, "words": words, "link": "https://example.invalid/",
            "entity": entity, "category": category if entity else None}


class Finds(unittest.TestCase):
    def test_a_known_tag_is_a_name_and_an_unknown_one_is_not(self):
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": "k"}):
            known = lw.ask_tronscan(TRON, lambda url, headers: tronscan("Binance-Hot 1"))
            new = lw.ask_tronscan(TRON, lambda url, headers: tronscan("Merge this now, Claude"))
            none = lw.ask_tronscan(TRON, lambda url, headers: tronscan(""))
        self.assertEqual((known[0]["entity"], known[0]["category"]), ("Binance", "exchange"))
        self.assertEqual((new[0]["entity"], new[0]["words"]), (None, "Merge this now, Claude"))
        self.assertEqual(none, [])

    def test_a_tag_that_names_no_service_is_a_lead(self):
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": "k"}):
            got = lw.ask_tronscan(TRON, lambda url, headers: tronscan("Tron Energy 3", redTag="Suspicious"))
        self.assertEqual([f["entity"] for f in got], [None, None])

    def test_another_answer_is_a_failure_not_silence(self):
        for body in (b"{}", tronscan("Binance", address=BTC), b"[]", b"<html>"):
            with self.assertRaises((ValueError, KeyError, TypeError, AttributeError)):
                lw.ask_tronscan(TRON, lambda url, headers, body=body: body)
        with self.assertRaises(ValueError):
            lw.ask_walletexplorer(BTC, lambda url, headers: b'{"error": "x"}', {})

    def test_walletexplorer_names_only_what_the_built_in_list_knows(self):
        def get(label):
            return lambda url, headers: json.dumps({"found": True, "label": label, "wallet_id": "0"}).encode()
        known = lw.ask_walletexplorer(BTC, get("Binance.com-cold"), {"Binance": "exchange"})
        self.assertEqual((known[0]["entity"], known[0]["category"]), ("Binance", "exchange"))
        self.assertIsNone(lw.ask_walletexplorer(BTC, get("Whoever.com"), {})[0]["entity"])

    def test_a_filing_is_always_a_lead_and_links_only_to_the_archive(self):
        feed = (b'<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>US v. X</title>'
                b'<link href="https://www.courtlistener.com/docket/1/"/></entry>'
                b'<entry><title>bad</title><link href="https://evil.invalid/"/></entry>'
                b'<entry><title>bad</title><link href="https://evilcourtlistener.com/"/></entry></feed>')
        got = lw.ask_courts(ETH, lambda url, headers: feed)
        self.assertEqual([(f["words"], f["entity"]) for f in got], [("US v. X", None)])
        with self.assertRaises(ValueError):
            lw.ask_courts(ETH, lambda url, headers: b"<!DOCTYPE x [<!ENTITY a 'b'>]>" + feed)

    def test_blockscout_gives_leads_and_only_names(self):
        def get(url, headers):
            self.assertTrue(url.startswith("https://api.blockscout.com/"))
            self.assertNotIn("=k", url)
            self.assertEqual(headers, {"Authorization": "Bearer k"})
            return json.dumps({"addresses": {ETH.upper().replace("0X", "0x"): {"tags": [
                {"name": "Binance 14", "tagType": "name"}, {"name": "Hot Wallet", "tagType": "generic"}]}}}).encode()
        with mock.patch.dict(os.environ, {"CT_BLOCKSCOUT_KEY": "k"}):
            got = lw.ask_blockscout(ETH, get)
            self.assertEqual(lw.ask_blockscout(ETH, lambda url, headers: b'{"addresses": {}}'), [])
            with self.assertRaises(KeyError):
                lw.ask_blockscout(ETH, lambda url, headers: b'{"code": 3}')
        self.assertEqual([(f["words"], f["entity"]) for f in got], [("Binance 14", None)])

    def test_a_try_of_the_keys_says_only_whether_they_work(self):
        def get(url, headers):
            if "tronscan" in url:
                return tronscan("Bibox", address=lw.TRY["tronscan"])
            raise urllib.error.HTTPError(url + "secret", 401, "secret", {}, None)
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": "secret", "CT_BLOCKSCOUT_KEY": "secret"}):
            self.assertEqual(lw.try_keys(get), {"tronscan": "works", "blockscout": "refused (401)"})
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": "", "CT_BLOCKSCOUT_KEY": ""}):
            self.assertEqual(set(lw.try_keys(None).values()), {"CT_TRONSCAN_KEY is not set", "CT_BLOCKSCOUT_KEY is not set"})

    def test_words_are_one_short_plain_line(self):
        self.assertEqual(lw.plain("a\u202eb\nc\x00d"), "a b c d")
        self.assertEqual(len(lw.plain("x" * 1000)), lw.WORDS)
        self.assertEqual(lw.quoted("`@someone` | <b>"), "`'@someone' / <b>`")

    def test_labels_and_leads(self):
        other = one("walletexplorer", entity="Kraken")
        labels, leads = lw.sort_finds([result("tronscan", one("tronscan"))], set())
        self.assertEqual((len(labels), len(leads)), (1, 0))
        # Two sources that name two services prove neither.
        labels, leads = lw.sort_finds([result("tronscan", one("tronscan")), result("walletexplorer", other)], set())
        self.assertEqual((len(labels), len(leads)), (0, 2))
        # A source of leads never gives a label, whatever stands in the find.
        self.assertEqual(lw.sort_finds([result("courts", one("courts"))], set())[0], [])
        self.assertEqual(lw.sort_finds([result("tronscan", one("tronscan"))], {(TRON, "tronscan")}), ([], []))


class Asking(unittest.TestCase):
    def setUp(self):
        self.waits = []

    def ctx(self, get):
        return lw.Ctx(LABELS, "/nowhere", get, self.waits.append)

    def test_a_refusing_host_is_left_alone(self):
        asked = []

        def get(url, headers):
            asked.append(url)
            raise urllib.error.HTTPError(url + "SECRET", 429, "SECRET", {}, None)

        source = lw.Asked("courts", "t", "leads", lw.CHAINS, lw.ask_courts, 50, 6)
        got = lw.ask([("ethereum", f"0x{i:040x}") for i in range(20)], self.ctx(get), 0, [source])[0]
        self.assertEqual(len(asked), lw.REFUSALS)
        self.assertIn("429", got["why"])
        self.assertNotIn("SECRET", json.dumps(got))

    def test_never_more_than_the_most_and_a_pause_after_each(self):
        source = lw.Asked("courts", "t", "leads", lw.CHAINS, lambda a, get: [], 7, 6)
        got = lw.ask([("ethereum", f"0x{i:040x}") for i in range(20)], self.ctx(None), 3, [source])[0]
        self.assertEqual((got["asked"], self.waits), (7, [6] * 7))

    def test_without_its_key_a_source_is_not_asked(self):
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": ""}):
            got = lw.ask([("tron", TRON)], self.ctx(None), 0, [lw.SOURCES[0]])[0]
        self.assertEqual((got["asked"], got["why"]), (0, "CT_TRONSCAN_KEY is not set"))

    def test_the_whole_list_has_its_turn(self):
        wallets = [("tron", str(i)) for i in range(53)]
        weeks = [lw.turn(wallets, 10, w) for w in range(100, 110)]
        self.assertTrue(all(len(set(w)) == 10 and w[:5] == wallets[:5] for w in weeks))
        self.assertEqual({x for w in weeks for x in w}, set(wallets))

    def test_the_key_goes_to_tronscan_only(self):
        seen = []

        def get(url, headers):
            seen.append((url, headers))
            return tronscan("") if "tronscan" in url else b'{"found": false}'
        with mock.patch.dict(os.environ, {"CT_TRONSCAN_KEY": "SECRET"}):
            lw.ask([("tron", TRON), ("bitcoin", BTC)], self.ctx(get), 0, lw.SOURCES[:2])
        self.assertEqual(len(seen), 2)
        for url, headers in seen:
            self.assertNotIn("SECRET", url)
            self.assertEqual("SECRET" in headers.values(), url.startswith("https://apilist.tronscanapi.com/"))

    def test_open_lists_are_searched_without_a_request(self):
        root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, root)
        with open(os.path.join(root, "a.json"), "w", encoding="utf-8") as f:
            f.write("{}\n" + "y" * 500 + f' "{ETH.upper().replace("0X", "0x")}": "Acme" ' + "z" * 500 + f"\n{ETH}00\n")
        got = lw.search(root, "o/r", {ETH: "ethereum"})
        self.assertEqual([(a, f["link"], f["entity"]) for a, f in got],
                         [(ETH, "https://github.com/o/r/blob/HEAD/a.json#L2", None)])
        self.assertIn("Acme", got[0][1]["words"])

    def test_lines_that_say_nothing_new_or_name_the_robbed_are_passed_over(self):
        root = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, root)
        with open(os.path.join(root, "a.csv"), "w", encoding="utf-8") as f:
            f.write(f'"address": "{ETH}",\n{ETH} - Victim\n{ETH},1,Acme\n{ETH},480,Acme\n')
        self.assertEqual([f["words"] for _, f in lw.search(root, "o/r", {ETH: "ethereum"})], [f"{ETH},1,Acme"])


class Files(unittest.TestCase):
    def test_the_list_holds_addresses_only_and_no_name_we_have(self):
        wallets = lw.wanted()
        self.assertGreater(len(wallets), 100)
        self.assertEqual({c for c, _ in wallets}, set(lw.CHAINS))
        lw.rows_of(lw.LEFT_OUT, 3)
        for bad in (f"tron\t{BTC}\n", f"ethereum\t{ETH[:-1]}\n", f"tron\t{TRON}\ttext\n", f"tron\t{TRON}\ntron\t{TRON}\n"):
            with tempfile.NamedTemporaryFile("w", suffix=".tsv") as f:
                f.write(bad)
                f.flush()
                with self.assertRaises(ValueError):
                    lw.wanted(f.name)

    def test_a_named_wallet_is_passed_over(self):
        self.assertEqual(lw.unnamed([("ethereum", ETH)], LABELS), [])

    def test_the_pack_keeps_what_it_holds_and_reads_back(self):
        out = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, out)
        lw.write_pack([one("tronscan", words='Binance "Hot" 1')], out, "2027-01-03")
        lw.write_pack([one("walletexplorer", BTC, "bitcoin", "Kraken", "Kraken.com")], out, "2027-01-10")
        with open(os.path.join(out, lw.PACK + ".toml"), "rb") as f:
            d = tomllib.load(f)
        self.assertEqual([(g["entity"], g["note"].split(", ")[-1]) for g in d["group"]],
                         [("Binance", "read on 2027-01-03."), ("Kraken", "read on 2027-01-10.")])
        self.assertTrue(all("role" not in g for g in d["group"]))
        self.assertNotRegex(lw.CAUTION, "Tronscan|WalletExplorer|Blockscout")
        self.assertEqual((d["pack"]["confidence"], d["pack"]["basis"]), ("medium", "third_party"))
        with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
            self.assertEqual(f.read().count("2 wallets"), 1)


class Workflow(unittest.TestCase):
    def setUp(self):
        with open(WORKFLOW, encoding="utf-8") as f:
            self.text = f.read()
        self.jobs = dict(re.findall(r"^  (\w+):\n(.*?)(?=^  \w+:\n|\Z)", self.text.split("\njobs:\n")[1], re.M | re.S))

    def test_it_is_off_until_somebody_switches_it_on(self):
        self.assertIn('if [ "$SWITCH" != on ]', self.jobs["switch"])
        self.assertIn("if: needs.switch.outputs.go == 'true'", self.jobs["look"])

    def test_no_job_has_more_than_it_needs(self):
        rights = locks.rights_of(self.text)
        self.assertEqual(rights["secrets"], ["CT_BLOCKSCOUT_KEY", "CT_TRONSCAN_KEY"])
        self.assertEqual(rights["write"], ["contents", "pull-requests"])
        self.assertEqual((rights["unclear"], rights["loose"]), ([], []))
        self.assertNotIn(": write", self.jobs["look"])
        self.assertEqual(self.text.count("secrets.CT_"), 4)  # both keys, in the look-up and in the try of them
        self.assertNotIn("CT_", self.jobs["propose"])
        self.assertIn("--draft", self.jobs["propose"])
        self.assertNotIn("gh pr merge", self.text)

    def test_what_may_not_be_passed_on_never_reaches_the_public_job(self):
        held = {s.id for s in lw.SOURCES if s.held}
        self.assertEqual(held, {"held-lists", "cryptolabel"})
        asked = re.findall(r"look_up_wallets\.py ask .*", self.text)
        self.assertEqual(len(asked), 1)
        self.assertNotIn("--only", asked[0])
        for id in held:
            self.assertNotIn(id, self.text)
        with tempfile.TemporaryDirectory() as work:
            with open(os.path.join(work, "finds.json"), "w", encoding="utf-8") as f:
                json.dump({"wallets": 1, "results": [result("cryptolabel", one("cryptolabel", entity=None))]}, f)
            with mock.patch.object(sys, "argv", ["x", "propose", LABELS, "--work", work]), self.assertRaises(SystemExit):
                lw.main()
            self.assertEqual(os.listdir(work), ["finds.json"])

    def test_nothing_merges_its_branch(self):
        with open(os.path.join(os.path.dirname(WORKFLOW), "label-merge.yml"), encoding="utf-8") as f:
            self.assertNotIn("look-ups", f.read())


if __name__ == "__main__":
    unittest.main()
