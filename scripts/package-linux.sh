#!/usr/bin/env bash
# Make the Linux Installer from a built app and a built Sender bundle.
#   scripts/package-linux.sh VERSION APP SENDER_BUNDLE OUT_DIR [NOTICES]
# NOTICES is the third-party notices file (scripts/third-party-notices.sh), shipped as THIRD-PARTY-NOTICES.txt.
# Without it the script warns and goes on, unless SCOPECREEP_REQUIRE_NOTICES=1 (the release workflow sets it).
# Writes OUT_DIR/scopecreep-VERSION-linux-x86_64.tar.gz and OUT_DIR/SHA256SUMS
# (a line for every scopecreep-*.tar.gz in OUT_DIR). Fails if an input is missing.
set -euo pipefail

if [[ $# -lt 4 || $# -gt 5 ]]; then
  echo "usage: $0 VERSION APP SENDER_BUNDLE OUT_DIR [NOTICES]" >&2
  exit 2
fi
version=$1 app=$2 bundle=$3 out=$4
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
src=$root/packaging/linux

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$ ]] || { echo "package-linux: '$version' is not a version" >&2; exit 1; }
[[ -f $app && -x $app ]] || { echo "package-linux: the app is missing or not executable: $app" >&2; exit 1; }
[[ -d $bundle && -n $(find "$bundle" -name '*.ofx' -type f -print -quit 2>/dev/null) ]] \
  || { echo "package-linux: the Sender bundle is missing or has no .ofx inside: $bundle" >&2; exit 1; }
for f in install.sh INSTALL.txt scopecreep.desktop; do
  [[ -f $src/$f ]] || { echo "package-linux: $src/$f is missing" >&2; exit 1; }
done

notices=${5:-}
if [[ -n $notices ]]; then
  [[ -s $notices ]] || { echo "package-linux: the third-party notices file is missing or empty: $notices" >&2; exit 1; }
elif [[ ${SCOPECREEP_REQUIRE_NOTICES:-} == 1 ]]; then
  echo "package-linux: no third-party notices given (make them with scripts/third-party-notices.sh)" >&2
  exit 1
else
  echo "package-linux: WARNING: no third-party notices given, so this Installer lacks THIRD-PARTY-NOTICES.txt and must not be shared (make them with scripts/third-party-notices.sh)" >&2
fi

name=scopecreep-$version-linux-x86_64
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name" "$out"
install -m755 "$app" "$stage/$name/scopecreep"
cp -r "$bundle" "$stage/$name/scopecreep_sender.ofx.bundle"
install -m755 "$src/install.sh" "$stage/$name/install.sh"
"$root/scripts/doc-fragments.sh" install-txt "$src/INSTALL.txt" "$stage/$name/INSTALL.txt"
[[ -z $notices ]] || install -m644 "$notices" "$stage/$name/THIRD-PARTY-NOTICES.txt"
# The launcher entry and the icon at each size, in the hicolor theme's layout, made from the one source image.
install -Dm644 "$src/scopecreep.desktop" "$stage/$name/share/applications/scopecreep.desktop"
for size in 16 24 32 48 64 128 256 512; do
  dir=$stage/$name/share/icons/hicolor/${size}x${size}/apps
  mkdir -p "$dir"
  "$root/scripts/make-icons.sh" png "$size" "$dir/scopecreep.png"
done

out=$(cd "$out" && pwd)
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime='2000-01-01 00:00:00' \
  -C "$stage" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && shopt -s nullglob && sha256sum scopecreep-*.tar.gz scopecreep-*-setup.exe scopecreep-*.pkg > SHA256SUMS)
echo "$out/$name.tar.gz"
