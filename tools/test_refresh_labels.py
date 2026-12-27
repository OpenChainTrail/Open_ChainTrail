#!/usr/bin/env python3
"""Tests of tools/refresh_labels.py (ADR-0106): what a source may do to the packs, on a small checkout
made here, with sources that write what each test needs. No request.
Run: python3 -B tools/test_refresh_labels.py"""

import datetime
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import refresh_labels as rl  # noqa: E402

TODAY = datetime.date(2026, 12, 22)


def address(i):
    return f"0x{i:040x}"


def pack(id, rows, as_of="2026-12-15"):
    """A pack's text; rows: [(entity, address, {group fields})]."""
    lines = ["[pack]", f'id = "{id}"', f'as_of = "{as_of}"', 'category = "exchange"', 'confidence = "high"']
    for entity, a, fields in rows:
        lines += ["", "[[group]]", f'entity = "{entity}"', *(f'{k} = "{v}"' for k, v in fields.items()),
                  f'ethereum = ["{a}"]']
    return "\n".join(lines) + "\n"


def named(n, start=1, entity="Acme"):
    return [(entity, address(i), {}) for i in range(start, start + n)]


def ended(first, last):
    """Acme's addresses of these numbers as its import tool writes the ones the list has no more."""
    return [("Acme", address(i), {"listed_to": "2026-12-15", "confidence": "medium"})
            for i in range(first, last + 1)]


