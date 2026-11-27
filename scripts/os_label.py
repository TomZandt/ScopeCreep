#!/usr/bin/env python3
"""The os:* label for a ScopeCreep problem report (#276, spec #264): reads the Diagnostics table's OS row from an
issue body (stdin, or a file given as the argument) and prints `os:linux`, `os:macos` or `os:windows`. It prints
nothing, and exits 0, when the row is missing, edited past recognition or names another OS: no label, no failure.
The row's layout is the Report seam's (app/src/report.rs): `| OS | Linux |`."""
import re
import sys

LABELS = {"linux": "os:linux", "macos": "os:macos", "windows": "os:windows"}
ROW = re.compile(r"^\s*\|\s*OS\s*\|\s*([^|]*?)\s*\|", re.IGNORECASE | re.MULTILINE)


def os_label(body):
    """The label for `body`, or None."""
    for match in ROW.finditer(body or ""):
        label = LABELS.get(match.group(1).strip().lower())
        if label:
            return label
    return None


def main(argv):
    body = open(argv[1], encoding="utf-8", errors="replace").read() if len(argv) > 1 else sys.stdin.read()
    label = os_label(body)
    if label:
        print(label)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
