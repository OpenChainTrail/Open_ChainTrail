#!/usr/bin/env python3
"""Tests of tools/live_check.py, without a request. Run: python3 -B tools/test_live_check.py"""

import contextlib
import copy
import datetime
import hashlib
import io
import json
import os
import re
import sys
import tempfile
import time
import unittest
import zipfile
from unittest import mock

import live_check as live

WORKFLOWS = os.path.join(live.ROOT, ".github", "workflows")
RATE = "rate limited by api.trongrid.io; try again later or use your own node"
DOWN = "mainnet.infura.io unavailable: error sending request: operation timed out"
ODD = "unexpected response from api.trongrid.io: missing field `data`"

# Prints what the test put in its folder for this chain and try, and notes how it was called.
PROGRAM = """#!%s
import json, os, sys, time
folder, chain = os.environ["FAKE"], sys.argv[3]
with open(os.path.join(folder, "calls"), "a+") as file:
    file.write(chain + "\\n")
    file.seek(0)
    number = file.read().split().count(chain)
with open(os.path.join(folder, f"{chain}-{number}.keys"), "w") as file:
    json.dump({name: value for name, value in os.environ.items() if name.startswith("CT_")}, file)
with open(os.path.join(folder, f"{chain}-{number}.answer")) as file:
    out, err, wait = json.load(file)
time.sleep(wait)
sys.stdout.write(out)
sys.stderr.write(err)
sys.exit(1 if err else 0)
"""


def of(chain):
    return live.stored(live.PAYMENTS[chain])


def check(*findings, confirmed=5, gaps=()):
    none = {"checked": 0, "proved": 0, "agreed": 0, "mismatched": 0, "unverified": 0}
    return {
        "transactions": {**none, "checked": 5, "agreed": confirmed},
        "spends": none, "addresses": none, "histories": none, "gaps": list(gaps),
        "findings": [{"severity": s, "subject": "a", "detail": d} for s, d in findings],
    }


def answer(report, *findings, **more):
    return json.dumps({"report": report, "verification": check(*findings, **more)})


class Payments(unittest.TestCase):
    def test_one_per_chain_as_the_manifests_have_them(self):
        self.assertEqual(sorted(live.PAYMENTS), ["arb", "base", "btc", "eth", "op", "tron"])
        long = {"btc": "bitcoin", "eth": "ethereum", "arb": "arbitrum", "op": "optimism"}
        for chain, payment in live.PAYMENTS.items():
            folder, name = payment["stored"].split("/")
            with open(os.path.join(live.SETS, folder, "manifest.json"), encoding="utf-8") as file:
                entry = next(one for one in json.load(file)["traces"] if one["id"] == name)
            with open(os.path.join(live.SETS, payment["stored"] + ".json.gz"), "rb") as file:
                self.assertEqual(hashlib.sha256(file.read()).hexdigest(), entry["sha256"], payment["stored"])
            trace = of(chain)
            self.assertEqual(trace["config"]["as_of_height"], entry["as_of"])
            self.assertEqual(trace["kind"], "bitcoin" if chain == "btc" else "account")
            if chain != "btc":
                self.assertEqual(trace["seed"]["to"]["chain"], long.get(chain, chain))

    def test_no_result_can_change_with_time(self):
        for chain in live.PAYMENTS:
            report = of(chain)["report"]
            for lead in report["leads"]:
                # What was left at an address is said of a block, not of today; an unspent coin has no such line.
                if lead["kind"]["kind"] == "at_rest":
                    self.assertIn(f"as of block {report['config']['as_of_height']}", lead["title"])
                self.assertNotIn("to date", json.dumps(lead))
            self.assertEqual(live.unread(report), [], chain)
            # The command line cannot set how far a chain of small payments is followed: none may be on the way.
            self.assertFalse(report["stats"].get("chain_txs"), chain)


