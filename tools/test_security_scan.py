#!/usr/bin/env python3
"""The security scan leaves out only code that tests run (ADR-0131). Run: python3 -B tools/test_security_scan.py"""

import os
import re
import subprocess
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEST_MODULE = re.compile(r"#\[cfg\((?:all\()?test\b[^\n]*\)\]\n(?:\s*#\[[^\n]*\]\n)*\s*(?:pub(?:\(\w+\))? )?mod tests;")


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


def left_out():
    """The patterns of the scan's `paths-ignore`, as expressions."""
    patterns = re.findall(r'(?m)^  - "([^"]+)"$', read(".github/codeql/config.yml").partition("paths-ignore:")[2])
    said = []
    for one in patterns:
        plain = re.escape(one).replace(r"\*\*/", "(?:.*/)?").replace(r"/\*\*", "/.*").replace(r"\*", "[^/]*")
        said.append((one, re.compile(plain)))
    return said


FILES = subprocess.run(["git", "ls-files"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split("\n")[:-1]
SKIPPED = [path for path in FILES if any(p.fullmatch(path) for _, p in left_out())]


class LeftOut(unittest.TestCase):
    def test_every_pattern_finds_something(self):
        self.assertGreater(len(left_out()), 8)
        for one, pattern in left_out():
            self.assertTrue(any(pattern.fullmatch(path) for path in FILES), one)

    def test_a_rust_module_left_out_is_built_for_tests_only(self):
        seen = 0
        for path in SKIPPED:
            inside = re.match(r"(.+/src(?:/.+?)?)/tests(?:\.rs$|/)", path)
            if not inside or not path.endswith(".rs"):
                continue
            seen += 1
            folder = inside[1]
            parents = [folder + ".rs", *(f"{folder}/{name}.rs" for name in ("mod", "lib", "main"))]
            self.assertTrue(any(TEST_MODULE.search(read(p)) for p in parents if p in FILES), f"{path}: no test module")
        self.assertGreater(seen, 20)

    def test_any_other_rust_file_left_out_is_a_test_or_an_example(self):
        for path in SKIPPED:
            if path.endswith(".rs") and "/src/" not in path:
                self.assertRegex(path, r"^(crates/[\w-]+|app/src-tauri)/(tests|examples)/")

    def test_nothing_in_the_program_or_the_tools_uses_what_is_left_out(self):
        for path in FILES:
            if path in SKIPPED or not path.endswith((".ts", ".tsx", ".mjs", ".py")):
                continue
            text = read(path)
            if path.endswith(".py"):
                self.assertNotRegex(text, r"(?m)^\s*(?:import|from) test_", path)
            else:
                self.assertNotRegex(text, r"""(?:from|import)\s*\(?\s*["'][^"']*(?:test-util|\.test|/e2e/)["']""", path)

    def test_the_scan_reads_the_list_and_leaves_out_test_modules(self):
        text = read(".github/workflows/security-scan.yml")
        self.assertIn("config-file: ./.github/codeql/config.yml", text)
        self.assertIn('CODEQL_EXTRACTOR_RUST_OPTION_CARGO_CFG_OVERRIDES: "-test"', text)
        self.assertNotIn("query-filters", read(".github/codeql/config.yml"), "no rule is switched off")


if __name__ == "__main__":
    unittest.main()
