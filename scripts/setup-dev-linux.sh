#!/usr/bin/env bash
# Set up a Linux machine to build and test ScopeCreep (spec #235): installs, with the distro's package manager, whatever
# of these is missing, and skips what is there. Needs sudo for the installs (apt, dnf, pacman and zypper are known).
#   Git, the GitHub CLI, a C++ toolchain (g++, make, pkg-config), CMake, Python 3, Rust (rustup), the window-system
#   and Vulkan libraries the app links, curl, and the licence tools (scripts/install-licence-tools.sh).
# Not installed for you, since the right package depends on the GPU driver: the NVIDIA driver (nvidia-smi) and the CUDA
# toolkit (CUDA_HOME, default /opt/cuda); this prints what is missing. Resolve Studio and its settings are set by hand:
# CONTRIBUTING, "Developing" and "Test projects".
#   scripts/setup-dev-linux.sh
# Afterwards run scripts/build-sender-linux.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

have() { command -v "$1" >/dev/null 2>&1; }

if have apt-get; then
  mgr=apt; install() { sudo apt-get install -y "$@"; }
  pkgs=(git gh build-essential pkg-config cmake python3 curl libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev libvulkan-dev mesa-vulkan-drivers)
elif have dnf; then
  mgr=dnf; install() { sudo dnf install -y "$@"; }
  pkgs=(git gh gcc-c++ make pkgconf-pkg-config cmake python3 curl libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel vulkan-loader-devel mesa-vulkan-drivers)
elif have pacman; then
  mgr=pacman; install() { sudo pacman -S --needed --noconfirm "$@"; }
  pkgs=(git github-cli base-devel pkgconf cmake python curl libxkbcommon wayland libx11 libxcursor libxi libxrandr vulkan-icd-loader)
elif have zypper; then
  mgr=zypper; install() { sudo zypper install -y "$@"; }
  pkgs=(git gh gcc-c++ make pkg-config cmake python3 curl libxkbcommon-devel wayland-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel vulkan-devel)
else
  mgr=""
fi

if [[ -n "$mgr" ]]; then
  echo "Installing what is missing with $mgr (packages already present are skipped by the package manager)."
  [[ $mgr == apt ]] && sudo apt-get update
  install "${pkgs[@]}" || echo "Some packages were not found under those names on this distro: install the ones the build then asks for."
else
  echo "No known package manager: install git, gh, a C++ toolchain with make and pkg-config, cmake, python3, curl, and the"
  echo "libxkbcommon, wayland, X11 and Vulkan development libraries yourself."
fi

if ! have rustup; then
  echo "Installing Rust with rustup."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
  echo "Open a new shell (or: source \"\$HOME/.cargo/env\") so cargo is on PATH."
fi
have rustup && rustup component add rustfmt clippy >/dev/null 2>&1 || true
bash scripts/install-licence-tools.sh
bash scripts/clean-dev.sh --install

git config core.hooksPath .githooks
git config fetch.prune true

missing=0
have nvidia-smi || { echo "No nvidia-smi: install the NVIDIA driver for your GPU."; missing=1; }
if [[ ! -x "${CUDA_HOME:-/opt/cuda}/bin/nvcc" && ! -d "${CUDA_HOME:-/opt/cuda}/include" ]]; then
  echo "No CUDA toolkit in ${CUDA_HOME:-/opt/cuda}: install it from your distro or NVIDIA, or set CUDA_HOME to it."
  missing=1
fi
ofx="${OFX_SDK:-/opt/resolve/Developer/OpenFX/OpenFX-1.4/include}"
[[ -d "$ofx" ]] || { echo "No OpenFX headers in $ofx: install DaVinci Resolve (Studio), or set OFX_SDK."; missing=1; }

echo
echo "Commits must use your GitHub noreply address (CONTRIBUTING.md):"
echo "  git config --local user.email <id>+<user>@users.noreply.github.com"
bash scripts/check-identity.sh --current || true
[[ $missing == 0 ]] && echo "Ready: scripts/build-sender-linux.sh" || echo "Install what is listed above, then run scripts/build-sender-linux.sh"
