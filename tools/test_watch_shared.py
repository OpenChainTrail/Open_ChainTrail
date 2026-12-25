#!/usr/bin/env python3
"""Tests of tools/watch_shared.py, without a request. Run: python3 -B tools/test_watch_shared.py"""

import contextlib
import io
import json
import unittest
from unittest import mock

import watch_shared as shared


def answers(*given):
    """GitHub's answers one after another: a value, or the words with which `gh` refuses."""
    made = [mock.Mock(returncode=1, stdout=b"", stderr=one.encode()) if isinstance(one, str) else
            mock.Mock(returncode=0, stdout=one if isinstance(one, bytes) else json.dumps(one).encode(), stderr=b"")
            for one in given]
    return mock.patch.object(shared.subprocess, "run", side_effect=made)


class Asking(unittest.TestCase):
    def setUp(self):
        self.waits = []
        clock = mock.patch.object(shared, "time", mock.Mock(sleep=self.waits.append))
        clock.start()
        self.addCleanup(clock.stop)

    def test_what_is_asked_and_what_comes_back(self):
        with answers({"a": 1}) as run:
            self.assertEqual(shared.gh("repos/o/r"), {"a": 1})
        run.assert_called_once_with(["gh", "api", "repos/o/r"], input=None, capture_output=True)
        with answers({"number": 7}) as run:
            self.assertEqual(shared.gh("-X", "POST", "repos/o/r/issues", body={"title": "ä"}), {"number": 7})
        self.assertEqual(run.call_args.args[0], ["gh", "api", "-X", "POST", "repos/o/r/issues", "--input", "-"])
        self.assertEqual(json.loads(run.call_args.kwargs["input"]), {"title": "ä"})
        # A started workflow is answered with nothing.
        with answers(b""):
            self.assertIsNone(shared.gh("-X", "POST", "x", body={}))
        with answers(b"\x00\xff"):
            self.assertEqual(shared.gh_bytes("x"), b"\x00\xff")

    def test_a_refusal_ends_the_tool_with_githubs_words(self):
        with answers("gh: Resource not accessible by integration (HTTP 403)"):
            with self.assertRaisesRegex(SystemExit, r"^::error::gh api a b: gh: Resource .* \(HTTP 403\)$"):
                shared.gh("a", "b")
        self.assertEqual(self.waits, [])

    def test_a_question_is_asked_again_when_github_could_not_answer(self):
        with answers("gh: Bad Gateway (HTTP 502)", "error connecting to api.github.com", [1]):
            self.assertEqual(shared.gh("x"), [1])
        self.assertEqual(self.waits, shared.AGAIN)
        with answers("gh: HTTP 500", "gh: HTTP 500", "gh: HTTP 503"):
            with self.assertRaisesRegex(SystemExit, "HTTP 503"):
                shared.gh("x")

    def test_a_change_is_never_sent_twice(self):
        for words in (["-X", "POST", "x"], ["-X", "DELETE", "x"]):
            with answers("gh: Bad Gateway (HTTP 502)") as run, self.assertRaises(SystemExit):
                shared.gh(*words)
            self.assertEqual(run.call_count, 1)
        with answers("gh: Bad Gateway (HTTP 502)") as run, self.assertRaises(SystemExit):
            shared.gh("x", body={"a": 1})
        self.assertEqual((run.call_count, self.waits), (1, []))

    def test_only_nothing_there_is_none(self):
        with answers("gh: Not Found (HTTP 404)"):
            self.assertIsNone(shared.gh_or_none("x"))
        with answers({"a": 1}):
            self.assertEqual(shared.gh_or_none("x"), {"a": 1})
        with answers("gh: API rate limit exceeded (HTTP 403)"), self.assertRaises(SystemExit):
            shared.gh_or_none("x")

    def test_every_page_is_read(self):
        asked = []

        def gh(path):
            asked.append(path)
            page = int(path.rsplit("=", 1)[1])
            return list(range(100 * (page - 1), min(100 * page, 230)))

        with mock.patch.object(shared, "gh", gh):
            self.assertEqual(shared.every("tags"), list(range(230)))
        self.assertEqual(asked, [f"tags?per_page=100&page={page}" for page in (1, 2, 3)])
        with mock.patch.object(shared, "gh", return_value={"runs": [1, 2], "total_count": 2}) as one:
            self.assertEqual(shared.every("runs?a=b", "runs"), [1, 2])
        one.assert_called_once_with("runs?a=b&per_page=100&page=1")


