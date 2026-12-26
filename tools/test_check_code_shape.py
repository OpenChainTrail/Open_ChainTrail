#!/usr/bin/env python3
"""Tests of tools/check_code_shape.py on small pieces of Rust.
Run: python3 -B tools/test_check_code_shape.py"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_code_shape as ccs  # noqa: E402


def items(text):
    return [item for _, item in ccs.refused(text)]


class CheckerApart(unittest.TestCase):
    def test_the_client_and_its_errors_are_allowed(self):
        self.assertEqual(items("use ct_providers::{HttpClient, ProviderError, Result, Transport};"), [])
        self.assertEqual(items("Err(ct_providers::ProviderError::Unsupported(_)) => {}"), [])
        self.assertEqual(items("ct_providers::blockstream::blockstream_key_from_env()"), [])

    def test_a_parser_is_refused_however_it_is_named(self):
        self.assertEqual(items("use ct_providers::evm::hex_u64;"), ["evm::hex_u64"])
        self.assertEqual(items("use ct_providers::{Result, evm::{self, hex_u64}};"), ["evm", "evm::hex_u64"])
        self.assertEqual(items("use ct_providers::{\n    Result,\n    bridges as b,\n};"), ["bridges"])
        self.assertEqual(items("let d = ct_providers::bridges::bridge_deposits(logs);"), ["bridges::bridge_deposits"])
        self.assertEqual(items("use ct_providers::*;"), ["*"])
        self.assertEqual(items("use ct_providers::blockstream::*;"), ["blockstream::*"])
        self.assertEqual(items("use ct_providers as p;"), [""])
        self.assertEqual(items("use ct_providers::{self as p};"), [""])

    def test_words_in_comments_and_strings_name_nothing(self):
        self.assertEqual(items("//! apart from the reader (`ct_providers::bridges`)\n/* ct_providers::evm */"), [])
        self.assertEqual(items('let s = "ct_providers::evm"; let r = r#"ct_providers::"evm""#;'), [])
        # A quote as a character opens no string.
        self.assertEqual(items("let q = '\"'; use ct_providers::evm; let p = '\"';"), ["evm"])
        self.assertEqual(items("fn f<'a>(x: &'a str) { ct_providers::evm::f(x) }"), ["evm::f"])

    def test_the_line_is_the_one_it_stands_on(self):
        self.assertEqual(ccs.refused("// one\n\nuse ct_providers::evm;"), [(3, "evm")])

    def test_the_checker_as_it_is_passes(self):
        for f in ccs.CHECKER.rglob("*.rs"):
            self.assertEqual(ccs.refused(f.read_text(encoding="utf-8")), [], f)
            self.assertEqual(ccs.borrowed(f.read_text(encoding="utf-8")), [], f)

    def test_a_rule_of_the_engine_is_refused_outside_tests(self):
        rule = "use ct_heuristics::account::contract_wallet;"
        self.assertEqual(ccs.borrowed(rule), [(1, "ct_heuristics::account::contract_wallet")])
        self.assertEqual(ccs.borrowed("use ct_trace::account::SELF_TRANSFER_ROOM;"), [(1, "ct_trace::account::SELF_TRANSFER_ROOM")])
        self.assertEqual(ccs.borrowed("use ct_trace::CheckStep;\nuse ct_trace::testing::Recording;"), [])
        self.assertEqual(ccs.borrowed("fn f() {}\n#[cfg(test)]\nmod tests { " + rule + " }"), [])


if __name__ == "__main__":
    unittest.main()
