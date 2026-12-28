#!/usr/bin/env python3
"""Tests of tools/import_tron_deposits.py on small exports written for each test.
Run: python3 -B tools/test_import_tron_deposits.py"""

import hashlib
import json
import os
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_tron_deposits as td  # noqa: E402
import label_addresses as la  # noqa: E402

ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def tron(n):
    """A made-up Tron address, valid by its checksum."""
    body = b"\x41" + hashlib.sha256(b"made up %d" % n).digest()[:20]
    raw = body + hashlib.sha256(hashlib.sha256(body).digest()).digest()[:4]
    x, out = int.from_bytes(raw, "big"), ""
    while x:
        x, r = divmod(x, 58)
        out = ALPHABET[r] + out
    return out


T = [tron(n) for n in range(200)]


def raw(address):
    return bytes.fromhex(la.tron_to_hex(address))


class TronDeposits(unittest.TestCase):
    def folder(self, groups=(), sets=()):
        """A label folder with one other pack: groups (entity, addresses) and Tron sets of 20-byte records."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        os.mkdir(os.path.join(tmp.name, "sets"))
        lines = ["[pack]", 'id = "other"', 'title = "Other"', 'confidence = "high"', 'source = "https://example.org"', 'as_of = "2026-12-01"']
        for entity, addresses in groups:
            lines += ["[[group]]", f'entity = "{entity}"', f"tron = {json.dumps(addresses)}"]
        for i, (entity, addresses) in enumerate(sets):
            with open(os.path.join(tmp.name, "sets", f"other.{i}.bin"), "wb") as f:
                f.write(b"".join(sorted(map(raw, addresses))))
            lines += ["[[set]]", f'entity = "{entity}"', 'chain = "tron"', f'file = "other.{i}.bin"', f"count = {len(addresses)}"]
        with open(os.path.join(tmp.name, "other.toml"), "w", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")
        with open(os.path.join(tmp.name, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Sources\n")
        return tmp.name

    def run_tool(self, packs, out, corrections=None):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        export = {"as_of": "2026-12-23", "window": "a test window", "packs": {}}
        for pack, entries in packs.items():
            export["packs"][pack] = []
            for entity, addresses in entries:
                file = f"{pack}.{len(export['packs'][pack])}.txt"
                with open(os.path.join(tmp.name, file), "w", encoding="utf-8") as f:
                    f.write("\n".join(addresses) + "\n")
                export["packs"][pack].append({"entity": entity, "category": "exchange", "note": "what it rests on", "file": file})
        with open(os.path.join(tmp.name, "deposits.json"), "w", encoding="utf-8") as f:
            json.dump(export, f)
        return td.run(tmp.name, out, corrections)

    def read(self, out, pack):
        with open(os.path.join(out, pack + ".toml"), "rb") as f:
            return tomllib.load(f)

    def test_one_set_per_service_with_the_first_eight_bytes_in_order(self):
        out = self.folder()
        self.run_tool({"tron-deposit-addresses": [("Paribu", T[:9]), ("Gate", T[9:12])]}, out)
        d = self.read(out, "tron-deposit-addresses")
        self.assertEqual((d["pack"]["basis"], d["pack"]["confidence"]), ("derived", "medium"))
        self.assertNotIn("named_by", d["pack"])
        self.assertEqual([(s["entity"], s["count"], s["role"]) for s in d["set"]],
                         [("Gate", 3, "customer deposit address"), ("Paribu", 9, "customer deposit address")])
        s = d["set"][1]
        with open(os.path.join(out, "sets", s["file"]), "rb") as f:
            data = f.read()
        self.assertEqual(data, b"".join(sorted(raw(a)[:8] for a in T[:9])))
        self.assertEqual((s["chain"], s["key_bytes"], s["sha3_256"]), ("tron", 8, hashlib.sha3_256(data).hexdigest()))
        self.assertEqual(len(s["sample"]), 3)
        self.assertLessEqual(set(s["sample"]), set(T[:9]))

    def test_a_third_partys_name_is_said_as_theirs(self):
        out = self.folder()
        self.run_tool({"tron-deposit-addresses-reported": [("AlphaPo", T[:3])]}, out)
        p = self.read(out, "tron-deposit-addresses-reported")["pack"]
        self.assertEqual(p["basis"], "third_party")
        self.assertIn("Arkham Intelligence", p["publisher"])
        # `named_by` says that a name is a whole group's: these addresses are matched one by one.
        self.assertNotIn("named_by", p)
        self.assertIn("has not confirmed", p["caution"])

    def test_an_address_labelled_elsewhere_is_left_there_and_counted(self):
        out = self.folder(groups=[("Paribu", [T[0]]), ("Gate", [T[1]])], sets=[("Paribu", T[2:5])])
        summaries, _ = self.run_tool({"tron-deposit-addresses": [("Paribu", T[:100])]}, out)
        self.assertEqual((summaries[0]["same"], summaries[0]["other"], summaries[0]["addresses"]), (4, 1, 95))
        self.assertIn("4 carry the same service's name and 1 another's", self.read(out, "tron-deposit-addresses")["pack"]["description"])

    def test_a_service_mixed_with_another_is_left_out_whole(self):
        out = self.folder(groups=[("Gate", T[:3])])
        summaries, _ = self.run_tool({"tron-deposit-addresses": [("Paribu", T[:20]), ("Kraken", T[20:30])]}, out)
        d = self.read(out, "tron-deposit-addresses")
        self.assertEqual([s["entity"] for s in d["set"]], ["Kraken"])
        self.assertIn("Paribu (3 of 20)", d["pack"]["description"])

    def test_a_bad_address_or_one_under_two_services_stops_the_run(self):
        with self.assertRaisesRegex(ValueError, "fail their checks"):
            self.run_tool({"tron-deposit-addresses": [("Paribu", [T[0][:-1] + ("1" if T[0][-1] != "1" else "2")])]}, self.folder())
        with self.assertRaisesRegex(ValueError, "stands under"):
            self.run_tool({"tron-deposit-addresses": [("Paribu", T[:3]), ("Gate", T[2:4])]}, self.folder())

    def test_an_address_taken_back_goes_and_a_doubtful_one_is_low(self):
        out = self.folder()
        fix = {"out": {"Paribu": T[:2]}, "low": {"Paribu": [T[2]]}}
        summaries, _ = self.run_tool({"tron-deposit-addresses": [("Paribu", T[:9])]}, out, fix)
        self.assertEqual((summaries[0]["addresses"], summaries[0]["services"]), (7, 1))
        d = self.read(out, "tron-deposit-addresses")
        self.assertEqual([(s["count"], s.get("confidence"), s["file"]) for s in d["set"]],
                         [(6, None, "tron-deposit-addresses.paribu.tron.bin"), (1, "low", "tron-deposit-addresses.paribu-low.tron.bin")])
        self.assertIn("Low: ", d["set"][1]["note"])
        self.assertEqual(d["set"][1]["sample"], [T[2]])
        with self.assertRaisesRegex(ValueError, "does not hold"):
            self.run_tool({"tron-deposit-addresses": [("Paribu", T[3:9])]}, self.folder(), fix)

    def test_the_corrections_kept_are_addresses_named_once(self):
        with open(td.CORRECTIONS, encoding="utf-8") as f:
            fix = json.load(f)
        found = [a for kind in ("out", "low") for more in fix[kind].values() for a in more]
        self.assertEqual(len(found), len(set(found)))
        self.assertTrue(all(td.la.tron(a) for a in found))

    def test_a_second_run_replaces_the_first(self):
        out = self.folder()
        self.run_tool({"tron-deposit-addresses": [("Paribu", T[:3]), ("Gate", T[3:5])]}, out)
        self.run_tool({"tron-deposit-addresses": [("Paribu", T[:4])]}, out)
        sets = [n for n in os.listdir(os.path.join(out, "sets")) if n.startswith("tron-deposit-addresses.")]
        self.assertEqual(sets, ["tron-deposit-addresses.paribu.tron.bin"])
        with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
            self.assertEqual(f.read().count("BEGIN generated by " + td.TOOL), 1)


if __name__ == "__main__":
    unittest.main()
