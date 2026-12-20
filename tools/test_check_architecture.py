#!/usr/bin/env python3
"""Tests of tools/check_architecture.py, run on a small copy of the repository's layout written
by the test (the script reads the tree above its own folder). Run:
python3 -B tools/test_check_architecture.py"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))

BOARD = """export const STANDARD_VIEWS: readonly BoardView[] = ["story", "graph", "route"];
export const STANDARD_MORE_VIEWS: readonly BoardView[] = ["river", "space"];
export const ADVANCED_VIEWS: readonly BoardView[] = ["graph", "timeline"];
"""


class CheckArchitecture(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.root, "tools"))
        shutil.copy(os.path.join(HERE, "check_architecture.py"), os.path.join(self.root, "tools"))
        for crate in ("ct-core", "ct-trace"):
            os.makedirs(os.path.join(self.root, "crates", crate))
            self.write(f"crates/{crate}/Cargo.toml", "")
        os.makedirs(os.path.join(self.root, "crates", "not-a-crate"))
        self.write("app/ui/src/lib/boardView.ts", BOARD)
        tabs = "<!-- tabs:standard -->Story, Graph and Route<!-- /tabs -->"
        self.write("docs/ARCHITECTURE.md", "**`ct-core`** **`ct-trace`** **`app/src-tauri`** **`app/ui`** " + tabs)
        self.write("CLAUDE.md", "the Standard level shows " + tabs + ".")

    def tearDown(self):
        shutil.rmtree(self.root)

    def write(self, rel, text):
        path = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)

    def read(self, rel):
        with open(os.path.join(self.root, rel), encoding="utf-8") as f:
            return f.read()

    def check(self, *args):
        return subprocess.run([sys.executable, "-B", os.path.join(self.root, "tools", "check_architecture.py"), *args],
                              capture_output=True, text=True)

    def test_docs_that_match_pass(self):
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("describes all 4 parts", r.stdout)

    def test_a_crate_without_its_paragraph_fails(self):
        os.makedirs(os.path.join(self.root, "crates", "ct-new"))
        self.write("crates/ct-new/Cargo.toml", "")
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("no paragraph for: ct-new", r.stdout)

    def test_changed_tabs_fail_until_written(self):
        self.write("app/ui/src/lib/boardView.ts", BOARD.replace('"story", "graph"', '"story", "river", "graph"'))
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("CLAUDE.md: the tabs it lists differ", r.stdout)
        self.assertEqual(self.check("--write").returncode, 0)
        self.assertIn("<!-- tabs:standard -->Story, River, Graph and Route<!-- /tabs -->", self.read("CLAUDE.md"))
        self.assertEqual(self.check().returncode, 0)

    def test_a_doc_without_the_standard_list_fails(self):
        self.write("CLAUDE.md", "no list here")
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("CLAUDE.md: no <!-- tabs:standard -->", r.stdout)

    def test_an_advanced_list_is_written_from_its_own_views(self):
        self.write("CLAUDE.md", "<!-- tabs:standard -->x<!-- /tabs --> and <!-- tabs:advanced -->y<!-- /tabs -->")
        self.assertEqual(self.check("--write").returncode, 0)
        self.assertIn("<!-- tabs:advanced -->Graph and Timeline<!-- /tabs -->", self.read("CLAUDE.md"))

    def test_the_more_views_list_is_written_from_its_own_views(self):
        self.write("CLAUDE.md", "<!-- tabs:standard -->x<!-- /tabs --> and <!-- tabs:standard-more -->y<!-- /tabs -->")
        self.assertEqual(self.check().returncode, 1)
        self.assertEqual(self.check("--write").returncode, 0)
        self.assertIn("<!-- tabs:standard-more -->River and 3D<!-- /tabs -->", self.read("CLAUDE.md"))
        self.assertEqual(self.check().returncode, 0)


if __name__ == "__main__":
    unittest.main()
