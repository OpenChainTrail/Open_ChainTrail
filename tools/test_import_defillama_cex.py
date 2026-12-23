#!/usr/bin/env python3
"""Tests of tools/import_defillama_cex.py on parts of DefiLlama's adapter files as they stood on
2026-12-22 (tools/fixtures/defillama_cex: five adapters of cex/index.js, cex/gate-us.js whole,
projects/coinex/index.js whole, and the Bitcoin address book cut to the keys those name).

Run: python3 -B tools/test_import_defillama_cex.py"""

import os
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_defillama_cex as llama  # noqa: E402

CLONE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures", "defillama_cex")
PROBIT = "0xf71afe21cd32959113fc47ae2ef886b43a9413d5"
PROBIT_TRON = "TPkn5zpxXr8jaNqvgVoFanTsvXCbNXJ8GB"
COINEX_TRON = "TS98H6jSx6uv1gG1vx6CJZMeYGkMZXgQ7K"


class Read(unittest.TestCase):
    def test_owners_are_read_per_adapter_and_chain_without_running_the_files(self):
        found = llama.read_clone(CLONE)
        self.assertEqual({c: len(a) for c, a in found["probit"].items()}, {"ethereum": 3, "tron": 3, "bitcoin": 4})
        self.assertIn(PROBIT, found["probit"]["ethereum"])
        # A file of one adapter, and an older one under projects/ whose Bitcoin list is the book's.
        self.assertEqual(set(found["gate-us"]), {"arbitrum", "base", "bitcoin", "ethereum", "optimism", "tron"})
        self.assertEqual({c: len(a) for c, a in found["coinex"].items()}, {"ethereum": 14, "tron": 1, "bitcoin": 2})

    def test_only_the_chain_right_above_owners_counts(self):
        text = ('const configs = {\n  \'x\': {\n    bitcoincash: { owners: ["18G6Xwo3rD4Rqf1c9QVZKmWfrhPtRhjozX"] },\n'
                '    ethereumclassic: {\n      owners: [\n        "0x187e3534f461d7c59a7d6899a983a5305b48f93f"\n      ]\n    },\n'
                '    ethereum: {\n      ownTokens: ["0x75231f58b43240c9718dd58b4967c5114342a86c"],\n'
                '      owners: ["0x33ddd548fe3a082d753e5fe721a26e1ab43e3598"], // hot\n'
                '      // owners: ["0x90f86774e792e91cf81b2ff9f341efca649343a6"],\n    },\n'
                '    tron: { owners: ["TS98H6jSx6uv1gG1vx6CJZMeYGkMZXgQ7K"] },\n  },\n}\n')
        self.assertEqual(llama.owners_of(text), {"x": {"ethereum": ["0x33ddd548fe3a082d753e5fe721a26e1ab43e3598"],
                                                       "tron": [COINEX_TRON]}})

    def test_adapters_that_are_no_exchange_or_unknown_are_not_taken(self):
        found = llama.read_clone(CLONE)
        found["some-new-cex"] = {"ethereum": ["0x90f86774e792e91cf81b2ff9f341efca649343a6"]}
        groups, counts, _, unknown = llama.build(found)
        self.assertEqual(unknown, ["some-new-cex"])
        self.assertNotIn("21-co", llama.EXCHANGES)
        self.assertEqual(sorted(groups), ["CoinEx", "Gate US", "HashKey", "HashKey Exchange", "OKCoin", "ProBit"])
        self.assertEqual(counts["taken"], sum(len(a) for g in groups.values() for a in g.values()))
        self.assertEqual(counts["invalid"], 0)

    def test_a_malformed_address_and_one_under_two_exchanges_are_left_out(self):
        found = {"probit": {"ethereum": [PROBIT, "0xF71AFE21cd32959113fc47ae2ef886b43a9413d5"], "tron": [PROBIT_TRON]},
                 "coinex": {"tron": [PROBIT_TRON, COINEX_TRON]},
                 "hashkey": {"bitcoin": ["bc1qlrawqecuwgpzzwh04pkhtfsqsk33kald22ds3c"]},
                 "hashkey-exchange": {"bitcoin": ["bc1qlrawqecuwgpzzwh04pkhtfsqsk33kald22ds3c"]}}
        groups, counts, _, _ = llama.build(found)
        self.assertEqual((counts["invalid"], counts["two_exchanges"]), (1, 1))
        self.assertEqual(groups["ProBit"], {"ethereum": [PROBIT]})
        self.assertEqual(groups["CoinEx"], {"tron": [COINEX_TRON]})
        # Two adapters of one exchange are one claim, kept under the first.
        self.assertEqual(groups["HashKey"], {"bitcoin": ["bc1qlrawqecuwgpzzwh04pkhtfsqsk33kald22ds3c"]})


