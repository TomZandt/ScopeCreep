"""The third-party notices every Installer carries (ADR 0062): the one licence policy and the generating script.

`scripts/third-party-notices.sh` joins THIRD-PARTY.md (hand-written) and the crate notices cargo-about generates
from Cargo.lock with deny.toml's allow list. The package scripts' handling of the file is tested beside each
package script; the script itself runs here only where cargo-about is installed.
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

if sys.platform == "win32":
    raise unittest.SkipTest("the script is bash, run directly on Linux and macOS")

try:
    import tomllib
except ImportError:  # Python before 3.11
    tomllib = None

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SCRIPT = os.path.join(ROOT, "scripts", "third-party-notices.sh")
DENY = os.path.join(ROOT, "deny.toml")
ABOUT = os.path.join(ROOT, "packaging", "notices", "about.toml")
WORKFLOW = os.path.join(ROOT, ".github", "workflows", "release.yml")


def run(cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


class OnePolicyTest(unittest.TestCase):
    @unittest.skipIf(tomllib is None, "reading deny.toml needs tomllib (Python 3.11)")
    def test_the_script_reads_deny_tomls_allow_list_whole_and_in_order(self):
        with open(DENY, "rb") as f:
            allow = tomllib.load(f)["licenses"]["allow"]
        r = run([SCRIPT, "--allowed"])
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout.split(), allow)

    def test_cargo_abouts_config_has_no_list_of_its_own(self):
        self.assertIsNone(re.search(r"^\s*accepted\s*=", pathlib.Path(ABOUT).read_text(), re.M))

    def test_only_permissive_licences_are_allowed(self):
        allowed = run([SCRIPT, "--allowed"]).stdout.split()
        self.assertIn("MIT", allowed)
        for licence in allowed:
            self.assertNotRegex(licence, r"GPL")


class WorkflowTest(unittest.TestCase):
    def setUp(self):
        self.wf = pathlib.Path(WORKFLOW).read_text()

    def test_every_installer_is_made_with_the_notices_and_cannot_be_made_without(self):
        self.assertIn("SCOPECREEP_REQUIRE_NOTICES: '1'", self.wf)
        self.assertIn("scripts/third-party-notices.sh target/THIRD-PARTY-NOTICES.txt", self.wf)
        for platform in ("linux", "windows", "macos"):
            call = re.search(rf"scripts/package-{platform}\.sh [^\n]*\\\n([^\n]*)", self.wf)
            self.assertIsNotNone(call, platform)
            self.assertTrue(call.group(1).rstrip().endswith("dist target/THIRD-PARTY-NOTICES.txt"), platform)

    def test_cargo_about_is_pinned(self):
        self.assertRegex(self.wf, r"tool: cargo-about@\d+\.\d+\.\d+")


class ScriptTest(unittest.TestCase):
    def test_wrong_arguments_say_how_to_use_it(self):
        self.assertEqual(run([SCRIPT]).returncode, 2)

    @unittest.skipUnless(shutil.which("cargo-about"), "cargo-about is not installed (cargo install --locked cargo-about --features cli)")
    def test_writes_the_hand_written_notices_then_the_crates_with_their_licences(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, "THIRD-PARTY-NOTICES.txt")
            r = run([SCRIPT, out, "x86_64-unknown-linux-gnu"])
            self.assertEqual(r.returncode, 0, r.stderr)
            text = pathlib.Path(out).read_text()
        self.assertTrue(text.startswith(pathlib.Path(ROOT, "THIRD-PARTY.md").read_text()))
        crates = text[text.index("\n## Rust crates\n"):]
        self.assertRegex(crates, r"\n  wgpu \d")
        self.assertRegex(crates, r"\n  winit \d")
        self.assertIn("Permission is hereby granted", crates)
        self.assertNotIn("&quot;", crates)
        # Only the crates of the target asked for: no Windows or macOS-only crate in Linux's notices.
        self.assertNotRegex(crates, r"\n  (windows-sys|muda) \d")


class LicenceToolVersionsTest(unittest.TestCase):
    def test_setup_installs_the_cargo_about_ci_uses(self):
        root = pathlib.Path(__file__).resolve().parents[2]
        ci = re.search(r"tool: cargo-about@([0-9.]+)", (root / ".github/workflows/release.yml").read_text()).group(1)
        local = re.search(r"want cargo-about ([0-9.]+)", (root / "scripts/install-licence-tools.sh").read_text()).group(1)
        self.assertEqual(ci, local)
