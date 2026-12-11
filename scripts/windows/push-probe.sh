#!/usr/bin/env bash
# Runs the Windows test (scripts/windows/windows-app.yml) on a GitHub
# Windows runner: pushes a history-free tree snapshot of HEAD to the private
# repo feynnon/sokki-windows-probe (branch windows-port), with the repo's own
# workflows replaced by the Windows one. Never meetings' history: the commit
# has no parent. Prints the run to watch. See docs/windows.md.
# Releases build in the public repo (.github/workflows/windows-release.yml);
# this is for the whole end-to-end test before a release. Private-repo
# Windows minutes cost money: ask the release manager first.
#
#   scripts/windows/push-probe.sh                   test build (fastrelease)
#   scripts/windows/push-probe.sh --release 0.2.150 release build of that
#                                                   version (scripts/windows/build-release.sh)
set -euo pipefail
release=""
if [[ "${1:-}" == "--release" ]]; then
  release="${2:?usage: push-probe.sh --release VERSION}"
fi
cd "$(git rev-parse --show-toplevel)"
idx=$(mktemp)
trap 'rm -f "$idx"' EXIT
export GIT_INDEX_FILE=$idx
git read-tree HEAD
git ls-files .github/workflows | xargs git rm -q --cached --ignore-unmatch
blob=$(git hash-object -w scripts/windows/windows-app.yml)
git update-index --add --cacheinfo 100644,"$blob",.github/workflows/windows-app.yml
# The made-up test dictations (eval set windows-probe, never in the repo).
audio="${SOKKI_EVALS:-$HOME/sokki-evals}/windows-probe"
for f in de.wav en.wav; do
  [[ -f "$audio/$f" ]] || { echo "missing $audio/$f (see its README)" >&2; exit 1; }
  blob=$(git hash-object -w "$audio/$f")
  git update-index --add --cacheinfo 100644,"$blob",probe-audio/$f
done
if [[ -n "$release" ]]; then
  blob=$(printf '%s\n' "$release" | git hash-object -w --stdin)
  git update-index --add --cacheinfo 100644,"$blob",windows-release.txt
fi
tree=$(git write-tree)
unset GIT_INDEX_FILE
commit=$(git -c user.email=18052826+feynnon@users.noreply.github.com commit-tree "$tree" -m "windows-port snapshot of $(git rev-parse --short HEAD)${release:+, release $release}")
git push -q https://github.com/feynnon/sokki-windows-probe.git "$commit:refs/heads/windows-port" --force
echo "pushed $commit; watch: gh run list -R feynnon/sokki-windows-probe -L 1"
echo "$commit" > "${PROBE_COMMIT_FILE:-/dev/null}"
