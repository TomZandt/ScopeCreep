#!/usr/bin/env bash
# Asks Claude Code, on this machine and under your own Claude login (no API key, nothing runs in CI), which docs
# the change since BASE leaves untrue. It only reads and reports; fixing is up to you. Advisory: an LLM can miss
# things or flag too much, so read its list.
#   scripts/check-docs-drift.sh [BASE]    BASE defaults to origin/main; exits 1 when it lists stale docs
# Skips (exit 0) without the `claude` command, so the repo's other scripts never depend on it.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${1:-origin/main}
command -v claude >/dev/null || { echo "check-docs-drift: Claude Code (claude) is not installed; skipped" >&2; exit 0; }
range="$(git merge-base "$base" HEAD)..HEAD"
[ -n "$(git diff --name-only "$range")" ] || { echo "No changes since $base."; exit 0; }

prompt="You check this repository's documentation against a change. Run \`git diff $range\` and \`git log $range\` to see it.
List every statement this change makes untrue in: README.md, packaging/shared/*.md, packaging/*/INSTALL.txt,
CONTRIBUTING.md, CLAUDE.md, CODING_STANDARDS.md, GLOSSARY.md, feed/PROTOCOL.md, docs/adr/*.md (an ADR the change
overrides needs a superseding note), docs/research/panel-controls.md and the [Unreleased] section of CHANGELOG.md.
Also list a user-visible change with no line under [Unreleased], and a new term with no glossary entry.
Ignore docs/findings/ and released CHANGELOG sections: they are records of their day.
Search the docs for the names, paths, commands, numbers and behaviours the diff changes. Edit nothing.
For each item give file:line, the stale text (short quote) and what is now true. Be brief.
If nothing is stale, reply with exactly: No stale docs."

out=$(claude -p "$prompt" --allowedTools Read Grep Glob "Bash(git diff:*)" "Bash(git log:*)" "Bash(git show:*)")
printf '%s\n' "$out"
[ "$(printf '%s' "$out" | tr -d '[:space:].')" = "Nostaledocs" ]
