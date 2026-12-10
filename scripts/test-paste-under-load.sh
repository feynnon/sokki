#!/bin/bash
# Does a dictation ever paste the old clipboard on a busy Mac?
# (docs/research/dictation-under-load-2026-12.md)
#
# Runs the test app (scripts/test-dictation.sh, test mode) with a real
# clipboard paste: instead of ⌘V, a separate process reads the clipboard
# READ ms after the paste, as a busy app handles ⌘V late, and the script
# checks whether it got the dictation or the old clipboard. With LOAD=1 every
# core is kept busy (`yes`, killed by PID at the end). Each case runs with
# the current paste and with the old fixed-delay one (LEGACY_PASTE).
#
#   TEST_ID=org.sokki.testload TEST_NAME="Sokki Test Load" LOAD=1 scripts/test-paste-under-load.sh
#
# It uses the Mac's real clipboard for a few seconds per case, so it waits
# until nobody has touched keyboard or mouse for IDLE_S (default 60) and puts
# the clipboard's text back at the end.
set -uo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
READS="${READS:-0 300 2000 15000}"
WORK="$(mktemp -d)"
SAVED="$WORK/saved.txt"
pbpaste > "$SAVED" 2>/dev/null || true
LOAD_PIDS=()
cleanup() {
  for p in "${LOAD_PIDS[@]+"${LOAD_PIDS[@]}"}"; do kill "$p" 2>/dev/null; done
  pbcopy < "$SAVED"
  rm -rf "$WORK"
}
trap cleanup EXIT

idle_s() { ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1000000000); exit}'; }
until (( $(idle_s) >= ${IDLE_S:-60} )); do sleep 5; done

if [[ -n "${LOAD:-}" ]]; then
  for _ in $(seq 1 "$(sysctl -n hw.ncpu)"); do yes > /dev/null & LOAD_PIDS+=($!); done
  sleep 2
  echo "Load: $(sysctl -n vm.loadavg)"
fi

say -v Anna -o "$WORK/say.aiff" "Das ist ein kurzer Test, ob Sokki unter Last den richtigen Text einfügt."
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/say.aiff" "$WORK/say.wav"

printf "%-8s %-8s %-10s %-14s %s\n" path read_ms got outcome log
for legacy in 1 ""; do
  for read in $READS; do
    marker="OLD-CLIPBOARD-$RANDOM"
    printf %s "$marker" | pbcopy
    out="$WORK/got-$read-${legacy:-new}.txt"
    rm -f "$out"
    log="$(PASTE_READ_MS="$read" PASTE_OUT="$out" LEGACY_PASTE="$legacy" \
      "$REPO/scripts/test-dictation.sh" "$WORK/say.wav" 2>&1)"
    # The reader may still be sleeping (15 s case).
    for _ in $(seq 1 40); do [[ -s "$out" ]] && break; sleep 0.5; done
    got="$(cat "$out" 2>/dev/null)"
    if [[ "$got" == "$marker" ]]; then verdict="OLD"
    elif [[ "$got" == *Test* || "$got" == *test* ]]; then verdict="dictation"
    else verdict="other:${got:0:20}"; fi
    outcome="$(grep -o 'paste outcome [^ ]*' <<<"$log" | head -1 | cut -d' ' -f3)"
    after="$(grep -o 'notice [A-Za-z]* (Dictation)' <<<"$log" | head -1)"
    path=new; [[ -n "$legacy" ]] && path=legacy
    printf "%-8s %-8s %-10s %-14s %s\n" "$path" "$read" "$verdict" "$outcome" "$after"
  done
done
