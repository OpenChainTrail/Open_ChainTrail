#!/usr/bin/env python3
"""Tests of tools/import_thefts.py: which lines of a note are taken. The note below has the
layout of the repository's files, with addresses from this project's own test vectors.
Run: python3 -B tools/test_import_thefts.py"""

import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_thefts as it  # noqa: E402

NOTE = """# Theft from Somebody

Date:: 2025-02-18

## Onchain

- 0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed - Victim
- 0xfb6916095ca1df60bb79ce92ce3ea74c37c5d359 - Direct Theft
- 0xdbf03b407c01e7cd3cbea99509d93f8dddc8c6fb - Direct Theft / Tornado Cash
- 0xd1220a0cf47c7b9be7a2e6ba89f429762e7b9adb - Dust 2025-04-24
- 0x000000000000000000000000000000000000dead - Theft 2
- 0x00000000219ab540356cbb839cbe05303d7705fa - Theft BSC
- 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa - Theft
- 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNb - Theft
- 0xdac17f958d2ee523a2206206994597c13d831ec7 - Exch depo
- 0x52908400098527886e0f7030069857d2e4169ee7 - Binance Deposit
- 0x27b1fdb04752bbc536007a920d24acb045561c26 - 2024-11-06 eXch Deposit Addresses (905 ETH / $2.3m)
- 0x00000000000000000000000000000000000000a1 - Hyperliquid Deposit Bridge
- 0x00000000000000000000000000000000000000a2 - TC Depositor
- 0xde709f2102306220921060314715629080e2fb77 - Huobi Deposit BSC
- 0x8617e340b3d01fa5f11f306f4090fd50e238070d - Kraken Deposit
- 0x8617e340b3d01fa5f11f306f4090fd50e238070d - OKX Deposit
- 12c6DSiU4Rq3P4ZxziKxzrL5LmMBrzjrJX - Harmony Laundry 2 Huobi Deposit
"""


class Notes(unittest.TestCase):
    def setUp(self):
        self.clone = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.clone, it.FOLDER))
        with open(os.path.join(self.clone, it.FOLDER, "somebody.md"), "w") as f:
            f.write(NOTE)

    def tearDown(self):
        shutil.rmtree(self.clone)

    def test_only_theft_roles_are_taken(self):
        for text, want in [("Direct Theft", "direct theft"), ("Theft 2", "theft"), ("theft", "theft"),
                           ("Primary Theft", "primary theft"), ("Victim", None), ("Theft/Laundry", None),
                           ("Victim / Theft", None), ("Exch depo", None), ("Laundry", None),
                           ("Direct Theft / Tornado Cash", None)]:
            self.assertEqual(it.role_of(text), want, text)

    def test_victims_services_other_chains_and_bad_checksums_are_left_out(self):
        rows = it.read_notes(self.clone)
        self.assertEqual({(c, a, r) for _d, c, a, r in rows}, {
            ("evm", "0xfb6916095ca1df60bb79ce92ce3ea74c37c5d359", "direct theft"),
            ("evm", "0x000000000000000000000000000000000000dead", "theft"),
            ("bitcoin", "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa", "theft"),
        })
        self.assertTrue(all(d == "2025-02-18" for d, _c, _a, _r in rows))

    def test_what_is_the_victims_own(self):
        # Parts as the notes word them.
        for text in ("Victim", "Victim EOA", "Victim (Multisig)", "Victim's Safe Addr", "Victim? Theft 2025-12-08",
                     "Another Victim?", "Deployer (Victim)", "Victim, Sends to a collector"):
            self.assertTrue(it.calls_victim(text), text)
        for text in ("Theft", "Theft from Victim 2", "Nexus Mutual Theft, sends to victim for gas",
                     "Provides gas to Victims - Also is Unibright Hacker", "Receives from multiple known DPRK victims"):
            self.assertFalse(it.calls_victim(text), text)

    def test_a_victims_wallet_the_thief_used_is_not_called_the_thiefs(self):
        # The stolen funds were gathered in one of the victim's own wallets: the note marks it as both, in
        # this file or in another one.
        with open(os.path.join(self.clone, it.FOLDER, "somebody.md"), "a") as f:
            f.write("- 0xFB6916095ca1df60bB79Ce92cE3Ea74c37c5d359 - Victim\n")
        os.makedirs(os.path.join(self.clone, "more-hacks-and-thefts"))
        with open(os.path.join(self.clone, "more-hacks-and-thefts", "undated.md"), "w") as f:
            f.write("- 1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa - Victim Hot Wallet\n")
        self.assertEqual([a for _d, _c, a, _r in it.read_notes(self.clone)],
                         ["0x000000000000000000000000000000000000dead"])

    def test_a_note_without_one_date_is_skipped(self):
        with open(os.path.join(self.clone, it.FOLDER, "undated.md"), "w") as f:
            f.write(NOTE.replace("Date:: 2025-02-18", ""))
        self.assertEqual(len(it.read_notes(self.clone)), 3)

    def test_pack_names_the_date_never_the_victim(self):
        out = tempfile.mkdtemp()
        try:
            rows = [(d, "ethereum" if c == "evm" else c, a, r) for d, c, a, r in it.read_notes(self.clone)]
            it.write(rows, "c" * 40, "2026-11-04", out)
            with open(os.path.join(out, "tayvano-thefts.toml"), encoding="utf-8") as f:
                text = f.read()
            self.assertNotIn("Somebody", text)
            self.assertNotIn("somebody.md", text)
            d = tomllib.loads(text)
            self.assertEqual((d["pack"]["confidence"], d["pack"]["basis"]), ("low", "research"))
            self.assertTrue(all(g["entity"].startswith("Theft of 2025-02-18") for g in d["group"]))
        finally:
            shutil.rmtree(out)


    def test_deposit_lines_name_one_known_service(self):
        rows = it.read_deposits(self.clone)
        self.assertEqual(rows, [
            ("Binance", "exchange", "evm", "0x52908400098527886e0f7030069857d2e4169ee7"),
            ("Huobi (HTX)", "exchange", "bitcoin", "12c6DSiU4Rq3P4ZxziKxzrL5LmMBrzjrJX"),
            ("eXch", "swap_service", "evm", "0x27b1fdb04752bbc536007a920d24acb045561c26"),
        ])  # not: a bridge, a mixer's depositor, another chain, an address given to two services

    def test_deposit_pack_is_low_confidence_research_of_the_service(self):
        out = tempfile.mkdtemp()
        try:
            rows = [(e, c, "ethereum" if ch == "evm" else ch, a) for e, c, ch, a in it.read_deposits(self.clone)]
            it.write_deposits(rows, "c" * 40, "2026-11-04", out)
            with open(os.path.join(out, it.DEPOSIT_PACK + ".toml"), "rb") as f:
                d = tomllib.load(f)
            self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"]), ("research", "low"))
            groups = {g["entity"]: g for g in d["group"]}
            self.assertEqual(groups["eXch"]["category"], "swap_service")
            self.assertEqual(groups["Huobi (HTX)"]["bitcoin"], ["12c6DSiU4Rq3P4ZxziKxzrL5LmMBrzjrJX"])
            self.assertTrue(all(g["role"] == "deposit address" for g in d["group"]))
        finally:
            shutil.rmtree(out)


    def test_fbi_list_lines_are_a_role_of_their_own(self):
        note = "# A theft\n\nDate:: June 24th, 2022\n\n- 0x52908400098527886e0f7030069857d2e4169ee7 - FBI List\n" \
               "- 0x8617e340b3d01fa5f11f306f4090fd50e238070d - FBI List, later Binance\n"
        with open(os.path.join(self.clone, it.FOLDER, "other.md"), "w") as f:
            f.write(note)
        self.assertEqual(it.read_fbi_lists(self.clone),
                         [("2022-06-24", "evm", "0x52908400098527886e0f7030069857d2e4169ee7", "fbi list")])


