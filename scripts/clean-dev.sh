#!/usr/bin/env bash
# Keeps the build folders and agent worktrees from growing without bound (Cargo never deletes old build outputs: a
# full `cargo test --workspace` leaves a new copy of every test binary each time the sources or flags change).
#   scripts/clean-dev.sh            do the cleaning now (what the post-commit hook runs, at most once a day)
#   scripts/clean-dev.sh --dry-run  say what would go, delete nothing
#   scripts/clean-dev.sh --install  only install cargo-sweep (the setup-dev scripts run this)
# Runs the same on Linux, macOS (bash 3.2) and Windows (Git Bash, which the setup script installs).
# What it does, safest first:
#   0. `git fetch --prune`, so branches GitHub deleted are marked gone here and their origin/ names go.
#   1. Removes worktrees in .claude/worktrees/ whose branch is finished and which have no uncommitted changes, then
#      their branch; then deletes every other local branch that is finished (CLAUDE.md: "after merging, remove the
#      worktree and delete the branch"). Finished means a PR from it was merged and it has had no commit since (its
#      tip is that PR's head), asked of GitHub with gh; without gh, a branch whose upstream GitHub deleted on merge.
#      Every change lands by a squash-merged PR, which never makes the branch an ancestor of main, while a new branch
#      with no commits is one, so "merged into main" would keep finished branches and delete new ones. A branch that
#      never had a PR is kept.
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
# The main checkout's worktrees folder, also when this runs inside a worktree.
wt_root="$(cd "$(git rev-parse --git-common-dir)/.." && pwd)/.claude/worktrees"

ensure_sweep() {
  if ! command -v cargo >/dev/null 2>&1; then echo "no cargo on PATH yet: skipping cargo-sweep"; return 1; fi
  cargo sweep --version >/dev/null 2>&1 && return 0
  [[ $dry == 1 ]] && { echo "would install cargo-sweep"; return 1; }
  echo "Installing cargo-sweep (compiles once, a minute or two)."
  cargo install --locked cargo-sweep
}
if [[ $install_only == 1 ]]; then ensure_sweep || true; exit 0; fi

# 0. Learn which branches GitHub deleted (offline: carry on with what is known).
run git fetch --prune --quiet origin || echo "could not reach origin: using the branches known locally"

# A branch is finished when a PR from it was merged and its tip is still that PR's head; without gh, when the
# branch on GitHub it tracked is gone (GitHub deletes a PR's branch on merge).
have_gh=0; command -v gh >/dev/null 2>&1 && gh auth status >/dev/null 2>&1 && have_gh=1
gone() {
  if [[ $have_gh == 1 ]]; then
    local tip; tip=$(git rev-parse "refs/heads/$1")
    gh pr list --state merged --head "$1" --limit 20 --json headRefOid --jq '.[].headRefOid' 2>/dev/null | grep -qx "$tip"
  else
    [[ "$(git for-each-ref --format='%(upstream:track)' "refs/heads/$1")" == "[gone]" ]]
  fi
}

# 1. Finished, clean worktrees (and their branches).
if [[ -d "$wt_root" ]]; then
  git worktree list --porcelain | awk '/^worktree /{p=substr($0,10)} /^branch /{print p"\t"substr($0,19)}' |
  while IFS=$'\t' read -r path branch; do
    [[ "$path" == "$wt_root"/* ]] || continue
    [[ -z "$(git -C "$path" status --porcelain 2>/dev/null)" ]] || { echo "keep $path: uncommitted changes"; continue; }
    gone "$branch" || { echo "keep $path: $branch is not finished (no merged PR from it, or commits since)"; continue; }
    echo "remove finished worktree $path ($branch)"
    # A tool still running from inside it (common on Windows) makes the removal fail: leave it for the next run.
    run git worktree remove --force --force "$path" || { echo "could not remove $path (in use?): leaving it"; continue; }
    run git branch -D "$branch" || true
  done
fi
# Finished branches with no worktree (one still checked out somewhere is refused by git and kept).
git for-each-ref --format='%(refname:short)' refs/heads/ | while read -r branch; do
  [[ "$branch" == "$main_branch" ]] && continue
  gone "$branch" || continue
  echo "delete finished branch $branch"
  run git branch -D "$branch" 2>/dev/null || echo "keep $branch: checked out in a worktree"
done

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
