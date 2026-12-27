"""Tests of tools/open_installer.py: python3 -B tools/test_open_installer.py"""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import open_installer as o  # noqa: E402

# A stand-in for the app: writes what it is told into the check's folder and ends.
FAKE = """
import pathlib, sys, time
folder = pathlib.Path(sys.argv[sys.argv.index("--open-check") + 1])
assert (folder / "trace.json").exists()
{body}
"""


class Opening(unittest.TestCase):
    def opened(self, body, limit=20):
        with tempfile.TemporaryDirectory() as d:
            fake = Path(d) / "fake.py"
            fake.write_text(FAKE.format(body=body), encoding="utf-8")
            return o.open_app([sys.executable, fake], Path(d) / "check", limit, take=lambda _: None)

    def steps(self, steps):
        return f"(folder / 'steps.txt').write_text({chr(10).join(steps)!r})\n"

    def test_it_passes_only_with_every_step_and_the_word(self):
        passed = "(folder / 'result.txt').write_text('passed\\n')\n"
        self.assertIsNone(self.opened(self.steps(o.STEPS) + passed))
        self.assertIn("its graph", self.opened(self.steps([s for s in o.STEPS if s != "its graph"]) + passed))
        self.assertIn("code 3", self.opened(self.steps(o.STEPS) + passed + "sys.exit(3)"))

    def test_a_failure_is_said_as_the_app_says_it(self):
        self.assertEqual(self.opened("(folder / 'result.txt').write_text('failed: no window\\n')\nsys.exit(1)"), "no window")

    def test_an_app_that_ends_at_once_or_never_did_not_open(self):
        self.assertIn("without a result", self.opened("pass"))
        self.assertIn("did not end", self.opened("time.sleep(30)", limit=1))

    def test_a_missing_kind_of_installer_is_a_failure(self):
        with tempfile.TemporaryDirectory() as d:
            self.assertEqual(o.main(d, Path(d) / "out"), 1)

    def test_the_program_of_a_package_is_found(self):
        listed = "drwxr-xr-x 0/0 0 2026-12-27 01:00 {0}usr/bin/\n-rwxr-xr-x 0/0 9 2026-12-27 01:00 {0}usr/bin/chaintrail-app\n-rw-r--r-- 0/0 9 2026-12-27 01:00 {0}usr/lib/x.bin\n"
        for begins in ("", "./"):
            self.assertEqual(o.programs_in(listed.format(begins)), {Path("/usr/bin/chaintrail-app")})

    def test_the_steps_are_the_ones_the_app_says(self):
        src = o.ROOT / "app" / "src-tauri" / "src"
        said = (src / "open_check.rs").read_text(encoding="utf-8") + (src / "open_check.js").read_text(encoding="utf-8")
        for step in o.STEPS:
            self.assertIn(step.replace("(html)", "(${ending})").replace("(pdf)", "(${ending})"), said)


if __name__ == "__main__":
    unittest.main()
