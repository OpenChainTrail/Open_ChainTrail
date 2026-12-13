#!/usr/bin/env python3
"""Tests of tools/import_ofac_dates.py on two real pages of OFAC's "Changes to the SDN List in 2018"
(tools/fixtures/ofac_dates: `pdftotext -bbox` of the pages with the first two digital currency
addresses OFAC listed, 2018-11-28, set in three columns with other days before and after).
Run: python3 -B tools/test_import_ofac_dates.py"""

import os
import sys
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_ofac_dates as ofac  # noqa: E402

FIXTURE = os.path.join(HERE, "fixtures", "ofac_dates", "sdnnew18-pages.html")
FIRST = ["149w62rY42aZBox8fGcmqNsXUzSStKeq8C", "1AjZPMsnmpdK2Rv9KQNfMurTXinscVro9V"]
PACK = """[pack]
id = "ofac-sdn"

[[group]]
entity = "ONE"
note = "SDN uid 1; Individual; programs: CYBER2"
bitcoin = [
    "149w62rY42aZBox8fGcmqNsXUzSStKeq8C",
    "1BoatSLRHtKNngkdXEeobR76b53LETtpyT",
]
tron = ["TNiq9AXBp9EjUqhDhrwrfvAA8U3GUQZH81"]

[[group]]
entity = "TWO"
note = "SDN uid 2; Individual; programs: CYBER2"
bitcoin = [
    "1AjZPMsnmpdK2Rv9KQNfMurTXinscVro9V",
]
"""


def text():
    with open(FIXTURE, encoding="utf-8") as f:
        return ofac.column_text(f.read())


class OfacDates(unittest.TestCase):
    def test_columns_are_read_in_order(self):
        found = ofac.days(text(), 18, min_bullets=1)
        self.assertEqual([d for _, d in found],
                         ["2018-11-20", "2018-11-27", "2018-11-28", "2018-12-10", "2018-12-14"])

    def test_an_address_takes_the_day_above_its_first_appearance(self):
        dates = ofac.first_listed({18: text()}, FIRST + ["1BoatSLRHtKNngkdXEeobR76b53LETtpyT"], min_bullets=1)
        self.assertEqual(dates, {a: "2018-11-28" for a in FIRST})

    def test_refuses_another_file_and_a_text_out_of_order(self):
        with self.assertRaises(ValueError):
            ofac.days(text(), 18)  # two pages are not a year's file
        with self.assertRaises(ValueError):
            ofac.days(text(), 19, min_bullets=1)  # days of another year
        with self.assertRaises(ValueError):
            ofac.days("• 12/10/18 x • 11/28/18", 18, min_bullets=1)

    def test_first_seen_being_removed_gives_no_date(self):
        words = "• 01/05/18 The following entries have been removed from OFAC's SDN List: X 1Boat SLRHtKNngkdXEeobR76b53LETtpyT"
        self.assertEqual(ofac.first_listed({18: words}, ["1BoatSLRHtKNngkdXEeobR76b53LETtpyT"], min_bullets=1), {})

    def test_groups_split_by_day_and_a_second_run_changes_nothing(self):
        dates = ofac.first_listed({18: text()}, ofac.pack_addresses(PACK), min_bullets=1)
        dates["TNiq9AXBp9EjUqhDhrwrfvAA8U3GUQZH81"] = "2026-04-24"
        out, dated, undated = ofac.rewrite(PACK, dates)
        self.assertEqual((dated, undated), (3, 1))
        groups = tomllib.loads(out)["group"]
        self.assertEqual([(g["entity"], g.get("listed_from"), g.get("bitcoin"), g.get("tron")) for g in groups], [
            ("ONE", None, ["1BoatSLRHtKNngkdXEeobR76b53LETtpyT"], None),
            ("ONE", "2018-11-28", ["149w62rY42aZBox8fGcmqNsXUzSStKeq8C"], None),
            ("ONE", "2026-04-24", None, ["TNiq9AXBp9EjUqhDhrwrfvAA8U3GUQZH81"]),
            ("TWO", "2018-11-28", ["1AjZPMsnmpdK2Rv9KQNfMurTXinscVro9V"], None),
        ])
        self.assertTrue(all(g["note"].startswith("SDN uid") for g in groups))
        self.assertEqual(ofac.rewrite(out, dates)[0], out)


if __name__ == "__main__":
    unittest.main()
