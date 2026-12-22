#!/usr/bin/env python3
"""Tests of tools/import_codatta.py on 17 real rows of Codatta's public sample
(tools/fixtures/codatta/sample-rows.csv, the file of 2025-12-08).

Run: python3 -B tools/test_import_codatta.py"""

import os
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_codatta as codatta  # noqa: E402

ROWS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "codatta", "sample-rows.csv")
KRAKEN = "39q4jZB1VqzeeWhPxx834AEXmke6UQBJ7t"
COINBASE = "3NgkrQZtaazVcoRMwTiYP9ZVDBrSQdcVMK"


def rows():
    with open(ROWS, encoding="utf-8") as f:
        return f.read()


class Import(unittest.TestCase):
    def test_named_services_are_taken_and_the_rest_counted(self):
        groups, counts, agreement = codatta.read(rows())
        self.assertEqual(counts, {"rows": 17, "taken": 12, "no_entity": 2, "not_the_service": 2,
                                  "other_category": 1, "invalid": 0, "repeated": 0, "labelled_elsewhere": 0})
        self.assertEqual(agreement, {"same": 0, "other": 0, "others": []})
        by = {(e, c, s): g for (e, c, s), g in groups.items()}
        self.assertEqual(len(by[("Coinbase", "exchange", "external")]["bitcoin"]), 3)
        # Ethereum addresses are kept in lower case, whatever case the row has.
        self.assertEqual(by[("SushiSwap", "dex", "external")]["ethereum"],
                         ["0x78cd9e992ac79f078d9d6d936a4a24c8f8c8ae6d"])
        # The first of a row's categories the tool knows words it: "FIAT;Exchange" is an exchange.
        self.assertEqual(by[("Kraken", "exchange", "ground_truth")]["bitcoin"], [KRAKEN])
        self.assertIn(("Bitfinex", "exchange", "ground_truth"), by)
        self.assertIn(("Mixero", "mixer", "ground_truth"), by)
        self.assertIn(("Cryptopay", "payment_processor", "external"), by)
        # The sample's "Mxc" is the exchange the other packs call MEXC.
        self.assertIn(("MEXC", "exchange", "external"), by)
        # Callers of a payment service are not the service; a charity is no end of a trace.
        self.assertFalse(any(e in ("Coinbase Commerce", "Endaoment") for e, _, _ in by))

    def test_an_address_another_pack_labels_is_left_out_and_the_names_compared(self):
        with tempfile.TemporaryDirectory() as out:
            os.makedirs(os.path.join(out, "sets"))
            with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "x"\n[[group]]\nentity = "Kraken 4"\n'
                        f'bitcoin = ["{KRAKEN}"]\n'
                        '[[group]]\nentity = "Bitstamp"\n'
                        'ethereum = ["0xC72202D432A70251CA025D2CF43CE162F56D962C"]\n'
                        '[[set]]\nentity = "Coinbase"\nchain = "bitcoin"\nform = "p2sh"\n'
                        'file = "c.bin"\nkey_bytes = 8\n')
            _, program = codatta.sets.bitcoin_program(COINBASE)
            with open(os.path.join(out, "sets", "c.bin"), "wb") as f:
                f.write(program[:8])
            counts, agreement = codatta.write(ROWS, out, "2025-12-08")
            self.assertEqual((counts["taken"], counts["labelled_elsewhere"]), (9, 3))
            # Kraken (a wallet number aside) and Coinbase (in an address set) agree; Upbit's row is
            # an address the other pack gives to Bitstamp.
            self.assertEqual((agreement["same"], agreement["other"]), (2, 1))
            self.assertEqual(agreement["others"][0][2:], ("Upbit", ["Bitstamp"]))
            with open(os.path.join(out, "codatta-sample.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual((pack["pack"]["confidence"], pack["pack"]["basis"]), ("low", "third_party"))
            self.assertEqual(pack["pack"]["as_of"], "2025-12-08")
            self.assertIn("states no source", pack["pack"]["caution"])
            self.assertIn("2 name the same exchange and 1 another", pack["pack"]["description"])
            listed = [a for g in pack["group"] for c in ("bitcoin", "ethereum") for a in g.get(c, [])]
            self.assertEqual(len(listed), 9)
            self.assertNotIn(KRAKEN, listed)
            self.assertNotIn(COINBASE, listed)
            self.assertTrue(all(g["category"] in codatta.WORDS and "no source given" in g["role"] for g in pack["group"]))

    def test_another_layout_or_a_bad_address_does_not_pass(self):
        with self.assertRaises(ValueError):
            codatta.read("chain,address,name\nBitcoin,x,y\n")
        with self.assertRaises(ValueError):
            codatta.read(rows().replace("Bitcoin,3NgkrQ", "Dogecoin,3NgkrQ"))
        with self.assertRaises(ValueError):
            codatta.read(rows().replace("Mixero,Mixer,ground_truth", "Mixero,Mixer,heuristics"))
        # One changed character: the checksum fails, the row is counted and nothing is guessed.
        _, counts, _ = codatta.read(rows().replace(COINBASE, COINBASE[:-1] + "L"))
        self.assertEqual((counts["invalid"], counts["taken"]), (1, 11))
        with tempfile.TemporaryDirectory() as out, tempfile.NamedTemporaryFile("w", suffix=".csv") as empty:
            empty.write("chain,address,label,entity,categories,src\nBitcoin,12x32b2onnti6x5gMWskpu2YdDXUqywCCW,,,Theft,ground_truth\n")
            empty.flush()
            with self.assertRaises(ValueError):
                codatta.write(empty.name, out, "2025-12-08")

    def test_names_are_compared_as_services(self):
        self.assertTrue(codatta.same_name("Huobi", "Huobi (HTX)"))
        self.assertTrue(codatta.same_name("Gate.io", "Gate.io 3"))
        self.assertFalse(codatta.same_name("Upbit", "Bitstamp"))
        self.assertFalse(codatta.same_name("", "Binance"))


if __name__ == "__main__":
    unittest.main()