class Command(unittest.TestCase):
    def test_the_lines_that_were_tried_live(self):
        self.assertEqual(
            " ".join(live.command("chaintrail", "btc", of("btc"))),
            "chaintrail --json --no-cache btc trace d043acffbb029f5ea845288d9df58924d3caad40ef7efe87ceb86bc46c4ffd29 "
            "--vout 12 --max-hops 2 --max-txs 12 --as-of 578365 --no-labels --verify",
        )
        self.assertEqual(
            " ".join(live.command("chaintrail", "tron", of("tron"))),
            "chaintrail --json --no-cache tron trace a04fcd7b1d59aa9fdc08f3101438f77d10fc176146f3e5f1eedbf5adcb32e72c "
            "--to TQBsRckKRXLEC8foJhyhBqrBwfYM5BkEAa --token TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t --max-hops 2 "
            "--max-addresses 8 --max-history 20 --rule fifo --no-address-checks --as-of 20579374 --no-labels --verify",
        )

    def test_the_program_knows_every_option(self):
        with open(os.path.join(live.ROOT, "crates", "ct-cli", "src", "main.rs"), encoding="utf-8") as file:
            fields = set(re.findall(r"^\s+(\w+): ", file.read(), re.M))
        for chain in live.PAYMENTS:
            for word in live.command("chaintrail", chain, of(chain)):
                if word.startswith("--"):
                    self.assertIn(word[2:].replace("-", "_"), fields)

    def test_what_has_no_option_is_as_the_program_sets_it(self):
        usual = {"min_amount": None, "stop_confidence": "medium", "seed_share": None, "mixed_in": None,
                 "continued_from": None}
        said = {"direction", "max_hops", "max_txs", "max_addresses", "max_history", "rule", "check_addresses",
                "as_of_height", "max_chain_steps"}
        for chain in live.PAYMENTS:
            config = of(chain)["config"]
            self.assertEqual({k: v for k, v in config.items() if k not in said}, usual, chain)
            backward = config["direction"] == "backward"
            self.assertEqual("--backward" in live.command("chaintrail", chain, of(chain)), backward)


class Differences(unittest.TestCase):
    def test_the_same_result_has_none(self):
        for chain in live.PAYMENTS:
            report = of(chain)["report"]
            now = {**copy.deepcopy(report), "labels_seen": []}
            now["config"].pop("max_chain_steps", None)
            now["stats"].update(requests=99, addresses_checked=99)
            self.assertEqual(live.differences(report, now), [], chain)

    def test_every_other_change_is_seen(self):
        report = of("tron")["report"]
        for change, where in [
            (lambda r: r["leads"][0].update(seed_equivalent="1"), "leads[0].seed_equivalent: "),
            (lambda r: r["leads"][0]["claim"].update(kind="inference"), "leads[0].claim.kind: "),
            (lambda r: r["leads"].clear(), "leads: 1 stored, 0 now"),
            (lambda r: r["stats"].update(histories=3), "stats.histories: 2 stored, 3 now"),
            (lambda r: r["config"].update(rule="lifo"), 'config.rule: "fifo" stored, "lifo" now'),
            (lambda r: r.update(labels_seen=[{"entity": "x"}]), "labels_seen: 0 stored, 1 now"),
            (lambda r: r.update(new_field=[1]), "new_field: null stored, [1] now"),
            (lambda r: r.update(cut_short=True), "cut_short: null stored, true now"),
            (lambda r: r.update(stats=[]), "stats: {"),
            (lambda r: r.update(leads={}), "leads: [{"),
        ]:
            now = copy.deepcopy(report)
            change(now)
            found = live.differences(report, now)
            self.assertEqual(len(found), 1)
            self.assertTrue(found[0].startswith(where), found)

    def test_an_empty_field_is_one_that_is_left_out(self):
        report = of("tron")["report"]
        now = copy.deepcopy(report)
        now.update(added=[], other=0)
        del now["stats"]["swaps"]
        self.assertEqual(live.differences(report, now), [])
        del now["stats"]["histories"]
        self.assertEqual(live.differences(report, now), ["stats.histories: 2 stored, null now"])

    def test_an_end_named_by_a_label_is_compared_without_the_name(self):
        # As the engine answers without labels, replayed on 2026-12-24 with the bridge read as a contract.
        report = of("base")["report"]
        now = {**copy.deepcopy(report), "labels_seen": []}
        end = now["leads"][0]
        self.assertEqual(end["claim"]["kind"], "attribution")
        del end["bridge_exits"]
        end.update(title="Sent to a contract: L2StandardBridge (not identified)", category="unknown_service")
        end["claim"] = {"kind": "inference", "heuristic": "account.contract", "confidence": "high", "evidence": ["x"]}
        self.assertEqual(live.differences(report, now), [])
        end["amount"] = "1"
        self.assertEqual(len(live.differences(report, now)), 1)
        # An end that no label named is compared whole.
        now = {**copy.deepcopy(report), "labels_seen": []}
        now["leads"][1]["title"] = "another"
        self.assertEqual(len(live.differences(report, now)), 1)


