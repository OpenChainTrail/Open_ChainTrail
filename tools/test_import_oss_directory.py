#!/usr/bin/env python3
"""Tests of tools/import_oss_directory.py on project files in OSS Directory's form.

Run: python3 -B tools/test_import_oss_directory.py"""

import os
import sys
import tempfile
import tomllib
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_oss_directory as oss  # noqa: E402

# Uniswap's entry in the directory, shortened (commit 4842aa3), and a second project.
UNISWAP = """version: 7
name: uniswap
display_name: Uniswap
blockchain:
  - address: "0xced01e7617bf6052a71154daa6d50d8b243f1b26"
    networks:
      - any_evm
    tags:
      - deployer
      - eoa
  - address: "0x7AC7499f3754B65CF9089db328ef51151a78EC00"
    networks:
      - base
    tags:
      - deployer
      - eoa
  - address: "0x2179a60856E37dfeAacA0ab043B931fE224b27B6"
    networks:
      - optimism
      - mode
    tags:
      - contract
      - factory
  - address: "0x1111111111111111111111111111111111111111"
    networks:
      - zora
    tags:
      - contract
  - address: "0x2222222222222222222222222222222222222222"
    networks:
      - mainnet
    tags:
      - safe
      - wallet
"""
OTHER = """version: 7
name: other
display_name: Other Project
blockchain:
  - address: "0x2179a60856e37dfeaaca0ab043b931fe224b27b6"
    networks:
      - optimism
    tags:
      - contract
  - address: "0x7ac7499f3754b65cf9089db328ef51151a78eC00"
    networks:
      - base
    tags:
      - contract
"""


class Import(unittest.TestCase):
    def checkout(self, tmp, files):
        d = os.path.join(tmp, "oss", "data", "projects", "u")
        os.makedirs(d)
        for name, text in files.items():
            with open(os.path.join(d, name), "w", encoding="utf-8") as f:
                f.write(text)
        return os.path.join(tmp, "oss")

    def test_entries_by_project_role_and_chain(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, "labels")
            os.makedirs(out)
            # An address another pack labels is left to that pack.
            with open(os.path.join(out, "other.toml"), "w", encoding="utf-8") as f:
                f.write('[pack]\nid = "x"\n[[group]]\nentity = "X"\n'
                        'ethereum = ["0x2222222222222222222222222222222222222222"]\n')
            counts = oss.write(self.checkout(tmp, {"uniswap.yaml": UNISWAP, "zother.yaml": OTHER}), out, "abc", "2026-11-24")
            # any_evm counts on four chains; the bad EIP-55 form of the second project is invalid.
            self.assertEqual(counts, {"taken": 6, "other_network": 1, "invalid": 1, "labelled_elsewhere": 1})
            with open(os.path.join(out, "oss-directory.toml"), "rb") as f:
                pack = tomllib.load(f)
            self.assertEqual(pack["pack"]["confidence"], "low")
            self.assertIn("not checked against the chain", pack["pack"]["caution"])
            groups = {(g["entity"], g["role"]): g for g in pack["group"]}
            deployer = groups[("Uniswap", "account the project lists as deploying its contracts")]
            self.assertEqual(deployer["ethereum"], ["0xced01e7617bf6052a71154daa6d50d8b243f1b26"])
            self.assertEqual(deployer["base"], ["0xced01e7617bf6052a71154daa6d50d8b243f1b26",
                                                "0x7ac7499f3754b65cf9089db328ef51151a78ec00"])
            factory = groups[("Uniswap", "factory contract the project lists as its own")]
            self.assertEqual(factory, {"entity": "Uniswap", "role": factory["role"],
                                       "optimism": ["0x2179a60856e37dfeaaca0ab043b931fe224b27b6"]})
            # The second project to list an address does not label it again.
            self.assertEqual(len(groups), 2)

    def test_an_unknown_tag_stops_the_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(ValueError):
                oss.read(self.checkout(tmp, {"u.yaml": UNISWAP.replace("- factory", "- treasury")}))


if __name__ == "__main__":
    unittest.main()