class Contracts(unittest.TestCase):
    def test_a_contract_is_not_a_theft_address_and_a_delegating_account_may_be(self):
        # What a node answered on 2026-12-23, each cut short: Wanchain's bridge, an account that hands its calls to a
        # contract (EIP-7702) and a plain account.
        code = {
            "0xfceaaaeb8d564a9d0e71ef36f027b9d162bc334e": "0x6080604052600436106100b95763ffffffff7c01",
            "0x9d42a049f88f1db4b304441081aff7c40d857bea": "0xef010063c0c19a282a1b52b07dd5a65b58948a07dae32b",
            "0x2da3a8738c34ffb35182670bcb76ad722240bcc0": "0x",
        }
        saved = it.official.codes
        it.official.codes = lambda _url, part: [code[a] for a in part]
        try:
            self.assertEqual(it.contracts("http://node", list(code)), {"0xfceaaaeb8d564a9d0e71ef36f027b9d162bc334e"})
        finally:
            it.official.codes = saved

    def test_no_theft_address_is_one_a_bridge_states_for_itself(self):
        labels = os.path.join(HERE, "..", "data", "labels")

        def ethereum(pack):
            with open(os.path.join(labels, pack + ".toml"), "rb") as f:
                return {a for g in tomllib.load(f)["group"] for a in g.get("ethereum", [])}
        theirs = set().union(*(ethereum(p) for p in ("relay", "meson", "rhino", "debridge", "wanchain", "thorchain")))
        self.assertEqual(ethereum(it.PACK_ID) & theirs, set())


class LabelsFolder(unittest.TestCase):
    def test_an_out_folder_without_built_in_packs_beside_it_stops_the_run(self):
        root = tempfile.mkdtemp()
        saved = sys.argv
        try:
            out = os.path.join(root, "somewhere")
            os.makedirs(out)
            sys.argv = ["import_thefts.py", "no-clone", out, "--eth-rpc", "http://node"]
            with self.assertRaises(SystemExit) as stop:
                it.main()
            self.assertIn(os.path.join(root, "labels"), str(stop.exception.code))
            self.assertEqual(os.listdir(out), [])
        finally:
            sys.argv = saved
            shutil.rmtree(root)


if __name__ == "__main__":
    unittest.main()
