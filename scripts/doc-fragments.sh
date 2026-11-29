#!/usr/bin/env bash
# End-user text that appears in more than one place is written once, in packaging/shared/<name>.md, and copied
# from there (single source of truth):
#   scripts/doc-fragments.sh sync                    rewrite README.md between <!-- <name>:start --> and <!-- <name>:end -->
#   scripts/doc-fragments.sh check                   exit 1 when README.md differs from the fragments (check-done.sh)
#   scripts/doc-fragments.sh install-txt SRC DEST    copy an INSTALL.txt, replacing each line "<indent>@<name>@" by
#                                                    the fragment, wrapped at 78 columns under that indent
# Fragments are Markdown kept to plain lines, "- " bullets and "1. " steps, so they read the same as plain text.
# POSIX awk only: the packaging scripts run this on Linux, macOS (BSD awk) and Windows (Git Bash).
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
shared=$root/packaging/shared

readme() {
  awk -v dir="$shared" '
    /^<!-- [a-z0-9-]+:start -->$/ {
      print
      name = $0; sub(/^<!-- /, "", name); sub(/:start -->$/, "", name)
      f = dir "/" name ".md"
      if ((getline l < f) <= 0) { print "doc-fragments: no fragment " f > "/dev/stderr"; bad = 1; exit 1 }
      print l
      while ((getline l < f) > 0) print l
      close(f); skip = 1; next
    }
    skip && /^<!-- [a-z0-9-]+:end -->$/ { skip = 0 }
    !skip { print }
    END { if (skip && !bad) { print "doc-fragments: a start marker has no end marker" > "/dev/stderr"; exit 1 } }
  ' "$root/README.md"
}

case "${1:-}" in
  sync)
    tmp=$(mktemp)
    readme > "$tmp" && cat "$tmp" > "$root/README.md"
    rm -f "$tmp"
    ;;
  check)
    tmp=$(mktemp)
    trap 'rm -f "$tmp"' EXIT
    readme > "$tmp"
    cmp -s "$tmp" "$root/README.md" || { echo "README.md differs from packaging/shared/ (run scripts/doc-fragments.sh sync)" >&2; exit 1; }
    ;;
  install-txt)
    [[ $# -eq 3 ]] || { echo "usage: $0 install-txt SRC DEST" >&2; exit 2; }
    awk -v dir="$shared" -v width=78 '
      function spaces(n,   s) { s = ""; while (n-- > 0) s = s " "; return s }
      function emit(line, indent,   prefix, hang, n, words, i, out) {
        if (line == "") { print ""; return }
        prefix = ""
        if (match(line, /^(- |[0-9]+\. )/)) { prefix = substr(line, 1, RLENGTH); line = substr(line, RLENGTH + 1) }
        hang = indent spaces(length(prefix))
        n = split(line, words, " ")
        out = indent prefix words[1]
        for (i = 2; i <= n; i++) {
          if (length(out) + 1 + length(words[i]) > width) { print out; out = hang words[i] }
          else out = out " " words[i]
        }
        print out
      }
      /^ *@[a-z0-9-]+@$/ {
        indent = $0; sub(/@.*/, "", indent)
        name = $0; gsub(/[ @]/, "", name)
        f = dir "/" name ".md"
        if ((getline l < f) <= 0) { print "doc-fragments: no fragment " f > "/dev/stderr"; exit 1 }
        emit(l, indent)
        while ((getline l < f) > 0) emit(l, indent)
        close(f); next
      }
      { print }
    ' "$2" > "$3"
    ;;
  *) echo "usage: $0 sync | check | install-txt SRC DEST" >&2; exit 2 ;;
esac