class Judge(unittest.TestCase):
    def setUp(self):
        self.trace = of("tron")
        self.report = self.trace["report"]

    def judge(self, out, err=""):
        outcome, why, stands = live.judge(self.trace, out, err)
        return outcome, why, stands

    def test_as_stored_and_confirmed(self):
        self.assertEqual(self.judge(answer(self.report)), (live.FINE, [], False))
        # What the second source cannot confirm by its nature is noted, not counted against it.
        self.assertEqual(self.judge(answer(self.report, gaps=["fees"])), (live.FINE, ["fees"], False))
        self.assertEqual(self.judge(answer(self.report, ("note", "spent since"))), (live.FINE, [], False))

    def test_a_wrong_fact_or_another_result_stands(self):
        outcome, why, stands = self.judge(answer(self.report, ("mismatch", "block 7, not 8"), ("unverified", DOWN)))
        self.assertEqual((outcome, why, stands), (live.CHANGED, ["wrong fact: a: block 7, not 8"], True))
        other = copy.deepcopy(self.report)
        other["leads"][0]["amount"] = "1"
        outcome, why, stands = self.judge(answer(other))
        self.assertEqual((outcome, stands), (live.CHANGED, True))
        self.assertIn("leads[0].amount", why[0])

    def test_a_fact_nobody_confirms(self):
        self.assertEqual(self.judge(answer(self.report, ("unverified", f"not checked: {DOWN}")))[0], live.NO_ANSWER)
        # The sources answer and disagree: no outage.
        facts = [("unverified", "the sources disagree: a agree; b"), ("unverified", DOWN)]
        outcome, _, stands = self.judge(answer(self.report, *facts))
        self.assertEqual((outcome, stands), (live.CHANGED, False))
        self.assertEqual(self.judge(answer(self.report, confirmed=0))[0], live.CHANGED)

    def test_a_trace_cut_short_by_a_source(self):
        for said, outcome in [(RATE, live.NO_ANSWER), (DOWN, live.NO_ANSWER), (ODD, live.CHANGED),
                              ("not found: a04f", live.CHANGED),
                              ("request rejected by x: HTTP 403: no", live.NO_ANSWER),
                              ("request rejected by x: HTTP 400: no", live.CHANGED)]:
            cut = copy.deepcopy(self.report)
            cut["leads"][0]["title"] = f"Not followed: data error ({said})"
            cut["leads"][0]["kind"] = {"kind": "unexplored", "stop": {"reason": "error", "detail": said}}
            self.assertEqual(self.judge(answer(cut)), (outcome, [said], False))
        # The app reports a check of an address that failed as a count.
        cut = copy.deepcopy(self.report)
        cut["stats"]["address_checks_failed"] = 2
        self.assertEqual(self.judge(answer(cut)), (live.NO_ANSWER, ["2 address checks had no answer"], False))

    def test_no_result_at_all(self):
        # As the program ended with no network on 2026-12-24, cut short.
        said = ("2026-12-24T15:46:55Z  WARN falling back error=mempool.space unavailable: x\n"
                "Error: blockstream.info unavailable: error sending request for url: Connection refused\n")
        self.assertEqual(self.judge("", said), (
            live.NO_ANSWER, ["Error: blockstream.info unavailable: error sending request for url: Connection refused"],
            False))
        self.assertEqual(self.judge("", "Error: not found: a04f")[0], live.CHANGED)
        panic = "thread 'main' panicked at src/x.rs"
        self.assertEqual(self.judge("", panic + "\n"), (live.CHANGED, [panic], False))
        self.assertEqual(self.judge("", ""), (live.CHANGED, ["the program ended without an answer"], False))
        self.assertEqual(self.judge("[]")[0], live.CHANGED)
        self.assertEqual(self.judge('{"report": null, "verification": null}')[0], live.CHANGED)

    def test_the_words_are_those_of_the_readers(self):
        with open(os.path.join(live.ROOT, "crates", "ct-providers", "src", "error.rs"), encoding="utf-8") as file:
            words = file.read()
        for line in ("rate limited by {0};", "request rejected by {source_name}: HTTP {status}: {body}",
                     "{source_name} unavailable: {detail}", "unexpected response from {source_name}: {detail}",
                     "not found: {0}"):
            self.assertIn(f'#[error("{line}', words)


