#!/usr/bin/env python3
"""Tests of tools/import_deposit_contracts.py on a few made-up rows in the form of the count's files, and
of the pack it wrote (data/labels/deposit-contracts.toml).
Run: python3 -B tools/test_import_deposit_contracts.py"""

import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_deposit_contracts as dc  # noqa: E402

PACKS = os.path.join(os.path.dirname(HERE), "data", "labels")


def family(n, company="bitso", contracts=1000, paying=40, receiver=None):
    f = {
        "code_keccak256": f"{n:064x}",
        "contracts": contracts,
        "paying_contracts_seen": paying,
        "main_receiver": receiver or f"0x{n + 1000:040X}".replace("X", "x"),
        "sample": f"0x{n + 2000:040x}",
    }
    return f if company is None else {**f, "company": company}


class DepositContracts(unittest.TestCase):
    def test_protocols_own_contracts_are_left_out(self):
        wallet = next(iter(dc.PROTOCOL_WALLETS))
        found, left = dc.rows([[family(1), family(2, "across")], [family(3, None), family(4, None, receiver=wallet)]])
        self.assertEqual([r["keccak256"][-1] for r in found], ["1", "3"])
        self.assertEqual(left, 2)

    def test_named_ones_first_and_a_companys_codes_together(self):
        found, _ = dc.rows([[family(1, "small", 50), family(2, "big", 900), family(3, "big", 100)], [family(4, None, 9999)]])
        self.assertEqual([(r["name"], r["contracts"]) for r in found], [("big", 900), ("big", 100), ("small", 50), (None, 9999)])

    def test_a_row_that_cannot_be_right_stops_the_run(self):
        for bad in [
            {"code_keccak256": "12ab"},
            {"main_receiver": "0x123"},
            {"sample": "nothing"},
            # Fewer seen paying than the rule asks for, or more than there are.
            {"paying_contracts_seen": dc.MIN_PAYING - 1},
            {"paying_contracts_seen": 1001},
        ]:
            with self.assertRaises(ValueError, msg=bad):
                dc.rows([[{**family(1), **bad}]])
        # One code in two families says two things of the same contract.
        with self.assertRaisesRegex(ValueError, "in two families"):
            dc.rows([[family(1)], [family(1, None)]])

    def test_the_pack_names_nobody_and_says_what_it_rests_on(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            found, left = dc.rows([[family(1), family(2, "coinex", paying=6)], [family(3, None)]])
            dc.write(found, left, "2026-12-22", d)
            with open(os.path.join(d, "deposit-contracts.toml"), "rb") as f:
                pack = tomllib.load(f)
            with open(os.path.join(d, "SOURCES.md"), encoding="utf-8") as f:
                sources = f.read()
        self.assertEqual(set(pack), {"pack", "code"})
        self.assertEqual(set(pack["code"][0]), {"keccak256", "pays", "contracts", "paying", "example"})
        self.assertEqual(pack["code"][0]["pays"], "0x" + f"{1001:040x}")
        head = pack["pack"]
        self.assertEqual((head["basis"], head["confidence"], head["category"]), ("derived", "medium", "unknown_service"))
        self.assertIn("The service has not confirmed", head["caution"])
        self.assertIn("2 codes of 2 companies, held by 2000 contracts, and 1 codes", head["description"])
        self.assertIn(dc.TOOL, sources)

    def test_the_built_in_pack_holds_what_the_rules_allow(self):
        with open(os.path.join(PACKS, "deposit-contracts.toml"), "rb") as f:
            codes = tomllib.load(f)["code"]
        self.assertEqual(len(codes), len({c["keccak256"] for c in codes}))
        for c in codes:
            self.assertRegex(c["keccak256"], r"^0x[0-9a-f]{64}$")
            self.assertTrue(dc.MIN_PAYING <= c["paying"] <= c["contracts"], c)
            self.assertNotIn(c["pays"], dc.PROTOCOL_WALLETS)
        self.assertFalse(dc.SHARED & {c["keccak256"] for c in codes})

    def test_a_code_that_many_companies_share_is_refused(self):
        # The code of BitGo's first forwarder, made from the parts BitGo publishes.
        shared = "0xf1b574431f3838d9cdff6e701afd5a058652dab5ae5523288a83d5fad7696139"
        self.assertIn(shared, dc.SHARED)
        with self.assertRaisesRegex(ValueError, "many companies share"):
            dc.rows([[{**family(1), "code_keccak256": shared}]])


if __name__ == "__main__":
    unittest.main()
