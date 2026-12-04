#!/bin/bash
# Fails when a Cargo.lock that CI builds with --locked no longer matches its
# crate's dependencies. Cheap (no compiling): `cargo metadata --locked`.
#
#   scripts/check-cargo-locks.sh         # the locks a release builds with --locked
#   scripts/check-cargo-locks.sh --all   # every Cargo.lock (merge gate)
#
# Why: crates/sokki has its own Cargo.lock and pulls in sokki-engine,
# meeting-core and others by path. A change to one of those crates' Cargo.toml
# updates their own lock but not crates/sokki's, and the Linux release
# (.github/workflows/linux-release.yml, `cargo build --locked`) then fails on
# the tag. That went unnoticed from v0.2.98 to v0.2.110. scripts/release.sh
# runs this before it builds, so a stale lock stops the release instead.
#
# Fix a stale lock: `cd <dir> && cargo metadata --format-version 1 >/dev/null`
# and commit the changed Cargo.lock.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
# Every directory a workflow builds with --locked.
DIRS=(crates/sokki)
# --all: every tracked lock, so a stale one shows at the merge that made it
# stale, not weeks later (meeting-e2e and sokki-vault, found 2026-12-04).
if [[ "${1:-}" == "--all" ]]; then
  DIRS=()
  while IFS= read -r f; do DIRS+=("$(dirname "$f")"); done < <(git -C "$REPO" ls-files '*Cargo.lock')
fi
for d in "${DIRS[@]}"; do
  if ! out="$(cd "$REPO/$d" && cargo metadata --locked --format-version 1 2>&1 >/dev/null)"; then
    echo "$d/Cargo.lock is out of date; the Linux release would fail on it." >&2
    echo "Fix: (cd $d && cargo metadata --format-version 1 >/dev/null) and commit $d/Cargo.lock" >&2
    echo "$out" | tail -3 >&2
    exit 1
  fi
done
echo "Cargo.lock files are current: ${DIRS[*]}"
