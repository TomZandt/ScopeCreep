#!/usr/bin/env bash
# Make the Windows Installer from a built app and a built Sender bundle (run in Git Bash on Windows).
#   scripts/package-windows.sh VERSION APP SENDER_BUNDLE OUT_DIR [NOTICES]
# NOTICES is the third-party notices file (scripts/third-party-notices.sh), shipped as THIRD-PARTY-NOTICES.txt.
# Without it the script warns and goes on, unless SCOPECREEP_REQUIRE_NOTICES=1 (the release workflow sets it).
# Writes OUT_DIR/scopecreep-VERSION-windows-x86_64-setup.exe and OUT_DIR/SHA256SUMS (a line for every
# Installer in OUT_DIR). Fails if an input is missing. The setup .exe is compiled by Inno Setup 6 from
# packaging/windows/scopecreep.iss; SCOPECREEP_ISCC names the compiler (default: ISCC on PATH, then
# Inno Setup 6's own folder).
set -euo pipefail

if [[ $# -lt 4 || $# -gt 5 ]]; then
  echo "usage: $0 VERSION APP SENDER_BUNDLE OUT_DIR [NOTICES]" >&2
  exit 2
fi
version=$1 app=$2 bundle=$3 out=$4
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
src=$root/packaging/windows

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$ ]] || { echo "package-windows: '$version' is not a version" >&2; exit 1; }
[[ -f $app ]] || { echo "package-windows: the app is missing: $app" >&2; exit 1; }
[[ -d $bundle && -n $(find "$bundle" -name '*.ofx' -type f -print -quit 2>/dev/null) ]] \
  || { echo "package-windows: the Sender bundle is missing or has no .ofx inside: $bundle" >&2; exit 1; }
for f in scopecreep.iss INSTALL.txt; do
  [[ -f $src/$f ]] || { echo "package-windows: $src/$f is missing" >&2; exit 1; }
done
iscc=${SCOPECREEP_ISCC:-}
if [[ -z $iscc ]]; then
  iscc=$(command -v iscc || command -v ISCC || true)
  [[ -n $iscc ]] || iscc="/c/Program Files (x86)/Inno Setup 6/ISCC.exe"
fi
[[ -x $iscc ]] || { echo "package-windows: no Inno Setup compiler at $iscc (set SCOPECREEP_ISCC)" >&2; exit 1; }

notices=${5:-}
if [[ -n $notices ]]; then
  [[ -s $notices ]] || { echo "package-windows: the third-party notices file is missing or empty: $notices" >&2; exit 1; }
elif [[ ${SCOPECREEP_REQUIRE_NOTICES:-} == 1 ]]; then
  echo "package-windows: no third-party notices given (make them with scripts/third-party-notices.sh)" >&2
  exit 1
else
  echo "package-windows: WARNING: no third-party notices given, so this Installer lacks THIRD-PARTY-NOTICES.txt and must not be shared (make them with scripts/third-party-notices.sh)" >&2
fi

name=scopecreep-$version-windows-x86_64-setup
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$out"
# Everything the script names sits beside it, so ISCC gets no paths to translate between Git Bash and Windows.
cp "$app" "$stage/scopecreep.exe"
cp -r "$bundle" "$stage/scopecreep_sender.ofx.bundle"
cp "$src/scopecreep.iss" "$stage/"
"$root/scripts/doc-fragments.sh" install-txt "$src/INSTALL.txt" "$stage/INSTALL.txt"
[[ -z $notices ]] || cp "$notices" "$stage/THIRD-PARTY-NOTICES.txt"
# The setup .exe's own icon (SetupIconFile), made from the one source image (packaging/icon).
"$root/scripts/make-icons.sh" ico "$stage/scopecreep.ico" >&2
printf '#define AppVersion "%s"\n#define OutputName "%s"\n' "$version" "$name" > "$stage/version.iss"
[[ -z $notices ]] || echo '#define Notices' >> "$stage/version.iss"

(cd "$stage" && "$iscc" scopecreep.iss) >&2
[[ -f $stage/Output/$name.exe ]] || { echo "package-windows: Inno Setup made no Installer ($name.exe)" >&2; exit 1; }

out=$(cd "$out" && pwd)
cp "$stage/Output/$name.exe" "$out/"
(cd "$out" && shopt -s nullglob && sha256sum scopecreep-*.tar.gz scopecreep-*-setup.exe scopecreep-*.pkg > SHA256SUMS)
echo "$out/$name.exe"