class Write(unittest.TestCase):
    def other_pack(self, out, entity, confidence="medium", category="exchange"):
        os.makedirs(os.path.join(out, "sets"), exist_ok=True)
        with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
            f.write(f'[pack]\nid = "x"\ncategory = "{category}"\nconfidence = "{confidence}"\n'
                    f'[[group]]\nentity = "{entity}"\nethereum = ["{PROBIT}"]\n')

    def run_build(self, out):
        listed, in_sets = llama.labelled_elsewhere(out)
        return llama.build(llama.read_clone(CLONE), listed, in_sets)

    def test_an_address_another_pack_labels_is_left_out_and_the_names_compared(self):
        with tempfile.TemporaryDirectory() as out:
            self.other_pack(out, "ProBit 2")
            groups, counts, agreement, _ = self.run_build(out)
            self.assertEqual((counts["labelled_elsewhere"], agreement["same"], agreement["other"]), (1, 1, 0))
            self.assertNotIn(PROBIT, groups["ProBit"]["ethereum"])
            self.other_pack(out, "Bitstamp")
            _, _, agreement, _ = self.run_build(out)
            self.assertEqual(agreement["others"], [("ethereum", PROBIT, "ProBit", ["Bitstamp"])])

    def test_a_low_label_elsewhere_does_not_keep_the_address_out(self):
        with tempfile.TemporaryDirectory() as out:
            self.other_pack(out, "Somebody", confidence="low")
            groups, counts, agreement, _ = self.run_build(out)
            self.assertIn(PROBIT, groups["ProBit"]["ethereum"])
            self.assertEqual((counts["labelled_elsewhere"], agreement["same"] + agreement["other"]), (0, 0))

    def test_an_address_in_a_set_is_left_out(self):
        with tempfile.TemporaryDirectory() as out:
            os.makedirs(os.path.join(out, "sets"))
            with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "x"\n[[set]]\nentity = "E"\nchain = "tron"\nfile = "t.bin"\n')
            with open(os.path.join(out, "sets", "t.bin"), "wb") as f:
                f.write(bytes.fromhex(llama.la.tron_to_hex(PROBIT_TRON)))
            groups, counts, _, _ = self.run_build(out)
            self.assertEqual(counts["in_a_set"], 1)
            self.assertNotIn(PROBIT_TRON, groups["ProBit"]["tron"])

    def test_too_little_to_compare_or_too_many_other_names_writes_nothing(self):
        with tempfile.TemporaryDirectory() as out:
            os.makedirs(os.path.join(out, "sets"))
            with self.assertRaises(ValueError):
                llama.write(CLONE, out, "2026-12-22")
            self.assertFalse(os.path.exists(os.path.join(out, llama.PACK + ".toml")))

    def test_the_pack_says_what_it_rests_on(self):
        groups, counts, agreement, _ = llama.build(llama.read_clone(CLONE))
        d = tomllib.loads(llama.pack_text(groups, counts, agreement, "2026-12-22"))
        self.assertEqual((d["pack"]["confidence"], d["pack"]["basis"], d["pack"]["category"]),
                         ("medium", "third_party", "exchange"))
        self.assertIn("no source for a single address", d["pack"]["caution"])
        probit = next(g for g in d["group"] if g["entity"] == "ProBit")
        self.assertEqual(probit["ethereum"], sorted(probit["ethereum"]))
        self.assertIn(PROBIT, probit["ethereum"])


if __name__ == "__main__":
    unittest.main()
