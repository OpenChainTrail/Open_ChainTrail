#!/usr/bin/env python3
"""Tests of tools/third_party_notices.py on a small cargo metadata and npm lockfile written by
the test. Run: python3 -B tools/test_third_party_notices.py"""

import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import third_party_notices as tpn  # noqa: E402

MIT = ("Permission is hereby granted, free of charge, to any person obtaining a copy of this "
       "software, to deal in the Software without restriction.")


def node(pid, *deps):
    return {"id": pid, "deps": [{"pkg": d, "dep_kinds": [{"kind": k}]} for d, k in deps]}


class Notices(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.saved = (sys.stdin, sys.argv)

        def package(name, licence, text=None, source="registry+https://github.com/rust-lang/crates.io-index"):
            d = os.path.join(self.dir, name)
            os.makedirs(d)
            if text:
                with open(os.path.join(d, "LICENSE-MIT"), "w", encoding="utf-8") as f:
                    f.write(text)
            return {"id": name, "name": name, "version": "1.0.0", "license": licence, "source": source,
                    "manifest_path": os.path.join(d, "Cargo.toml"), "authors": ["A. Author <a@example.org>"]}

        self.meta = {
            "packages": [
                package("app", "Apache-2.0", source=None),  # our own crate
                package("shipped", "MIT", MIT),
                package("bare", "MIT OR Apache-2.0"),  # ships no licence file
                package("built", "MIT", MIT),  # a build dependency: shipped in the binary's making
                package("devonly", "MIT", MIT),  # a dev-dependency: never shipped
            ],
            "resolve": {"root": "app", "nodes": [
                node("app", ("shipped", "normal"), ("bare", "normal"), ("built", "build"), ("devonly", "dev")),
                node("shipped"), node("bare"), node("built"), node("devonly"),
            ]},
            "workspace_members": ["app"],
        }
        self.ui = os.path.join(self.dir, "ui")
        os.makedirs(os.path.join(self.ui, "node_modules", "lib"))
        with open(os.path.join(self.ui, "node_modules", "lib", "LICENSE"), "w", encoding="utf-8") as f:
            f.write(MIT)
        with open(os.path.join(self.ui, "package-lock.json"), "w", encoding="utf-8") as f:
            json.dump({"packages": {
                "": {"name": "ui"},
                "node_modules/lib": {"version": "2.0.0", "license": "MIT"},
                "node_modules/tool": {"version": "3.0.0", "license": "MIT", "dev": True},
            }}, f)

    def tearDown(self):
        sys.stdin, sys.argv = self.saved
        shutil.rmtree(self.dir)

    def run_main(self, meta):
        sys.stdin = io.StringIO(json.dumps(meta))
        sys.argv = ["third_party_notices.py", "--npm", self.ui]
        out, err = io.StringIO(), io.StringIO()
        code = 0
        with redirect_stdout(out), redirect_stderr(err):
            try:
                tpn.main()
            except SystemExit as e:
                code = e.code
        return code, out.getvalue(), err.getvalue()

    def test_only_shipped_third_party_crates_are_listed(self):
        names = sorted(p["name"] for p in tpn.rust_packages(self.meta))
        self.assertEqual(names, ["bare", "built", "shipped"])

    def test_only_non_dev_npm_entries_are_listed(self):
        self.assertEqual([(p["name"], p["version"]) for p in tpn.npm_packages(self.ui)], [("lib", "2.0.0")])

    def test_a_text_is_printed_once_and_a_bare_package_points_to_the_standard_text(self):
        code, out, _ = self.run_main(self.meta)
        self.assertEqual(code, 0)
        self.assertEqual(out.count(MIT), 1)  # shipped by three packages, printed once
        self.assertIn("none in the package: used under MIT, copyright A. Author; standard text", out)
        self.assertIn("| Rust crate: shipped | 1.0.0 | MIT |", out)
        self.assertIn("| npm package: lib | 2.0.0 | MIT |", out)
        self.assertNotIn("devonly", out)
        self.assertIn("## Address label data", out)  # the packs of data/labels

    def test_a_package_without_its_source_fails_the_run(self):
        shutil.rmtree(os.path.join(self.dir, "shipped"))
        code, _, err = self.run_main(self.meta)
        self.assertEqual(code, 1)
        self.assertIn("shipped 1.0.0", err)

    def test_mpl_components_are_called_out_with_their_source(self):
        self.meta["packages"][1]["license"] = "MPL-2.0"
        _, out, _ = self.run_main(self.meta)
        self.assertIn("## Mozilla Public License 2.0 components", out)
        self.assertIn("- shipped 1.0.0: https://crates.io/crates/shipped/1.0.0", out)


if __name__ == "__main__":
    unittest.main()
