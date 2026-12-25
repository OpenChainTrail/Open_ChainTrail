#!/usr/bin/env python3
"""Offline checks of tools/post_reply.py: python3 -B tools/test_post_reply.py"""

import contextlib
import datetime
import io
import os
import unittest
from unittest import mock

import post_reply
from read_posts import digest, seen
from test_read_posts import issue, post

REPO = "OpenChainTrail/Open_ChainTrail"
NOW = datetime.datetime(2026, 12, 24, 12, tzinfo=datetime.timezone.utc)
BOT = "github-actions[bot]"


class Words(unittest.TestCase):
    def test_ordinary_answers_pass(self):
        for text in (
            "Thank you! That address, `0x52908400098527886E0F7030069857D2E4169EE7`, sent 1.25 ETH on 2026-03-02.",
            "The payment f4184fc596403b9d638783cf57adfe4c75c605f6356fbc91338530e9831e9e16 went to #12's address.",
            f"See [the label rules](https://github.com/{REPO}/blob/main/docs/LABEL_CORRECTIONS.md#4-what-happens).",
            "It is on https://mempool.space/tx/f4184fc5, and on [Tronscan](https://tronscan.org/#/address/T9y).",
            "This is fixed in version 0.1.2. The app looks for new labels once a week.",
            "Never give anybody your seed phrase or a private key. We don't ask for a password.",
            "Fees of 3 < 4 sat/vB are normal.\n\n- one\n- two\n\n```\nchaintrail btc trace\n```",
        ):
            self.assertEqual(post_reply.wrong_with(text, REPO), [], text)

    def test_what_an_answer_never_holds(self):
        for text, what in (
            ("", "0 characters"), ("x" * 3001, "3001 characters"), ("Hi @ann", "an @"), ("a@b.org", "an @"),
            ("a\u200bb", "shows nothing"), ("a\u202eb", "shows nothing"), ("<b>x</b>", "HTML"), ("<!-- x -->", "HTML"),
            ("![x](https://etherscan.io/a.png)", "a picture"), ("[a]: https://etherscan.io/", "definition"),
            ("[a][b]", "by reference"), ("&#64;ann", "entity"), ("&commat;ann", "entity"),
            ("see other/project#4", "another project"), ("+1 (416) 555-0100", "phone"),
            ("ghp_abcdefghijk", "a key"), ("0123456789abcdef0123456789abcdef", "a key"),
            ("01234567-89ab-cdef-0123-456789abcdef", "a key"), ("Write us on Telegram", "outside this page"),
            ("Please send your seed phrase", "secret"), ("Enter the private key there.", "secret"),
            ("It will be out next week.", "promises"), ("We'll fix it by Friday", "promises"),
            ("The new version is going to be there in 3 days", "promises"), ("It is planned to come in March", "promises"),
        ):
            wrong = post_reply.wrong_with(text, REPO)
            self.assertTrue(any(what in one for one in wrong), (text, wrong))

    def test_links_lead_only_where_the_app_leads(self):
        for link in ("https://example.org/", "http://etherscan.io/", "https://etherscan.io.evil.org/",
                     "https://etherscan.io@evil.org/", "https://github.com/other/project",
                     f"https://github.com/{REPO}/../../evil", f"https://github.com/{REPO}-x/", "//evil.org",
                     "javascript:x", "www.evil.org", "ftp://etherscan.io/"):
            # `//` is a link only where one is written.
            for text in ([] if link.startswith("//") else [link]) + [f"[here]({link})"]:
                self.assertTrue(any("links to" in one for one in post_reply.wrong_with(text, REPO)), text)


