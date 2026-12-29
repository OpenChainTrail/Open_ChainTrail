#!/usr/bin/env python3
"""Tests of tools/report_mutants.py, without a request. Run: python3 -B tools/test_report_mutants.py"""

import json
import os
import re
import tempfile
import unittest

import report_mutants as report

A = "crates/ct-verify/src/account/check/bands.rs:66:19: replace || with && in source_band"
B = "crates/ct-verify/src/account/check/balances.rs:112:30: replace && with || in balance_check_history"
RUN = "https://example.org/run"


class Read(unittest.TestCase):
    def test_both_tools_results_are_read_and_a_part_without_one_is_not_counted(self):
        with tempfile.TemporaryDirectory() as folder:
            def put(name, file, text):
                os.makedirs(os.path.join(folder, name))
                with open(os.path.join(folder, name, file), "w", encoding="utf-8") as out:
                    out.write(text)
            put("mutants-verify-0", "missed.txt", f"{A}\n")
            put("mutants-verify-1", "missed.txt", "")
            put("mutants-verify-2", "caught.txt", f"{B}\n")
            at = {"start": {"line": 7, "column": 3}}
            put("stryker-format", "mutation.json", json.dumps({"files": {"src/lib/format.ts": {"mutants": [
                {"status": "Survived", "mutatorName": "BlockStatement", "location": at},
                {"status": "Killed", "mutatorName": "StringLiteral", "location": at},
            ]}}}))
            self.assertEqual(report.read(folder), (["app/ui/src/lib/format.ts:7:3: BlockStatement", A], 3))


class Text(unittest.TestCase):
    def test_nothing_missed_closes_the_issue_only_when_every_part_ran(self):
        self.assertIsNone(report.text_of([], 28, 28, None, RUN))
        self.assertIn("1 of 28 parts left no result", report.text_of([], 27, 28, None, RUN))

    def test_what_is_new_comes_first_whatever_its_line(self):
        first = report.text_of([A], 28, 28, None, RUN)
        self.assertNotIn("New since", first)
        self.assertIn(f"- `{A}`", first)
        moved = A.replace(":66:19:", ":70:2:")
        second = report.text_of([B, moved], 28, 28, first, RUN)
        self.assertIn(f"New since the last run: 1\n- `{B}`\n", second)
        self.assertNotIn("New since", report.text_of([A], 28, 28, second, RUN))

    def test_a_second_one_of_a_kind_in_one_file_is_new(self):
        one, two = (f"app/ui/src/lib/report.ts:{at}: ConditionalExpression" for at in ("10:5", "700:9"))
        before = report.text_of([one], 34, 34, None, RUN)
        # Which of the two is the new one can't be told from the line numbers, so both are named.
        text = report.text_of([one, two], 34, 34, before, RUN)
        self.assertIn("New since the last run: 1", text)
        self.assertIn(f"- `{one}`\n- `{two}`", text.split("### All")[0])
        self.assertNotIn("New since", report.text_of([one, two], 34, 34, text, RUN))

    def test_a_long_list_is_cut_to_what_an_issue_holds(self):
        text = report.text_of([f"a.rs:{i}:1: replace {'x' * 80} with y{i}" for i in range(2_000)], 1, 1, None, RUN)
        self.assertLess(len(text), 65_536)
        self.assertIn("more lines: see the run", text)


class Workflow(unittest.TestCase):
    def test_the_job_expects_as_many_parts_as_the_run_has(self):
        path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".github", "workflows", "mutants.yml")
        with open(path, encoding="utf-8") as file:
            text = file.read()
        rust = len(re.findall(r"^ +- \{ name: .* id: ", text, re.M))
        ui = len(re.findall(r"^ +- \{ id: .* file: ", text, re.M))
        self.assertGreater(ui, 0)
        self.assertIn(f"tools/report_mutants.py results {rust + ui}\n", text)


if __name__ == "__main__":
    unittest.main()
