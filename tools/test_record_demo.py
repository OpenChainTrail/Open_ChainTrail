"""python3 -B tools/test_record_demo.py: the demo's recordings can be asked for again as the start page asks."""

import json
import os
import re
import unittest

import record_demo

HOME = os.path.join(record_demo.FIXTURES, "..", "src", "views", "Home.tsx")


def recording(name):
    with open(os.path.join(record_demo.FIXTURES, f"{name}.json"), encoding="utf-8") as f:
        return json.load(f)


class RecordDemo(unittest.TestCase):
    def test_every_case_the_demo_opens_from_the_start_page_is_recorded(self):
        with open(HOME, encoding="utf-8") as f:
            listed = re.search(r"DEMO_RECORDED = new Set\(\[(.*?)\]\)", f.read(), re.S)
        cards = set(re.findall(r'"([0-9a-fx]+)"', listed.group(1)))
        asked = set()
        for name in record_demo.START_PAGE:
            _, request = record_demo.request_of(recording(name))
            asked.add(request.get("txid") or request["hash"])
        self.assertEqual(cards, asked)

    def test_the_request_is_the_recordings_own(self):
        command, request = record_demo.request_of(recording("btc_trace_colonial"))
        self.assertEqual(command, "btc_trace")
        self.assertEqual((request["vout"], request["max_hops"], request["direction"]), (1, 3, "forward"))
        command, request = record_demo.request_of(recording("eth_trace_exchange10"))
        self.assertEqual(command, "account_trace")
        self.assertEqual((request["min_units"], request["max_addresses"]), ("1000000", 20))
        self.assertTrue(request["token"].startswith("0xdac17f"))
        self.assertNotIn("as_of_height", request)


if __name__ == "__main__":
    unittest.main()
