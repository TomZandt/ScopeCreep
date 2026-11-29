#!/usr/bin/env bash
# Installs the two licence tools (ADR 0062) at the versions CI uses, skipping one already at that version.
# The setup-dev scripts run it; it is also safe to run on its own.
#   cargo-deny   the licence check, `cargo deny check licenses` (CI: EmbarkStudios/cargo-deny-action in rust.yml)
#   cargo-about  the crate notices in each Installer, scripts/third-party-notices.sh (CI: release.yml; keep the
#                version below the same as its `tool: cargo-about@...`)
#   scripts/install-licence-tools.sh
set -euo pipefail
command -v cargo >/dev/null 2>&1 || { echo "install-licence-tools: no cargo on PATH yet; run it again in a new shell." >&2; exit 0; }

want() { # TOOL VERSION [FEATURES]
  if [ "$(cargo "${1#cargo-}" --version 2>/dev/null | awk '{print $2}')" = "$2" ]; then
    echo "$1 $2 is installed."
    return
  fi
  echo "Installing $1 $2 (compiles once, a few minutes)."
  cargo install --locked "$1" --version "$2" ${3:+--features "$3"}
}

want cargo-deny 0.22.2
want cargo-about 0.9.3 cli
