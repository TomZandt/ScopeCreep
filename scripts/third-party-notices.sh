#!/usr/bin/env bash
# Write the third-party notices every Installer carries as THIRD-PARTY-NOTICES.txt (ADR 0062).
#   scripts/third-party-notices.sh OUT [TARGET]
#   scripts/third-party-notices.sh --allowed     print deny.toml's allowed licences, one per line
# OUT gets THIRD-PARTY.md (the hand-written notices: fonts, icons, OpenFX, the CUDA runtime, ...) followed by the
# licence text of every Rust crate the app is built from for TARGET (default: this machine's), generated from
# Cargo.lock by cargo-about (packaging/notices/) with deny.toml's allow list. Needs cargo-about 0.9
# (`cargo install --locked cargo-about --features cli`) and the network (cargo-about fetches crates and, for a
# crate packaged without its licence file, the file from its repository). Fails if a crate's licence is not
# allowed or cannot be read.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

# deny.toml's `allow = [` ... `]`, one quoted SPDX identifier per line, in order.
allowed() {
  awk '/^allow = \[/{f=1; next} f && /^\]/{exit} f' "$root/deny.toml" \
    | sed -n 's/^[[:space:]]*"\([^"]*\)",\{0,1\}[[:space:]]*\(#.*\)\{0,1\}$/\1/p'
}

if [[ ${1:-} == --allowed ]]; then
  allowed
  exit 0
fi
if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "usage: $0 OUT [TARGET]" >&2
  echo "       $0 --allowed" >&2
  exit 2
fi
out=$1
target=${2:-$(rustc -vV | tr -d '\r' | sed -n 's/^host: //p')}
[[ -n $target ]] || { echo "third-party-notices: could not tell this machine's target (rustc -vV)" >&2; exit 1; }
command -v cargo-about >/dev/null \
  || { echo "third-party-notices: cargo-about not found (cargo install --locked cargo-about --features cli)" >&2; exit 1; }
list=$(allowed)
[[ -n $list ]] || { echo "third-party-notices: no allowed licences read from deny.toml" >&2; exit 1; }

# Staged under target/ (git-ignored) and named relative to the repo, so on Windows cargo-about gets no Git Bash
# paths to translate.
mkdir -p "$root/target"
stage=$(cd "$root" && mktemp -d target/third-party-notices.XXXXXX)
trap 'rm -rf "${root:?}/$stage"' EXIT

# cargo-about's config: the allow list as `accepted` (first, so it is a top-level key), then packaging/notices/about.toml.
{
  printf 'accepted = ['
  printf '"%s", ' $list
  printf ']\n'
  cat "$root/packaging/notices/about.toml"
} > "$root/$stage/about.toml"

(cd "$root" && cargo-about generate --fail --locked -c "$stage/about.toml" -m app/Cargo.toml \
  --target "$target" -o "$stage/crates.txt" packaging/notices/about.hbs)
[[ -s $root/$stage/crates.txt ]] || { echo "third-party-notices: cargo-about wrote no crate notices" >&2; exit 1; }

mkdir -p "$(dirname "$out")"
{
  cat "$root/THIRD-PARTY.md"
  printf '\n## Rust crates\n\n'
  printf 'The Rust crates compiled into the ScopeCreep app (%s), each with its licence text.\n' "$target"
  cat "$root/$stage/crates.txt"
} > "$out"
echo "$out"