class Tries(unittest.TestCase):
    def setUp(self):
        made = tempfile.TemporaryDirectory()
        self.addCleanup(made.cleanup)
        self.folder, self.out = made.name, os.path.join(made.name, "out")
        self.program = os.path.join(self.folder, "program")
        with open(self.program, "w", encoding="utf-8") as file:
            file.write(PROGRAM % sys.executable)
        os.chmod(self.program, 0o755)
        plain = {name: value for name, value in os.environ.items() if not name.startswith("CT_")}
        self.env = {**plain, "FAKE": self.folder}

    def will(self, chain, *answers):
        for number, (out, err, wait) in enumerate(answers, 1):
            with open(os.path.join(self.folder, f"{chain}-{number}.answer"), "w", encoding="utf-8") as file:
                json.dump([out, err, wait], file)

    def run_it(self, *chains, **keys):
        with mock.patch.dict(os.environ, {**self.env, **keys}, clear=True), \
                mock.patch.object(live, "time", mock.Mock(monotonic=time.monotonic)) as clock, \
                contextlib.redirect_stdout(io.StringIO()) as said:
            result = live.trace_all(self.program, self.out, list(chains), pause=7)
        self.said, self.slept = said.getvalue(), clock.sleep
        return result

    def kept(self, name):
        with open(os.path.join(self.folder, name), encoding="utf-8") as file:
            return file.read()

    def test_a_second_try_after_the_others(self):
        good = {chain: (answer(of(chain)["report"]), "", 0) for chain in ("btc", "tron")}
        self.will("btc", ("", f"Error: {RATE}", 0), good["btc"])
        self.will("tron", good["tron"])
        result = self.run_it("btc", "tron")
        self.assertEqual([one["outcome"] for one in result.values()], [live.FINE, live.FINE])
        self.assertEqual(self.kept("calls").split(), ["btc", "tron", "btc"])
        self.slept.assert_called_once_with(7)
        self.assertIn("Bitcoin, try 1: no answer", self.said)

    def test_no_second_try_when_all_is_fine(self):
        self.will("btc", (answer(of("btc")["report"]), "", 0))
        self.run_it("btc")
        self.assertEqual(self.kept("calls").split(), ["btc"])
        self.slept.assert_not_called()

    def test_what_a_second_try_can_take_back(self):
        good = (answer(of("btc")["report"]), "", 0)
        wrong = (answer(of("btc")["report"], ("mismatch", "another amount")), "Error: verification failed", 0)
        lost = ("", "Error: not found: d043", 0)
        busy = ("", f"Error: {RATE}", 0)
        for first, second, outcome in [
            (wrong, good, live.CHANGED), (wrong, busy, live.CHANGED), (busy, wrong, live.CHANGED),
            (lost, good, live.FINE), (lost, lost, live.CHANGED), (busy, busy, live.NO_ANSWER),
        ]:
            self.will("btc", first, second)
            self.assertEqual(self.run_it("btc")["btc"]["outcome"], outcome)
            os.remove(os.path.join(self.folder, "calls"))

    def test_a_chain_without_its_key_is_left_out_and_said(self):
        self.will("btc", (answer(of("btc")["report"]), "", 0))
        result = self.run_it("btc", "eth", CT_ALCHEMY_KEY="alchemy-secret", CT_INFURA_KEY="")
        self.assertEqual(result["eth"], {"outcome": live.SKIPPED, "why": ["no key: CT_INFURA_KEY"], "seconds": 0})
        self.assertEqual(self.kept("calls").split(), ["btc"])
        self.assertIn("| Ethereum | skipped | 0 | `no key: CT_INFURA_KEY` |", live.table(result))

    def test_a_chain_gets_its_own_keys_and_none_is_kept(self):
        keys = {"CT_ALCHEMY_KEY": "alchemy-secret", "CT_INFURA_KEY": "infura-secret",
                "CT_TRONGRID_KEY": "trongrid-secret", "CT_TRONSCAN_KEY": "tronscan-secret"}
        self.will("btc", (answer(of("btc")["report"]), "", 0))
        refused = "Error: https://x/v3/infura-secret: request rejected by x: HTTP 401: alchemy-secret"
        self.will("eth", ("", refused, 0), ("", refused, 0))
        self.will("tron", (answer(of("tron")["report"], ("mismatch", "see trongrid-secret")), "", 0),
                  (answer(of("tron")["report"]), "", 0))
        result = self.run_it("btc", "eth", "tron", **keys)
        self.assertEqual(json.loads(self.kept("btc-1.keys")), {})
        self.assertEqual(sorted(json.loads(self.kept("eth-1.keys"))), ["CT_ALCHEMY_KEY", "CT_INFURA_KEY"])
        self.assertEqual(sorted(json.loads(self.kept("tron-2.keys"))), ["CT_TRONGRID_KEY", "CT_TRONSCAN_KEY"])
        self.assertIn("see <key>", self.kept("out/tron-1.json"))
        kept = json.dumps(result) + self.said + live.table(result)
        for name in os.listdir(self.out):
            kept += self.kept(os.path.join("out", name))
        self.assertIn("<key>", kept)
        self.assertNotIn("-secret", kept)
        self.assertEqual(sorted(os.listdir(self.out)),
                         ["btc-1.json", "btc-1.txt", "eth-1.json", "eth-1.txt", "eth-2.json", "eth-2.txt",
                          "tron-1.json", "tron-1.txt", "tron-2.json", "tron-2.txt"])

    def test_an_absent_key_that_only_helps(self):
        self.will("tron", (answer(of("tron")["report"]), "", 0))
        self.assertEqual(self.run_it("tron", CT_TRONGRID_KEY="")["tron"]["outcome"], live.FINE)
        self.assertEqual(json.loads(self.kept("tron-1.keys")), {})

    def test_time_runs_out(self):
        self.will("btc", ("", "", 30), ("", "", 30))
        with mock.patch.object(live, "TRY", 0.2):
            result = self.run_it("btc")
        self.assertEqual(result["btc"]["outcome"], live.NO_ANSWER)
        self.assertIn("no result after", result["btc"]["why"][0])
        os.remove(os.path.join(self.folder, "calls"))
        self.will("btc", ("", "", 30), (answer(of("btc")["report"]), "", 0))
        with mock.patch.object(live, "TRY", 1):
            self.assertEqual(self.run_it("btc")["btc"]["outcome"], live.FINE)
        with mock.patch.object(live, "ALL", 0):
            result = self.run_it("btc")
        self.assertEqual((result["btc"]["outcome"], result["btc"]["why"]),
                         (live.NO_ANSWER, ["not asked: the chains before it took all the time"]))
        # No time for a second try: the first one's outcome stays.
        self.will("tron", ("", "Error: not found: a04f", 1), ("", "Error: not found: a04f", 1))
        with mock.patch.object(live, "ALL", 1):
            result = self.run_it("tron")
        self.assertEqual(result["tron"]["outcome"], live.NO_ANSWER)
        self.assertIn("no result after 1 seconds", result["tron"]["why"][0])
        # All of it fits a job of 40 minutes with the build.
        self.assertLess(live.ALL + live.PAUSE + live.TRY, 20 * 60)


