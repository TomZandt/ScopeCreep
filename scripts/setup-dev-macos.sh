#!/usr/bin/env bash
# Set up a macOS machine with the toolchain shared by every OS (spec #235): installs whatever of these is missing and
# skips what is there. The Sender is then built with scripts/build-sender-macos.sh.
#   Xcode command line tools, Homebrew, then with Homebrew: git, gh, rustup, cmake, python3; then the licence tools
#   (scripts/install-licence-tools.sh).
#   scripts/setup-dev-macos.sh
set -euo pipefail
cd "$(dirname "$0")/.."

have() { command -v "$1" >/dev/null 2>&1; }

if ! xcode-select -p >/dev/null 2>&1; then
  echo "Installing the Xcode command line tools: finish the dialog that opens, then run this script again."
  xcode-select --install || true
  exit 1
fi

if ! have brew; then
  echo "Homebrew is not installed: see https://brew.sh, then run this script again."
  exit 1
fi

for pkg in git gh rustup cmake python3; do
  cmd=$pkg; [[ $pkg == python3 ]] && cmd=python3
  have "$cmd" || brew install "$pkg"
done

if have rustup && ! have cargo; then
  rustup default stable
  echo "Add rustup's bin folder to PATH if cargo is still not found (brew prints it)."
fi
have rustup && rustup component add rustfmt clippy >/dev/null 2>&1 || true
bash scripts/install-licence-tools.sh
bash scripts/clean-dev.sh --install

git config core.hooksPath .githooks
git config fetch.prune true

echo
echo "Commits must use your GitHub noreply address (CONTRIBUTING.md):"
echo "  git config --local user.email <id>+<user>@users.noreply.github.com"
bash scripts/check-identity.sh --current || true
echo "Build the Sender with scripts/build-sender-macos.sh."
