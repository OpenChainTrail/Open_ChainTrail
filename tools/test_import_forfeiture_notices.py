#!/usr/bin/env python3
"""Tests of tools/import_forfeiture_notices.py on cuts of forfeiture.gov's real notifications of
2026-12-13 (tools/fixtures/forfeiture_notices: the text pdftotext gives, cut to the notices that name
an address; persons' names and account numbers replaced by "[name]" and "[number]", since the repository
keeps none). Run: python3 -B tools/test_import_forfeiture_notices.py"""

import argparse
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_forfeiture_notices as fn  # noqa: E402

FIXTURES = os.path.join(HERE, "fixtures", "forfeiture_notices")
USED_ON_ETHEREUM = {"0x9b44c34e5fb054005614798ae19eef9494ccedc8", "0x390825dcb6344ad9571a94773d059e62f718d3e8"}


def notices():
    texts = fn.load(argparse.Namespace(from_dir=FIXTURES, save=None))
    return {agency: fn.parse(agency, text) for agency, text in texts.items()}


class ForfeitureNotices(unittest.TestCase):
    def test_addresses_with_their_notice(self):
        n = notices()
        self.assertEqual(set(n), {"FBI", "IRS", "USAO", "USSS"})
        self.assertEqual(n["IRS"], ("2026-12-13", []))
        self.assertEqual(n["FBI"][1], [
            ("tron", "TUqLjko8L29NiaZSdw1At1GhYrh715wJHt", "asset 26-FBI-004588"),
            ("tron", "TEp7KweqqumfTE2pW6qS8xknN9ub2YBfSK", "asset 26-FBI-004590"),
        ])  # the masked address of 27-FBI-000027 is none
        self.assertIn(("ethereum", "0x9b44c34e5fb054005614798ae19eef9494ccedc8", "asset 107-2026-002-0001"),
                      n["USSS"][1])
        usao = n["USAO"][1]
        self.assertIn(("bitcoin", "bc1qgpfm0t3f8y4l096eemjl5mdat89kz98mwwk8ld", "court case 8:25-CR-00106"), usao)
        self.assertIn(("tron", "TBSfqRB3LQxsFq125hEnCUNtJvG3DfDonM", "court case 1:26-CV-01922"), usao)
        # A Litecoin and an XRP address stand in the same notice: neither is taken for a chain we read.
        self.assertFalse([a for _c, a, _r in usao if a.startswith(("L", "r"))])

    def test_another_file_is_refused(self):
        with self.assertRaises(ValueError):
            fn.parse("FBI", "a page that is not a notification")

    def test_a_court_case_number_is_kept_whole(self):
        # As the notification of 2026-12-27 writes them; until then "26 CR. 269 (JAV)" came out as "26".
        address = "TUmPkeMXUhr56PPPcPGsdrcHBYcYuh1MZL"
        for said, want in [("26 CR. 269 (JAV)", "26 CR. 269"), ("1:26-CV-04150", "1:26-CV-04150"),
                           ("CV 26-15037-PGL", "CV 26-15037-PGL"), ("S3 23 CR. 118 (AT)", "S3 23 CR. 118"),
                           ("0:26-CR-00060(ECT/EMB)", "0:26-CR-00060"), ("3:26-CR-00019 JM", "3:26-CR-00019"),
                           ("4:25 -CR-00046-WMR", "4:25-CR-00046-WMR"), ("26CR08018PCTSMB", "26CR08018PCTSMB"),
                           ("25-CR-20234-SOMEBODY", "25-CR-20234"), ("8:26-CR-00220-", "8:26-CR-00220"),
                           ("CIV-___________", "without a number in the notice")]:
            text = ("USAO OFFICIAL NOTIFICATION POSTED ON DECEMBER 27, 2026 COURT CASE NUMBER: 1:26-CV-00001; NOTICE "
                    f"OF FORFEITURE COURT CASE NUMBER: {said}; NOTICE OF FORFEITURE All funds contained within virtual "
                    f"currency wallet {address} (26-DEA-726259)")
            self.assertEqual(fn.parse("USAO", text)[1], [("tron", address, "court case " + want)])
        with self.assertRaises(ValueError):
            fn.parse("USAO", text.replace("CIV-___________;", "x" * 61))

    def test_pack_grows_and_keeps(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            n = notices()
            groups = fn.read_pack(out)
            added, left_out = fn.merge(groups, n, USED_ON_ETHEREUM)
            self.assertEqual((added, len(left_out)), (14, 3))
            fn.write(groups, "2026-12-13", left_out, out)
            with open(os.path.join(out, "forfeiture-notices.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["category"], "forfeiture")
            self.assertEqual(pack["pack"]["confidence"], "low")
            self.assertTrue(pack["pack"]["caution"])
            self.assertEqual(len(pack["group"]), 8)
            with open(os.path.join(out, "forfeiture-notices.toml"), encoding="utf-8") as f:
                self.assertNotIn("[name]", f.read())

            # A later day: the FBI's notices are gone, one address is new. Nothing is removed,
            # the same address is not added twice, and the EVM addresses a node now shows are taken.
            later = {"USSS": ("2026-12-20", n["USSS"][1] + [
                ("tron", "TPpGcarzT6A9Ds3G7XMBrREdNX3Bm88888", "asset 145-2026-003-0009")])}
            groups = fn.read_pack(out)
            added, left_out = fn.merge(groups, later, USED_ON_ETHEREUM)
            self.assertEqual((added, left_out), (1, set()))
            fn.write(groups, "2026-12-20", left_out, out)
            with open(os.path.join(out, "forfeiture-notices.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(len(pack["group"]), 9)
            self.assertEqual(sum(len(g.get(c, [])) for g in pack["group"] for c in ("bitcoin", "ethereum", "tron")), 15)
            self.assertIn("seen 2026-12-13", pack["group"][0]["note"])
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("15 addresses (1 Bitcoin, 2 Ethereum, 12 Tron) of 9 notices", f.read())
        finally:
            shutil.rmtree(out)

    def test_outcomes_take_out_or_note(self):
        groups = {}
        fn.merge(groups, notices(), USED_ON_ETHEREUM)
        first, second = sorted(groups)[:2]
        path = os.path.join(tempfile.mkdtemp(), "outcomes.toml")
        with open(path, "w", encoding="utf-8") as f:
            f.write(f'[[outcome]]\nentity = "{first}"\noutcome = "returned"\ndate = "2027-01-15"\n'
                    f'[[outcome]]\nentity = "{second}"\noutcome = "forfeited"\ndate = "2027-02-01"\n')
        removed = fn.apply_outcomes(groups, fn.read_outcomes(path))
        self.assertEqual([e for e, _ in removed], [first])
        self.assertNotIn(first, groups)
        self.assertIn("Forfeited by order of 2027-02-01", groups[second]["note"])
        fn.apply_outcomes(groups, fn.read_outcomes(path))
        self.assertEqual(groups[second]["note"].count("Forfeited by order"), 1)
        with open(path, "w", encoding="utf-8") as f:
            f.write('[[outcome]]\nentity = "x"\noutcome = "maybe"\ndate = "2027-01-01"\n')
        with self.assertRaises(ValueError):
            fn.read_outcomes(path)

    def test_an_ending_notice_leaves_its_address_to_another(self):
        address = "TUqLjko8L29NiaZSdw1At1GhYrh715wJHt"
        first = {"FBI": ("2026-12-13", [("tron", address, "asset 26-FBI-004588")])}
        groups = {}
        fn.merge(groups, first, set())
        (old,) = groups
        outcomes = {old: {"entity": old, "outcome": "returned", "date": "2027-01-15"}}
        ending = {old}
        # The FBI notice is still posted, and a US Attorney's notice names the same address.
        later = dict(first, USAO=("2027-01-20", [("tron", address, "court case 1:27-CV-00001")]))
        added, _ = fn.merge(groups, later, set(), ending)
        fn.apply_outcomes(groups, outcomes)
        self.assertEqual(added, 1)
        self.assertNotIn(old, groups)
        (new,) = groups
        self.assertIn("court case 1:27-CV-00001", new)
        self.assertEqual(groups[new]["tron"], [address])

    def test_a_services_wallet_and_another_chain_are_not_taken(self):
        # As in the notice of 2026-12-22: one wallet named on several chains, and an exchange's own
        # main wallet, where one customer's money was.
        mine, exchange = "0x5227f603c1ee34ce3c06efe6477003bdfccb2f8c", "0x28c6c06298d514db089934071355e5743bf21d60"
        text = ("USAO OFFICIAL NOTIFICATION POSTED ON DECEMBER 22, 2026 COURT CASE NUMBER: CV 26-15037-PGL; NOTICE "
                f"All USDC associated with virtual currency wallet address {mine} on the Ethereum\nNetwork (A) {mine} "
                f"on the Base Network(B) {mine} on the Polygon PoS Network (C) {exchange} on the Ethereum Network (D) "
                f"{exchange} on the Base Network (E)")
        posted, rows = fn.parse("USAO", text)
        self.assertEqual(rows, [("ethereum", mine, "court case CV 26-15037-PGL"),
                                ("base", mine, "court case CV 26-15037-PGL"),
                                ("ethereum", exchange, "court case CV 26-15037-PGL"),
                                ("base", exchange, "court case CV 26-15037-PGL")])
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "ex-binance.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "ex-binance"\ncategory = "exchange"\n[[group]]\nentity = "Binance"\n'
                        f'ethereum = ["{exchange}"]\n')
            groups = {}
            added, _ = fn.merge(groups, {"USAO": (posted, rows)}, {mine, exchange}, (), fn.service_wallets(out))
            self.assertEqual(added, 2)
            (g,) = groups.values()
            self.assertEqual((g["ethereum"], g["base"]), ([mine], [mine]))
        finally:
            shutil.rmtree(out)

    def test_a_wrapped_address_is_joined_and_failures_counted(self):
        text = ("OFFICIAL NOTIFICATION POSTED ON DECEMBER 13, 2026 26-FBI-004588: Tether "
                "TUqLjko8L29NiaZSd\nw1At1GhYrh715wJHt held; 26-FBI-004590: Tether TEp7KweqqumfTE2pW6qS8xknN9ub2YBfSL")
        passed = []
        _posted, rows = fn.parse("FBI", text, passed)
        self.assertEqual(rows, [("tron", "TUqLjko8L29NiaZSdw1At1GhYrh715wJHt", "asset 26-FBI-004588")])
        self.assertEqual(passed, ["TEp7KweqqumfTE2pW6qS8xknN9ub2YBfSL"])


if __name__ == "__main__":
    unittest.main()
