#!/usr/bin/env bash
# Run the icon generator (packaging/icon/make_icons.py) with whichever Python 3 works here.
#   scripts/make-icons.sh ico OUT.ico | icns OUT.icns | png SIZE OUT | rgba SIZE OUT
# SCOPECREEP_PYTHON names the Python (default: python3, python, then py; Windows' Store stand-in is skipped
# because it fails the version check).
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
for py in ${SCOPECREEP_PYTHON:-python3 python py}; do
  if "$py" -c 'import sys; sys.exit(sys.version_info[0] != 3)' >/dev/null 2>&1; then
    exec "$py" -I "$here/../packaging/icon/make_icons.py" "$@"
  fi
done
echo "make-icons: no Python 3 found (set SCOPECREEP_PYTHON)" >&2
exit 1
