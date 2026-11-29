#!/usr/bin/env bash
# Commits are made only with a GitHub noreply identity (<id>+<user>@users.noreply.github.com), never a personal or
# work email: this is a public repo, and a machine's global git email may be one kept for other work.
#   scripts/check-identity.sh --current   the identity the next commit will use (pre-commit hook)
#   scripts/check-identity.sh RANGE       every commit in a git range, e.g. origin/main..HEAD (CI); --root for all
# An author must be a noreply address; a committer may also be GitHub's own (noreply@github.com, merges on github.com).
set -euo pipefail

noreply='^[^@]+@users\.noreply\.github\.com$'

fix_hint() {
  echo "  Set this clone's identity to your GitHub noreply address (GitHub > Settings > Emails):" >&2
  echo "    git config --local user.email <id>+<user>@users.noreply.github.com" >&2
}

email_of() { sed -E 's/.*<([^>]*)>.*/\1/'; }

if [[ "${1:-}" == "--current" ]]; then
  status=0
  for who in author committer; do  # lower case: macOS bash 3.2 has no ${var,,}
    email=$(git var "GIT_$(echo "$who" | tr a-z A-Z)_IDENT" | email_of)
    if [[ ! "$email" =~ $noreply ]]; then
      echo "Not a GitHub noreply identity: commit $who email is $email" >&2
      status=1
    fi
  done
  [[ $status == 0 ]] || fix_hint
  exit $status
fi

range="${1:?usage: check-identity.sh --current | RANGE | --root}"
[[ "$range" == "--root" ]] && range=HEAD
status=0
while IFS=' ' read -r sha author committer; do
  if [[ ! "$author" =~ $noreply ]]; then
    echo "Not a GitHub noreply identity (${sha:0:7}): author $author" >&2
    status=1
  fi
  if [[ ! "$committer" =~ $noreply && "$committer" != "noreply@github.com" ]]; then
    echo "Not a GitHub noreply identity (${sha:0:7}): committer $committer" >&2
    status=1
  fi
done < <(git log --format='%H %ae %ce' "$range")
[[ $status == 0 ]] || fix_hint
exit $status
