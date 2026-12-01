# Where an app build writes. Sourced by test-dictation.sh and
# build-and-install.sh after REPO is set; sets TARGET_DIR.
#
# Default, unchanged: this checkout's src-tauri/target.
# SOKKI_SHARED_TARGET=1: one folder for the queued builds of every checkout,
# $SOKKI_SHARED_TARGET_DIR (default ~/.cache/sokki-target), so third-party
# crates are compiled and stored once instead of once per worktree
# (docs/research/shared-target-dir-2026-12.md). Safe only because build-slot
# runs one heavy job at a time: the scripts copy what they need out of it
# before they free the slot. Light jobs (cargo check, clippy) don't set it
# and keep their own src-tauri/target, so they never wait for cargo's lock
# on the shared folder. scripts/release.sh never uses it.
sokki_target_dir() {
  if [[ "${SOKKI_SHARED_TARGET:-}" == 1 ]]; then
    export CARGO_TARGET_DIR="${SOKKI_SHARED_TARGET_DIR:-$HOME/.cache/sokki-target}"
  fi
  if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
    [[ "$CARGO_TARGET_DIR" == /* ]] || export CARGO_TARGET_DIR="$REPO/$CARGO_TARGET_DIR"
    TARGET_DIR="$CARGO_TARGET_DIR"
  else
    TARGET_DIR="$REPO/src-tauri/target"
  fi
}
