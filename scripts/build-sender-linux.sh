#!/usr/bin/env bash
# Build and test the Sender on Linux (sender/Makefile): build, then drive it with a fake CUDA host on the GPU (no Resolve).
#   scripts/build-sender-linux.sh [--install]
# CUDA_HOME (default /opt/cuda) and OFX_SDK (default Resolve's OpenFX headers) are read by the Makefile.
# --install also does the developer install into /usr/OFX/Plugins; restart Resolve afterwards.
set -euo pipefail
cd "$(dirname "$0")/.."

make -C sender
make -C sender test
if [[ "${1:-}" == "--install" ]]; then
  make -C sender install
fi