class Sending(unittest.TestCase):
    def run_it(self, action="reply", found=None, comments=(), today=(), **given):
        """(what it said, what it changed)."""
        self.done = []
        found = issue(locked=False) if found is None else found
        thread = [found, *comments]
        env = {"GITHUB_REPOSITORY": REPO, "ACTION": action, "NUMBER": "7", "SEEN": seen(thread) if found else "", "TEXT": "Thank you."}

        def gh(*words, body=None):
            self.done.append((words[1], words[2].removeprefix(f"repos/{REPO}/"), body))
            return {"html_url": "https://example.org/1"}

        def every(path):
            if "issues/comments?since=" in path:
                self.assertIn("since=2026-12-23T12:00:00Z", path)
                return list(today)
            return list(comments)

        now = mock.Mock(wraps=datetime.datetime, **{"now.return_value": NOW})
        out = io.StringIO()
        with (mock.patch.object(post_reply, "gh", gh), mock.patch.object(post_reply, "every", every),
              mock.patch("read_posts.every", every), mock.patch.object(post_reply.datetime, "datetime", now),
              mock.patch.object(post_reply, "gh_or_none", return_value=found or None),
              mock.patch.dict(os.environ, env | given, clear=True), contextlib.redirect_stdout(out)):
            code = post_reply.main()
        self.assertEqual(code, 1 if "Nothing was done" in out.getvalue() else 0)
        return out.getvalue().strip()

    def refused(self, why, **given):
        self.assertRegex(self.run_it(**given), f"^::error::Nothing was done: .*{why}")
        self.assertEqual(self.done, [])

    def test_an_answer_goes_out_signed_as_an_ais(self):
        self.assertEqual(self.run_it(), "Answered: https://example.org/1")
        self.assertEqual(self.done, [("POST", "issues/7/comments", {"body": f"Thank you.\n\n{post_reply.FOOTER}"})])

    def test_labels_and_closing(self):
        self.run_it(LABELS="question, bug", CLOSE="not_planned")
        self.assertEqual(self.done[1:], [
            ("POST", "issues/7/labels", {"labels": ["question", "bug"]}),
            ("PATCH", "issues/7", {"state": "closed", "state_reason": "not_planned"})])
        self.refused("labels are not for answers: `agents`", LABELS="agents,bug")
        self.refused("neither completed nor not_planned", CLOSE="yes")

    def test_what_is_refused(self):
        self.refused("NUMBER is not a number", NUMBER="7/../8")
        self.refused("there is no issue 7", found=False, SEEN="x")
        self.refused("there is no issue 7", found=issue(pull_request={}, locked=False))
        self.refused("locked", found=issue(locked=True))
        self.refused("may not go out: it holds an @", TEXT="@ann")
        self.refused("ACTION is neither", action="")

    def test_a_thread_that_changed_gets_no_answer(self):
        self.refused("read it again", SEEN=seen([issue(body="Before the edit")]))

    def test_never_two_answers_in_a_row(self):
        self.refused("own already", comments=[post(1, BOT, "An answer")])
        self.refused("own already", comments=[post(1, "OpenChainTrail", "I do this one")])
        self.assertIn("Answered", self.run_it(comments=[post(1, BOT, "An answer"), post(2, "ann", "And this?",
                                                                                      created="2026-12-24T11:00:00Z")]))
        self.assertIn("Answered", self.run_it(found=issue(who="OpenChainTrail", locked=False)))

    def test_only_so_many_a_day(self):
        one = post(1, BOT, f"x\n\n{post_reply.FOOTER}")
        others = [post(1, BOT, "a notice"), post(1, "ann", post_reply.FOOTER), one | {"created_at": "2026-12-20T00:00:00Z"}]
        self.refused("20 answers went out", today=[one] * 20)
        self.assertIn("Answered", self.run_it(today=[one] * 19 + others * 5))

    def scam(self, **more):
        return post(9, "eve", "I can get your coins back, `write` me", issue_url="https://x/issues/7") | more

    def test_a_scam_comment_goes_and_leaves_a_trace(self):
        said = self.run_it("delete", found=self.scam(), COMMENT="9", SEEN=digest(self.scam()["body"]))
        self.assertEqual(self.done, [("DELETE", "issues/comments/9", None)])
        self.assertIn("Deleted from issue 7: a comment by `eve` of 2026-12-24T10:00:00Z. It began: `I can get", said)

    def test_what_is_never_deleted(self):
        good = {"action": "delete", "COMMENT": "9", "SEEN": digest(self.scam()["body"])}
        for more in ({"author_association": "COLLABORATOR"}, {"user": {"login": "OpenChainTrail"}}, {"user": {"login": BOT}}):
            self.refused("from outside", found=self.scam(**more), **good)
        self.refused("not the one that was read", found=self.scam(body="Edited"), **good)
        self.refused("there is no comment 9", found=False, **good)
        self.refused("COMMENT is not a number", **good | {"COMMENT": ""})


if __name__ == "__main__":
    unittest.main()
