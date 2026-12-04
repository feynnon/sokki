#!/bin/bash
# The checks every Sokki commit and merge must pass:
#   1. author and committer are the public noreply address, never a private
#      one (the repo goes public; 76 commits carried the work address in the
#      week to 2026-11-30, although the rule was written down);
#   2. no private names in the added lines (scripts/name-scan.sh).
# Bypass for a real emergency only: git commit --no-verify.
set -uo pipefail
REPO="$(git rev-parse --show-toplevel)"
WANT="${SOKKI_COMMIT_EMAIL:-18052826+feynnon@users.noreply.github.com}"
rc=0
for who in AUTHOR COMMITTER; do
  email=$(git var "GIT_${who}_IDENT" | sed -E 's/.*<([^>]*)>.*/\1/')
  if [[ "$email" != "$WANT" ]]; then
    lc=$(echo "$who" | tr 'A-Z' 'a-z')
    echo "commit-checks: the $lc is <$email>, but Sokki's history is public." >&2
    echo "  Commit as $WANT: git -c user.email=$WANT commit … (or git config user.email $WANT)." >&2
    rc=1
  fi
done
"$REPO/scripts/name-scan.sh" --staged >/dev/null || rc=1
exit $rc