class Refresh(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp()
        self.out = os.path.join(self.root, "data", "labels")
        os.makedirs(self.out)
        self.write("ex-acme", pack("ex-acme", named(40)))
        self.write("tags", pack("tags", named(3, 500, "Somebody")))
        with open(os.path.join(self.out, "SOURCES.md"), "w", encoding="utf-8") as f:
            f.write("# Sources\n")
        for cmd in (["init", "-q"], ["add", "-A"],
                    ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "commit", "-qm", "x"]):
            subprocess.run(["git", "-C", self.root, *cmd], check=True)
        self.folder = rl.Folder(self.out)

    def tearDown(self):
        shutil.rmtree(self.root)

    def write(self, id, text):
        with open(os.path.join(self.out, id + ".toml"), "w", encoding="utf-8") as f:
            f.write(text)

    def text(self, id):
        return rl.read(os.path.join(self.out, id + ".toml"))

    def go(self, text=None, stage="own", read=None, keeps=False):
        source = rl.Source("ex-acme", "Acme's list", ["ex-acme"],
                           read or (lambda c: self.write("ex-acme", text)), True, keeps)
        return rl.refresh(source, None, self.folder, stage, TODAY)

    def put_back(self):
        self.assertEqual(self.text("ex-acme"), pack("ex-acme", named(40)))
        self.assertTrue(self.folder.clean())

    def test_new_labels_are_kept(self):
        row = self.go(pack("ex-acme", named(42), "2026-12-22"))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(len(row["changes"]["ex-acme"]["added"]), 2)
        self.assertEqual(self.folder.touched(), [])  # it is the state the next source starts from
        self.assertIn(address(42), self.text("ex-acme"))

    def test_a_failure_leaves_every_label(self):
        def half_way(_c):
            self.write("ex-acme", "[pack")
            self.write("new", "x")
            raise RuntimeError("HTTP Error 503\n: Service   Unavailable")
        row = self.go(read=half_way)
        self.assertEqual((row["outcome"], row["why"]), ("failed", "HTTP Error 503 : Service Unavailable"))
        self.put_back()

    def test_a_list_cut_short_is_refused_in_both_stages(self):
        for stage in ("own", "others"):
            row = self.go(pack("ex-acme", named(20)), stage)
            self.assertEqual(row["outcome"], "failed")
            self.assertIn("20 of 40 labels would be lost", row["why"])
            self.put_back()
            row = self.go(pack("ex-acme", []), stage)
            self.assertIn("empty", row["why"])
            self.put_back()
            # An exchange's tool keeps what the list has no more with its last date: cut short all the same.
            row = self.go(pack("ex-acme", named(28) + ended(29, 40)), stage)
            self.assertEqual(row["outcome"], "failed")
            self.assertIn("12 addresses fewer than the 40 it had", row["why"])
            self.put_back()

    def test_a_list_that_replaces_its_addresses_is_not_cut_short(self):
        # As Bitstamp's of 2026-12-27: 157 of 612 replaced, 665 listed. The old ones keep their name.
        row = self.go(pack("ex-acme", named(28) + ended(29, 40) + named(14, 100), "2026-12-22"))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(rl.count_words(row["changes"]),
                         "14 added, 12 no longer listed (kept, with the last date)")
        # Two of them are listed again a week later, as they were before.
        row = self.go(pack("ex-acme", named(30) + ended(31, 40) + named(14, 100), "2026-12-29"))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(rl.count_words(row["changes"]), "2 listed again")

    def test_a_pack_that_no_longer_parses_is_refused(self):
        self.assertEqual(self.go("not a pack")["outcome"], "failed")
        self.put_back()

    def test_another_sources_pack_is_never_touched(self):
        row = self.go(read=lambda c: self.write("tags", pack("tags", [])))
        self.assertIn("not its own", row["why"])
        self.assertIn("Somebody", self.text("tags"))

    def test_a_label_taken_away_waits_for_a_look(self):
        smaller = pack("ex-acme", named(39))
        row = self.go(smaller)
        self.assertEqual(row["outcome"], "handed over")
        self.assertIn("1 label(s) taken away", row["why"])
        self.put_back()
        row = self.go(smaller, "others")
        self.assertEqual(row["outcome"], "changed")
        self.assertIn("taken away", row["why"])

    def test_a_label_another_pack_took_over_is_not_lost(self):
        self.write("tags", pack("tags", named(25, 1, "Acme 7") + named(1, 500, "Somebody")))
        self.folder.keep()
        row = self.go(pack("ex-acme", named(15, 26)))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(rl.count_words(row["changes"]), "25 left to another pack with the same name")

    def test_what_a_source_dropped_stays_with_its_last_date(self):
        smaller = pack("ex-acme", named(38), "2026-12-22")
        row = self.go(smaller, keeps=True)
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(rl.count_words(row["changes"]), "2 no longer listed (kept, with the last date)")
        found, _ = rl.labels(self.text("ex-acme"))
        self.assertEqual(found[("ethereum", address(40), "Acme")], ("exchange", "medium", True))
        self.assertIn('listed_to = "2026-12-15"', self.text("ex-acme"))
        # The next week's read, still without them, changes nothing; one listed again is current again.
        self.assertEqual(self.go(smaller, keeps=True)["outcome"], "unchanged")
        self.assertEqual(self.go(pack("ex-acme", named(39), "2026-12-29"), "others", keeps=True)["outcome"], "changed")
        found, _ = rl.labels(self.text("ex-acme"))
        self.assertEqual([found[("ethereum", address(i), "Acme")][2] for i in (39, 40)], [False, True])
        # A list cut short is refused all the same.
        self.assertEqual(self.go(pack("ex-acme", named(10)), keeps=True)["outcome"], "failed")

    def test_what_else_waits_for_a_look(self):
        renamed = named(39) + [("Other", address(40), {})]
        lower = named(39) + [("Acme", address(40), {"confidence": "low"})]
        many = named(40 + rl.LOOK_ADDED_MIN + 1)
        elsewhere = named(40) + [("Acme", address(500), {})]
        fewer = named(35) + ended(36, 40)
        replaced = named(19) + ended(20, 40) + named(21, 100)
        for rows, why in ((renamed, "say something else"), (lower, "say something else"), (many, "at once"),
                          (elsewhere, "Somebody there"), (fewer, "5 addresses fewer than before"),
                          (replaced, "21 of 40 addresses replaced at once")):
            row = self.go(pack("ex-acme", rows))
            self.assertEqual(row["outcome"], "handed over", why)
            self.assertIn(why, row["why"])
            self.put_back()

    def test_a_few_ended_listings_are_kept(self):
        row = self.go(pack("ex-acme", named(38) + ended(39, 40)))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        self.assertEqual(rl.count_words(row["changes"]), "2 no longer listed (kept, with the last date)")

    def test_a_new_date_alone_changes_nothing_until_it_is_old(self):
        self.assertEqual(self.go(pack("ex-acme", named(40), "2026-12-22"))["outcome"], "unchanged")
        self.put_back()
        self.write("ex-acme", pack("ex-acme", named(40), "2026-11-20"))
        self.folder.keep()
        # The same old date read again is no news either (a repository nobody has changed).
        with open(os.path.join(self.out, "SOURCES.md"), "a", encoding="utf-8") as f:
            f.write("read again\n")
        self.assertEqual(self.go(pack("ex-acme", named(40), "2026-11-20"))["outcome"], "unchanged")
        self.assertEqual(self.go(pack("ex-acme", named(40), "2026-12-22"))["outcome"], "read again")
        self.assertIn("2026-12-22", self.text("ex-acme"))

    def a_set(self, entity, *numbers):
        os.makedirs(os.path.join(self.out, "sets"), exist_ok=True)
        with open(os.path.join(self.out, "sets", entity), "wb") as f:
            f.write(b"".join(bytes.fromhex(address(i)[2:]) for i in numbers))
        self.write("set-" + entity, f'[pack]\nid = "set-{entity}"\n[[set]]\nchain = "ethereum"\n'
                                    f'entity = "{entity}"\nfile = "{entity}"\n')
        self.folder.keep()

    def test_an_address_a_set_holds_under_the_same_name_stays_in_both(self):
        self.a_set("Acme", 7000, 7001, 7005)
        row = self.go(pack("ex-acme", named(40) + [("Acme 7", address(7001), {})]))
        self.assertEqual((row["outcome"], row["why"]), ("changed", ""))
        with open(os.path.join(self.out, "sets", "Acme"), "rb") as f:
            self.assertEqual(len(f.read()), 60)

    def test_an_address_a_set_gives_to_another_waits_and_is_pruned(self):
        self.a_set("Acme", 7001)
        self.a_set("Somebody", 7000, 7002)
        grown = pack("ex-acme", named(40) + named(2, 7001))
        row = self.go(grown)
        self.assertEqual(row["outcome"], "handed over")
        self.assertIn(f"1 new address(es) that an address set gives to somebody else, such as {address(7002)}: "
                      "Acme here, Somebody there", row["why"])
        pruned = []
        write_sources, rl.sets.write_sources = rl.sets.write_sources, lambda out: None
        try:
            source = rl.Source("ex-acme", "Acme", ["ex-acme"], lambda c: self.write("ex-acme", grown), True)
            row = rl.refresh(source, None, self.folder, "others", TODAY, lambda *a: pruned.append(a))
        finally:
            rl.sets.write_sources = write_sources
        program = ("ethereum", None, bytes.fromhex(address(7002)[2:]))
        self.assertEqual((row["outcome"], pruned), ("changed", [(self.folder.out, {program})]))

    def test_the_report_cannot_be_steered_from_outside(self):
        rows = [{"id": "x", "title": "X", "outcome": "failed", "changes": {},
                 "why": "<img src=x> @somebody [click](https://example.invalid) | `x` #1"}]
        text = rl.report(rows, "own")
        self.assertNotRegex(text, r"(?<!\\)[<@\[`#|]")
        self.assertNotIn("https://", text)

    def test_same_name(self):
        for a, b in (("Binance", "Binance 14"), ("Huobi (HTX)", "HTX"), ("OKX", "okx: hot wallet")):
            self.assertTrue(rl.same_name(a, b), (a, b))
        self.assertFalse(rl.same_name("Binance", "Property in a US forfeiture notice (FBI, asset 1)"))

    def test_the_real_sources(self):
        ids = [s.id for s in rl.SOURCES]
        self.assertEqual(len(ids), len(set(ids)))
        labels = os.path.join(rl.ROOT, "data", "labels")
        owned = []
        for s in rl.SOURCES:
            packs = s.packs(labels) if callable(s.packs) else s.packs
            self.assertTrue(packs, s.id)
            owned += packs
            for p in packs:
                self.assertTrue(os.path.exists(os.path.join(labels, p + ".toml")), p)
        self.assertEqual(len(owned), len(set(owned)), "two sources write one pack")
        # Nothing here takes a key.
        with open(rl.__file__, encoding="utf-8") as f:
            self.assertIsNone(re.search(r"CT_[A-Z]+_KEY|os\.environ", f.read()))


if __name__ == "__main__":
    unittest.main()
