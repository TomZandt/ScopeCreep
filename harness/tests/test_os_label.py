"""The OS-label workflow's parsing (#276): `scripts/os_label.py` reads the Diagnostics table's OS row from a
problem report's body. A missing or edited row gives no label and no failure."""
import os
import subprocess
import sys
import unittest

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "scripts"))
import os_label  # noqa: E402

SCRIPT = os.path.join(ROOT, "scripts", "os_label.py")


def report(os_row="| OS | Linux |"):
    return (
        "## Diagnostics\n\n| Item | Value |\n|---|---|\n| App version | 1.2.3 |\n"
        f"{os_row}\n| OS version | Arch Linux |\n| CPU | AMD |\n\n## What happened\n\nIt froze.\n"
    )


class OsLabelTest(unittest.TestCase):
    def test_each_os_gives_its_label(self):
        for name, label in [("Linux", "os:linux"), ("macOS", "os:macos"), ("Windows", "os:windows")]:
            self.assertEqual(os_label.os_label(report(f"| OS | {name} |")), label)

    def test_the_os_version_row_is_not_the_os_row(self):
        body = "| Item | Value |\n|---|---|\n| OS version | Windows 11 |\n"
        self.assertIsNone(os_label.os_label(body))

    def test_a_missing_row_gives_no_label(self):
        self.assertIsNone(os_label.os_label(report("")))
        self.assertIsNone(os_label.os_label(""))
        self.assertIsNone(os_label.os_label(None))
        self.assertIsNone(os_label.os_label("The app froze and I deleted the table."))

    def test_an_edited_row_gives_no_label(self):
        for row in ["| OS | |", "| OS | Amiga |", "| OS | Linux or Windows |", "| OS |", "OS: Linux"]:
            self.assertIsNone(os_label.os_label(report(row)), row)

    def test_spacing_case_and_crlf_are_forgiven(self):
        self.assertEqual(os_label.os_label(report("|OS|  windows  |")), "os:windows")
        self.assertEqual(os_label.os_label(report("| os | MACOS |").replace("\n", "\r\n")), "os:macos")

    def test_the_script_prints_the_label_or_nothing_and_always_exits_0(self):
        for body, want in [(report("| OS | macOS |"), "os:macos\n"), ("no table here", "")]:
            done = subprocess.run([sys.executable, SCRIPT], input=body, capture_output=True, text=True)
            self.assertEqual(done.returncode, 0)
            self.assertEqual(done.stdout, want)

    def test_the_workflow_runs_the_script_on_opened_issues_and_adds_only_the_label(self):
        with open(os.path.join(ROOT, ".github", "workflows", "os-label.yml"), encoding="utf-8") as f:
            text = f.read()
        self.assertIn("opened", text)
        self.assertIn("scripts/os_label.py", text)
        self.assertIn("issues: write", text)


if __name__ == "__main__":
    unittest.main()
