#!/usr/bin/env python3
"""Tests of tools/import_justlend.py on JustLend's real contract directory of 2026-12-13
(tools/fixtures/justlend/contracts.json, without its testnet part).
Run: python3 -B tools/test_import_justlend.py"""

import json
import os
import shutil
import sys
import tempfile
import tomllib
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import import_justlend as jl  # noqa: E402

with open(os.path.join(HERE, "fixtures", "justlend", "contracts.json"), "rb") as _f:
    DATA = _f.read()


class JustLend(unittest.TestCase):
    def test_markets_and_the_contracts_funds_go_to(self):
        rows, as_of = jl.parse(DATA)
        notes = dict(rows)
        self.assertEqual(as_of, "2026-06-26")
        self.assertEqual(len(rows), 30)  # 24 markets and six other contracts
        self.assertEqual(notes["TXJgMdjVX5dKiQaUi9QobwNxtSQaFqccvd"], "jUSDT market: USDT supplied is held here")
        self.assertIn("legacy", notes["TL5x9MtSnDy537FXKx53yAaHRRNdg9TkkA"])  # jUSDJ
        self.assertIn("energy rental", notes["TU2MJ5Veik1LRAgjeSzEdvmDYx7mefJZvd"])
        # Not JustLend's to label, or nothing is paid to them: the USDT token, an implementation, a rate model.
        for other in ("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "TLjn59xNM7VEK6VZ3VQ8Y1ipxsdsFka5wZ",
                      "TTetZxp98wcPaciyBMHYvQkS735RZ3tyXY"):
            self.assertNotIn(other, notes)

    def test_another_shape_or_a_wrong_address_stops_the_run(self):
        d = json.loads(DATA)
        d["networks"]["mainnet"]["jtokens"]["jUSDT"]["status"] = "paused"
        with self.assertRaises(ValueError):
            jl.parse(json.dumps(d).encode())
        d = json.loads(DATA)
        d["networks"]["mainnet"]["strx"]["energy_rental"]["address"]["hex_evm"] = "0x" + "00" * 20
        with self.assertRaises(ValueError):
            jl.parse(json.dumps(d).encode())
        d = json.loads(DATA)
        del d["networks"]["mainnet"]["comptroller"]
        with self.assertRaises(ValueError):
            jl.parse(json.dumps(d).encode())

    def test_pack_and_sources(self):
        out = tempfile.mkdtemp()
        try:
            with open(os.path.join(out, "SOURCES.md"), "w", encoding="utf-8") as f:
                f.write("# Sources\n")
            rows, as_of = jl.parse(DATA)
            jl.write(rows, as_of, out)
            with open(os.path.join(out, "justlend.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual((pack["pack"]["category"], pack["pack"]["basis"]), ("defi", "entity_published"))
            self.assertEqual(sum(len(g["tron"]) for g in pack["group"]), 30)
            with open(os.path.join(out, "SOURCES.md"), encoding="utf-8") as f:
                self.assertIn("30 contracts", f.read())
        finally:
            shutil.rmtree(out)


if __name__ == "__main__":
    unittest.main()
