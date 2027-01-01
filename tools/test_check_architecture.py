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
        self.write("app/ui/CLAUDE.md", "the Standard level shows " + tabs + ".")
        self.write("README.md", "# Front page\n")
        self.write("docs/ROADMAP.md", "# Roadmap\n\n## Open (now)\n\n## Open (now)\n")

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
        self.assertIn("<!-- tabs:standard -->Story, River, Graph and Route<!-- /tabs -->", self.read("app/ui/CLAUDE.md"))
        self.assertEqual(self.check().returncode, 0)

    def test_a_doc_without_the_standard_list_fails(self):
        self.write("app/ui/CLAUDE.md", "no list here")
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("CLAUDE.md: no <!-- tabs:standard -->", r.stdout)

    def test_an_advanced_list_is_written_from_its_own_views(self):
        self.write("app/ui/CLAUDE.md", "<!-- tabs:standard -->x<!-- /tabs --> and <!-- tabs:advanced -->y<!-- /tabs -->")
        self.assertEqual(self.check("--write").returncode, 0)
        self.assertIn("<!-- tabs:advanced -->Graph and Timeline<!-- /tabs -->", self.read("app/ui/CLAUDE.md"))

    def test_the_more_views_list_is_written_from_its_own_views(self):
        self.write("app/ui/CLAUDE.md", "<!-- tabs:standard -->x<!-- /tabs --> and <!-- tabs:standard-more -->y<!-- /tabs -->")
        self.assertEqual(self.check().returncode, 1)
        self.assertEqual(self.check("--write").returncode, 0)
        self.assertIn("<!-- tabs:standard-more -->River and 3D<!-- /tabs -->", self.read("app/ui/CLAUDE.md"))
        self.assertEqual(self.check().returncode, 0)

    def test_no_more_views_at_all_is_no_crash(self):
        self.write("app/ui/src/lib/boardView.ts", BOARD.replace('["river", "space"]', "[]"))
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_links_that_lead_somewhere_pass(self):
        self.write("README.md", "[a](docs/ROADMAP.md#open-now) [b](docs/ROADMAP.md#open-now-1) [c](../../releases) "
                   "[d](https://example.org/x.md) [e](docs) `[f](none.md)`\n```\n[g](none.md)\n```\n")
        r = self.check()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_a_link_to_a_missing_file_or_heading_fails(self):
        self.write("docs/tracing/PART.md", "[a](../ROADMAP.md#closed)\n[b](../GONE.md)\n[c](#nowhere)\n[d](../../../x.md)\n")
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("docs/tracing/PART.md: broken link ../ROADMAP.md#closed (no such heading)", r.stdout)
        self.assertIn("broken link ../GONE.md (no such file)", r.stdout)
        self.assertIn("broken link #nowhere (no such heading)", r.stdout)
        self.assertIn("broken link ../../../x.md (outside the repository)", r.stdout)

    def test_a_code_map_that_names_a_missing_file_fails(self):
        self.write("crates/CLAUDE.md", "`lib/boardView.ts` and `src/gone.rs`\n```sh\ncargo run `x/also_gone.rs`\n```\n")
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("crates/CLAUDE.md names src/gone.rs, which is not there", r.stdout)
        self.assertNotIn("boardView.ts, which", r.stdout)
        self.assertNotIn("also_gone", r.stdout)

    def test_a_front_page_past_its_limit_fails(self):
        self.write("README.md", "line\n" * 151)
        r = self.check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("README.md has 151 lines, at most 150", r.stdout)


if __name__ == "__main__":
    unittest.main()