class TheIssue(unittest.TestCase):
    OPEN = [{"title": "Other", "number": 1, "body": "x"}, {"title": "Mine", "number": 2, "body": "old"}]

    def keep(self, text, there=OPEN, dry=False, title="Mine"):
        """What `keep_issue` returned and every change it sent."""
        sent = []

        def gh(*args, body=None):
            if args[0] == "-X":
                sent.append((args[1], args[2], body))
                return {"number": 3}
            self.assertEqual(args, ("repos/o/r/issues?state=open&creator=github-actions%5Bbot%5D&per_page=100",))
            return there

        with mock.patch.object(shared, "gh", gh), contextlib.redirect_stdout(io.StringIO()):
            return shared.keep_issue("o/r", title, text, dry), sent

    def test_it_is_opened_with_the_label_and_returned(self):
        made, sent = self.keep("new", there=self.OPEN[:1])
        self.assertEqual(made, {"number": 3})
        self.assertEqual(sent, [("POST", "repos/o/r/issues", {"title": "Mine", "body": "new", "labels": ["agents"]})])

    def test_it_is_brought_up_to_date_and_closed(self):
        self.assertEqual(self.keep("new"), (None, [("PATCH", "repos/o/r/issues/2", {"body": "new"})]))
        self.assertEqual(self.keep(None), (None, [("PATCH", "repos/o/r/issues/2", {"state": "closed"})]))

    def test_nothing_is_sent_when_nothing_changed_or_nobody_may(self):
        self.assertEqual(self.keep("old"), (None, []))
        self.assertEqual(self.keep(None, there=self.OPEN[:1]), (None, []))
        for text, there in (("new", self.OPEN), (None, self.OPEN), ("new", [])):
            self.assertEqual(self.keep(text, there=there, dry=True), (None, []))


class Words(unittest.TestCase):
    def test_a_quotation_cannot_be_ended_or_hidden_in(self):
        self.assertEqual(shared.quoted("a `b`\r\n::error::c\u202ed\u200b"), "`a b ::error::c d`")
        self.assertEqual(shared.quoted("x" * 301), f"`{'x' * 300} …`")
        self.assertEqual(shared.quoted("x" * 300), f"`{'x' * 300}`")
        # The old form of a command, which counts in the middle of a line too.
        self.assertEqual(shared.quoted("a ##[error]b"), "`a ## [error]b`")

    def test_what_differs_is_named_by_its_place(self):
        before = {"a": {"b": [1, {"c": "x"}]}, "gone": 5, "same": [2]}
        now = {"a": {"b": [1, {"c": "y"}]}, "new": True, "same": [2]}
        self.assertEqual(list(shared.unlike(before, now)), [
            'a.b[1].c: "x" stored, "y" now', "gone: 5 stored, null now", "new: null stored, true now",
        ])
        self.assertEqual(list(shared.unlike(before, now, skip={"a.b[1].c", "gone", "new"})), [])
        self.assertEqual(list(shared.unlike([1, 2], [1], at="x")), ["x: 2 stored, 1 now"])

    def test_nothing_and_an_empty_value_are_the_same(self):
        for empty in shared.EMPTY:
            self.assertEqual(list(shared.unlike({"a": empty}, {})), [])
        for value in ("1", 1, True, [0], {"b": 1}):
            self.assertEqual(len(list(shared.unlike({"a": value}, {}))), 1, value)
            self.assertEqual(len(list(shared.unlike({"a": None}, {"a": value}))), 1, value)


if __name__ == "__main__":
    unittest.main()
