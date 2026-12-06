#!/usr/bin/env bash
# Keeps the build folders and agent worktrees from growing without bound (Cargo never deletes old build outputs: a
# full `cargo test --workspace` leaves a new copy of every test binary each time the sources or flags change).
#   scripts/clean-dev.sh            do the cleaning now (what the post-commit hook runs, at most once a day)
#   scripts/clean-dev.sh --dry-run  say what would go, delete nothing
#   scripts/clean-dev.sh --install  only install cargo-sweep (the setup-dev scripts run this)
# Runs the same on Linux, macOS (bash 3.2) and Windows (Git Bash, which the setup script installs).
# What it does, safest first:
#   1. Removes worktrees in .claude/worktrees/ whose branch is fully merged into main and which have no uncommitted
#      changes, then their branch (CLAUDE.md: "after merging, remove the worktree and delete the branch").
#   2. Runs `cargo sweep --time DAYS` on the main target/ and on each remaining worktree's target/: deletes only build
#      outputs not used for DAYS days (default 7, override: SCOPECREEP_SWEEP_DAYS), so the warm cache stays.
#   3. Runs `git worktree prune`.
# It never touches an unmerged branch or a worktree with changes in it.
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

dry=0; [[ "${1:-}" == "--dry-run" ]] && dry=1
install_only=0; [[ "${1:-}" == "--install" ]] && install_only=1
days="${SCOPECREEP_SWEEP_DAYS:-7}"
run() { if [[ $dry == 1 ]]; then echo "would run: $*"; else "$@"; fi; }
main_branch=main
wt_root="$PWD/.claude/worktrees"

ensure_sweep() {
  if ! command -v cargo >/dev/null 2>&1; then echo "no cargo on PATH yet: skipping cargo-sweep"; return 1; fi
  cargo sweep --version >/dev/null 2>&1 && return 0
  [[ $dry == 1 ]] && { echo "would install cargo-sweep"; return 1; }
  echo "Installing cargo-sweep (compiles once, a minute or two)."
  cargo install --locked cargo-sweep
}
if [[ $install_only == 1 ]]; then ensure_sweep || true; exit 0; fi

# 1. Merged, clean worktrees (and their branches).
if [[ -d "$wt_root" ]]; then
  git worktree list --porcelain | awk '/^worktree /{p=substr($0,10)} /^branch /{print p"\t"substr($0,19)}' |
  while IFS=$'\t' read -r path branch; do
    [[ "$path" == "$wt_root"/* ]] || continue
    [[ -z "$(git -C "$path" status --porcelain 2>/dev/null)" ]] || { echo "keep $path: uncommitted changes"; continue; }
    git merge-base --is-ancestor "$branch" "$main_branch" 2>/dev/null || { echo "keep $path: $branch is not merged into $main_branch"; continue; }
    echo "remove merged worktree $path ($branch)"
    # A tool still running from inside it (common on Windows) makes the removal fail: leave it for the next run.
    run git worktree remove --force --force "$path" || { echo "could not remove $path (in use?): leaving it"; continue; }
    run git branch -D "$branch" || true
  done
fi

# 2. Stale build outputs, in the main checkout and in every worktree left.
ensure_sweep || exit 0
for dir in "$PWD" "$wt_root"/*/; do
  [[ -d "$dir/target" ]] || continue
  echo "sweep $dir (outputs unused for $days days)"
  if [[ $dry == 1 ]]; then (cd "$dir" && cargo sweep --dry-run --time "$days" 2>&1 | tail -2)
  else (cd "$dir" && cargo sweep --time "$days" 2>&1 | tail -2); fi
done

# 3.
run git worktree prune