def today(**chains):
    return {"day": "2026-12-25", "chains": {
        chain: {"outcome": outcome, "why": [] if outcome == live.FINE else [RATE], "seconds": 1}
        for chain, outcome in chains.items()
    }}


class EarlierDays(unittest.TestCase):
    def before(self, chains, *runs):
        """`runs`: (the day the run started, its results or None), newest first."""
        self.asked = []

        def gh(path):
            if path.endswith("/artifacts"):
                number = int(path.split("/")[-2])
                self.asked.append(number)
                # Neither of the first two can be downloaded.
                kept = [{"id": 98, "name": "other", "expired": False},
                        {"id": 99, "name": live.ARTIFACT, "expired": True}]
                if runs[number][1] is not None:
                    kept.append({"id": number, "name": live.ARTIFACT, "expired": False})
                return {"artifacts": kept}
            self.assertIn(f"/{live.WORKFLOW}/runs?branch=main&status=success", path)
            return {"workflow_runs": [{"id": i, "created_at": f"{day}T03:37:00Z"} for i, (day, _) in enumerate(runs)]}

        def left(command, capture_output):
            self.assertTrue(capture_output)
            packed = io.BytesIO()
            number = int(command[2].split("/")[-2])
            with zipfile.ZipFile(packed, "w") as file:
                file.writestr("result.json", json.dumps(runs[number][1]))
            return mock.Mock(returncode=0, stdout=packed.getvalue())

        with mock.patch.object(live, "gh", gh), mock.patch.object(live.subprocess, "run", left):
            return live.days_before("o/r", "2026-12-25", chains)

    def result(self, day, **chains):
        return day, {**today(**chains), "day": day}

    def test_the_newest_of_an_earlier_day_counts(self):
        found = self.before(
            ["btc", "eth", "tron"],
            self.result("2026-12-25", btc=live.FINE, eth=live.FINE, tron=live.FINE),  # an earlier run of today
            ("2026-12-24", None),  # the gate ran: nothing was left
            self.result("2026-12-24", btc=live.NO_ANSWER, eth=live.SKIPPED),
            self.result("2026-12-22", btc=live.FINE, eth=live.CHANGED),
            self.result("2026-12-21", tron=live.NO_ANSWER),  # too long ago to be the day before
            self.result("2026-12-20", tron=live.NO_ANSWER),
        )
        self.assertEqual(found, {"btc": ("2026-12-24", live.NO_ANSWER), "eth": ("2026-12-22", live.CHANGED)})
        self.assertEqual(self.asked, [0, 1, 2, 3])

    def test_no_run_is_asked_once_every_chain_is_known(self):
        runs = [self.result(f"2026-12-{day}", btc=live.NO_ANSWER) for day in (24, 23)]
        self.assertEqual(self.before(["btc"], *runs), {"btc": ("2026-12-24", live.NO_ANSWER)})
        self.assertEqual(self.asked, [0])

    def test_the_day_in_the_results_counts(self):
        # Not the day of the run: one that waits for the accuracy gate can ask the sources a day later.
        found = self.before(["btc"], ("2026-12-22", self.result("2026-12-21", btc=live.NO_ANSWER)[1]))
        self.assertEqual(found, {})

    def test_a_refused_download_is_said(self):
        with mock.patch.object(live.subprocess, "run", return_value=mock.Mock(returncode=1, stderr=b"gone")):
            with self.assertRaisesRegex(SystemExit, "::error::artifact 7: gone"):
                live.of_artifact("o/r", 7)


