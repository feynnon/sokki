#!/bin/bash
# The quit crash (KNOWN_ISSUES X25) outside the app, in seconds: a process
# whose threads compute speaker embeddings (sherpa-onnx, C++) exits, N times
# with `exit()` (the old way) and N times with `_exit()` (src-tauri/src/quit.rs).
# Counts the crashes: aborts (SIGABRT, exit status 134, as in the 3 Dec
# report) and segfaults (SIGSEGV, 139), which the same race also gives.
# Exit code 0 when `_exit()` never crashed.
#
#   scripts/test-exit-race.sh [runs] [threads] [ms]   # default 50 runs, 4 threads, 400 ms
#
# Builds crates/diarize's `exit_race` example once (release; run it through
# ~/.local/bin/build-slot). Uses the speaker model of the installed Sokki.
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
RUNS="${1:-50}"; THREADS="${2:-4}"; MS="${3:-400}"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
MODELS="${MODELS:-$HOME/Library/Application Support/$REAL_ID/meeting-models}"
BIN="$REPO/crates/diarize/target/release/examples/exit_race"
if [[ ! -x "$BIN" ]]; then
  export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
  (cd "$REPO/crates/diarize" && CMAKE_POLICY_VERSION_MINIMUM=3.5 cargo build --release --example exit_race)
fi
for how in exit _exit; do
  aborts=0; segv=0; other=0
  for _ in $(seq 1 "$RUNS"); do
    set +e
    ( "$BIN" "$MODELS" "$how" "$THREADS" "$MS" >/dev/null 2>&1 ) 2>/dev/null
    rc=$?
    set -e
    case $rc in
      0) ;;
      134) aborts=$((aborts + 1)) ;;
      139) segv=$((segv + 1)) ;;
      *) other=$((other + 1)) ;;
    esac
  done
  echo "$how: $RUNS runs, $aborts SIGABRT, $segv SIGSEGV, $other other failures"
  [[ "$how" != _exit ]] || bad=$((aborts + segv + other))
done
# macOS keeps a crash report per crash; they're this test's, not the app's.
rm -f "$HOME/Library/Logs/DiagnosticReports/"exit_race-*.ips
[[ "${bad:-1}" -eq 0 ]]
