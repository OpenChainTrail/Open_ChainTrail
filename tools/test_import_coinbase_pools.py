#!/usr/bin/env python3
"""Tests of tools/import_coinbase_pools.py's attribution on made-up blocks (offline)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_coinbase_pools as cp  # noqa: E402

A = "1BM1sAcrfV6d4zPKytzziu4McLQDsFC2Qc"
B = "37jKPSmbEGwgfacCr2nayn1wTaqMAbA94Z"
C = "39C7fxSzEACPjM78Z7xdPxhf7mKxJwvfMJ"
D = "1K6KoYC69NnafWJ7YgtrpwJxBLiijWqwa6"
E = "1AfCc4F9c4VTYSE31PUe2kUEKs6ZxiDjxm"
TAGS = [("/Spider/", "spider.json"), ("Mined by AntPool", "antpool.json"), ("/solo/", "solo.json"),
        ("/AntPool/", "antpool.json"), ("Pool", "other.json")]


def block(text, *addresses):
    return ["00" * 32, text.encode("latin-1").hex(), list(addresses)]


class Attribute(unittest.TestCase):
    def test_rules(self):
        have = {
            1: block("x/Spider/y", A),             # one payee: kept
            2: block("Mined by AntPool", B, C),    # two payees, three blocks: kept
            3: block("Mined by AntPool", B, C),
            4: block("Mined by AntPool", B, C),
            5: block("/solo/", D, E),              # two payees, once: left out
            6: block("/Spider/ /solo/", A),        # two pools' tags: left out
            7: block("/Spider/", D, E, A),         # three payees: left out
            8: block("nothing", "1Ca1KNQQo8akbrwTjjXuk8aikvC2pwodU2"),
        }
        groups, stats, shared = cp.attribute(have, TAGS)
        got = {f: sorted(a for a, _h in rows) for f, rows in groups.items()}
        self.assertEqual(got, {"spider.json": [A], "antpool.json": sorted([B, C])})
        self.assertEqual(stats["tagged"], 7)
        self.assertEqual(stats["two pools"], 1)
        self.assertEqual(stats["several addresses"], 1)
        self.assertEqual(stats["two-payee address in too few blocks"], 2)
        self.assertEqual(shared, set())

    def test_shorter_tag_inside_longer_one(self):
        # "Pool" (another pool) is inside "Mined by AntPool": the block is AntPool's.
        groups, stats, _ = cp.attribute({1: block("Mined by AntPool", A)}, TAGS)
        self.assertEqual(list(groups), ["antpool.json"])
        self.assertEqual(stats["two pools"], 0)

    def test_solo_service_left_out(self):
        # A solo pool pays the miner who found the block: never the service's address.
        tags = TAGS + [("/solo.ckpool.org/", "solo-ck.json")]
        have = {h: block("/solo.ckpool.org/", A) for h in range(1, 5)}
        groups, stats, _ = cp.attribute(have, tags)
        self.assertEqual(groups, {})
        self.assertEqual(stats["solo service"], 4)

    def test_address_of_two_pools_left_out(self):
        have = {1: block("/Spider/", A), 2: block("/solo/", A)}
        groups, _stats, shared = cp.attribute(have, TAGS)
        self.assertEqual(groups, {})
        self.assertEqual(shared, {A})


class Resume(unittest.TestCase):
    """A row cut by a stop, and a height lost by an earlier run, are read again (audit PY-16)."""

    def test_a_cut_row_and_a_gap_are_read_again(self):
        import json
        import shutil
        import tempfile
        d = tempfile.mkdtemp()
        saved = (cp.get, cp.time.sleep)
        try:
            def row(h):
                return json.dumps([h, f"{h:064x}", "00", [A]], separators=(",", ":"))

            # 110..106 stored, 108 lost earlier, and the row of 105 cut by a stop.
            with open(cp.blocks_path(d), "w", encoding="utf-8") as f:
                f.write("".join(row(h) + "\n" for h in (110, 109, 107, 106)) + row(105)[:20])

            def get(url):
                if url.endswith("/tip/height"):
                    return b"200"
                h = int(url.rsplit("/", 1)[1])
                return json.dumps([{"height": x, "id": f"{x:064x}",
                                    "extras": {"coinbaseRaw": "00", "coinbaseAddresses": [A]}}
                                   for x in range(h, max(h - 15, -1), -1)]).encode()

            cp.get, cp.time.sleep = get, (lambda _s: None)
            cp.read(d, "host", 0, 100)
            self.assertEqual(sorted(cp.stored(d)), list(range(100, 111)))
            with open(cp.blocks_path(d), encoding="utf-8") as f:
                lines = f.read().splitlines()
            self.assertEqual(len(lines), 11)  # no fragment, no height twice
        finally:
            cp.get, cp.time.sleep = saved
            shutil.rmtree(d)


if __name__ == "__main__":
    unittest.main()