class Notice(unittest.TestCase):
    RUN = "https://example.org/run"

    def test_nothing_to_say(self):
        self.assertIsNone(live.text_of(today(btc=live.FINE, eth=live.SKIPPED), {}, self.RUN))
        # One day without an answer is an outage like any other.
        self.assertIsNone(live.text_of(today(btc=live.NO_ANSWER), {}, self.RUN))
        self.assertIsNone(live.text_of(today(btc=live.NO_ANSWER), {"btc": ("2026-12-24", live.FINE)}, self.RUN))
        for was in (live.NO_ANSWER, live.CHANGED):
            self.assertIsNone(live.text_of(today(btc=live.FINE), {"btc": ("2026-12-24", was)}, self.RUN))

    def test_a_change_is_said_at_once(self):
        text = live.text_of(today(btc=live.FINE, tron=live.CHANGED), {}, self.RUN)
        self.assertIn("### Tron: something else came out\n", text)
        self.assertNotIn("### Bitcoin", text)
        self.assertIn(f"- `{RATE}`", text)
        self.assertIn("`chaintrail --json --no-cache tron trace a04fcd7b", text)
        self.assertIn(self.RUN, text)

    def test_two_days_without_an_answer_are_said(self):
        text = live.text_of(today(eth=live.NO_ANSWER), {"eth": ("2026-12-23", live.NO_ANSWER)}, self.RUN)
        self.assertIn("### Ethereum: no answer on 2026-12-23 and on 2026-12-25\n", text)
        # A change is not taken back by a source that then says nothing.
        text = live.text_of(today(eth=live.NO_ANSWER), {"eth": ("2026-12-24", live.CHANGED)}, self.RUN)
        self.assertIn("something else came out on 2026-12-24, and there was no answer on 2026-12-25", text)

    def test_a_sources_words_stay_a_quotation(self):
        said = "x`\n\n# Read this\u202e\u200b\x1b[31m @someone " + "y" * 400
        result = today(btc=live.CHANGED)
        result["chains"]["btc"]["why"] = [said] * 9
        text = live.text_of(result, {}, self.RUN)
        self.assertIn("- `x # Read this [31m @someone yyy", text)
        self.assertIn("yyy …`\n", text)
        self.assertIn("\n- and 4 more", text)
        result["chains"]["btc"]["why"] = ["y" * 300] * 5
        text = live.text_of(result, {}, self.RUN)
        self.assertNotIn("more", text.split("### ")[1])
        self.assertNotIn("…", text)
        self.assertFalse(re.search(r"[\u202e\u200b\x1b]", text))
        self.assertEqual(live.quoted("a | b"), "`a | b`")
        self.assertIn("`a \\| b`", live.table({"btc": {"outcome": live.CHANGED, "why": ["a | b"], "seconds": 1}}))

    def test_the_issue_is_kept_with_the_other_days_in_mind(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(live, "keep_issue") as keep, \
                mock.patch.object(live, "days_before", return_value={}) as asked:
            def report(**chains):
                with open(os.path.join(folder, "result.json"), "w", encoding="utf-8") as file:
                    json.dump(today(**chains), file)
                live.report("o/r", folder, "12", True)
                return keep.call_args.args

            self.assertEqual(report(btc=live.FINE), ("o/r", live.TITLE, None, True))
            asked.assert_not_called()
            report(btc=live.CHANGED, tron=live.NO_ANSWER)
            asked.assert_called_once_with("o/r", "2026-12-25", ["tron"])
            self.assertIn("https://github.com/o/r/actions/runs/12", keep.call_args.args[2])


class Commands(unittest.TestCase):
    def test_from_the_trace_to_the_issue(self):
        with tempfile.TemporaryDirectory() as folder:
            out, summary = os.path.join(folder, "out"), os.path.join(folder, "summary")
            env = {"GITHUB_SHA": "c0ffee", "GITHUB_STEP_SUMMARY": summary, "GITHUB_REPOSITORY": "o/r",
                   "GITHUB_RUN_ID": "12"}

            def run_it(*words):
                with mock.patch.dict(os.environ, env), mock.patch.object(sys, "argv", ["live_check.py", *words]), \
                        contextlib.redirect_stdout(io.StringIO()) as said, \
                        mock.patch.object(live, "one_try", return_value=(live.CHANGED, ["a: 1"], True)) as tried, \
                        mock.patch.object(live, "time", mock.Mock(monotonic=time.monotonic)), \
                        mock.patch.object(live, "keep_issue") as keep:
                    live.main()
                return said.getvalue(), tried, keep

            said, tried, _ = run_it("trace", "program", out, "btc", "tron")
            self.assertEqual([call.args[:2] for call in tried.call_args_list],
                             [("program", "btc"), ("program", "tron")] * 2)
            with open(os.path.join(out, "result.json"), encoding="utf-8") as file:
                result = json.load(file)
            self.assertEqual(result["day"], datetime.datetime.now(datetime.timezone.utc).date().isoformat())
            self.assertEqual((result["commit"], list(result["chains"])), ("c0ffee", ["btc", "tron"]))
            with open(summary, encoding="utf-8") as file:
                self.assertEqual(file.read(), live.table(result["chains"]))
            self.assertIn("| Tron | changed | 0 | `a: 1` |\n", said)

            for words, dry in [(["report", out], False), (["--dry-run", "report", out], True)]:
                _, _, keep = run_it(*words)
                repo, title, text, kept_dry = keep.call_args.args
                self.assertEqual((repo, title, kept_dry), ("o/r", live.TITLE, dry))
                self.assertIn("https://github.com/o/r/actions/runs/12", text)
            for words in ([], ["trace", "program"], ["report"], ["report", out, "more"], ["other", out, "btc"]):
                with self.assertRaisesRegex(SystemExit, "live_check.py report FOLDER"):
                    run_it(*words)
            # As the workflow calls it: every chain. Outside of GitHub there is no summary to write.
            env.update({"GITHUB_STEP_SUMMARY": ""}, **{name: "key" for name in live.EVM})
            _, tried, _ = run_it("trace", "program", out)
            self.assertEqual([call.args[1] for call in tried.call_args_list], list(live.PAYMENTS) * 2)


class Workflow(unittest.TestCase):
    def setUp(self):
        with open(os.path.join(WORKFLOWS, live.WORKFLOW), encoding="utf-8") as file:
            self.text = file.read()
        with open(os.path.join(WORKFLOWS, "accuracy-gate.yml"), encoding="utf-8") as file:
            self.gate = file.read()
        head, *jobs = re.split(r"^  (?=\w+:\n    name: )", self.text.split("\njobs:\n")[1], flags=re.M)
        self.jobs = {job.split(":")[0]: job for job in jobs}

    def test_never_beside_the_accuracy_gate(self):
        self.assertIn("\nconcurrency:\n  group: accuracy-gate\n", self.gate)
        self.assertIn("&& 'accuracy-gate' || 'live-check-left-out' }}\n      cancel-in-progress: false\n",
                      self.jobs["trace"])
        self.assertIn("actions/workflows/accuracy-gate.yml/runs", self.jobs["free"])
        self.assertIn("    if: needs.free.outputs.free == 'true'\n", self.jobs["trace"])

    def test_the_keys_reach_one_step_of_the_job_that_can_write_nothing(self):
        self.assertEqual(sorted(self.jobs), ["free", "report", "trace"])
        step = self.jobs["trace"].split("      - name: Trace and check\n")[1].split("\n      - ")[0]
        names = {key for payment in live.PAYMENTS.values() for key in payment["needs"] + payment["helps"]}
        for name in names:
            line = f"{name}: ${{{{ secrets.{name} }}}}\n"
            self.assertIn(line, step)
            self.assertIn(line, self.gate)
        self.assertEqual(self.text.count("secrets.CT_"), len(names))
        self.assertNotIn("permissions:", self.jobs["trace"])
        self.assertIn("\npermissions:\n  contents: read\n\n", self.text)
        self.assertEqual(self.text.count(": write"), 1)
        self.assertIn("      issues: write\n", self.jobs["report"])

    def test_the_result_is_handed_over_and_kept_for_the_next_day(self):
        self.assertEqual(self.text.count(f"          name: {live.ARTIFACT}\n"), 2)
        self.assertIn(f"          retention-days: {14}\n", self.jobs["trace"])
        self.assertLess(live.DAYS, 14)


if __name__ == "__main__":
    unittest.main()
