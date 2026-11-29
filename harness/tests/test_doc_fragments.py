"""scripts/doc-fragments.sh: end-user text written once in packaging/shared/ and copied into README.md and each INSTALL.txt."""

import os
import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SCRIPT = os.path.join(ROOT, "scripts", "doc-fragments.sh")
SHARED = pathlib.Path(ROOT, "packaging", "shared")
PLATFORMS = ("linux", "windows", "macos")


@unittest.skipIf(os.name == "nt", "runs the bash script directly")
class DocFragmentsTest(unittest.TestCase):
    def render(self, text):
        with tempfile.TemporaryDirectory() as d:
            src, dest = os.path.join(d, "in.txt"), os.path.join(d, "out.txt")
            pathlib.Path(src).write_text(text)
            r = subprocess.run([SCRIPT, "install-txt", src, dest], capture_output=True, text=True)
            return r, pathlib.Path(dest).read_text() if r.returncode == 0 else ""

    def test_readme_matches_the_fragments(self):
        r = subprocess.run([SCRIPT, "check"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_readme_carries_every_fragment(self):
        readme = pathlib.Path(ROOT, "README.md").read_text()
        for f in SHARED.glob("*.md"):
            self.assertIn(f"<!-- {f.stem}:start -->", readme)

    def test_every_install_txt_marker_renders_wrapped_under_its_indent(self):
        for p in PLATFORMS:
            r, out = self.render(pathlib.Path(ROOT, "packaging", p, "INSTALL.txt").read_text())
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertNotRegex(out, r"@[a-z0-9-]+@")
            self.assertIn("Timeline", out)
            self.assertTrue(all(len(line) <= 78 for line in out.splitlines()), p)

    def test_a_step_wraps_with_a_hanging_indent(self):
        _, out = self.render("Set up\n  @set-up-resolve@\n")
        lines = out.splitlines()
        self.assertTrue(lines[1].startswith("  1. "))
        self.assertTrue(lines[2].startswith("     ") and not lines[2].startswith("      "))

    def test_an_unknown_fragment_fails(self):
        r, _ = self.render("  @no-such-fragment@\n")
        self.assertNotEqual(r.returncode, 0)


if __name__ == "__main__":
    unittest.main()
