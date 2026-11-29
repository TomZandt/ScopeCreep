#!/usr/bin/env bash
# Build and test the Sender on a Mac (sender/Makefile): build the Metal Sender for Apple Silicon, then drive it with
# a fake Metal host on the Mac's GPU (no Resolve).
#   scripts/build-sender-macos.sh [--install]
# OFX_SDK (default Resolve's OpenFX headers) is read by the Makefile.
# --install also does the developer install into /Library/OFX/Plugins (asks for sudo); restart Resolve afterwards.
set -euo pipefail
cd "$(dirname "$0")/.."

make -C sender
make -C sender test
if [[ "${1:-}" == "--install" ]]; then
  make -C sender install
fi
