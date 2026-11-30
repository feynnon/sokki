#!/usr/bin/env bash
# Night test: everything that goes away by itself stands still under the real
# mouse (Robin, 2026-11-30: "Hovering on disappearing boxes should always
# freeze the timer"; docs/design/disappearing.md). The pills and rows never
# become key, so only the app's own mouse check (src-tauri/src/pointer.rs)
# sees the mouse; this test moves the real one.
#
# Runs against its own test app "Sokki Test Hover" (org.sokki.test.hover,
# its own data folder), never /Applications/Sokki.app. Test mode with
# SOKKI_TEST_SHOW_WINDOWS=1, so the test app's pill and call row show on screen.
#
# 1. The call row ("Call in Zoom", via the test app's socket): the mouse rests
#    on it 6 s; the log must say it held the row about that long, and the row
#    is still there 2 s after the mouse left.
# 2. A notice on the dictation pill (a dictation of digital silence gives
#    "Microphone silent"): the mouse goes onto it at once and stays 8 s
#    (twice the notice's 4 s); it must still be there, and still 0.5 s after
#    the mouse left (at least 1 s of grace), and gone 6 s later.
#
# Moves the mouse: run ONLY when nobody uses the Mac (night run), never on a
# locked screen. The caller needs Accessibility to post mouse events.
# Build the test app first (through the queue):
#   TEST_ID=org.sokki.test.hover TEST_NAME="Sokki Test Hover" scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID=org.sokki.test.hover
NAME="Sokki Test Hover"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
SOCK="$DATA/sokki.sock"
REAL_INDEX="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"
out=${OUT_DIR:-$HOME/sokki-night/hover-freezes-$(date +%Y%m%d-%H%M)}
mouse="${TMPDIR:-/tmp}/sokki-post-mouse-hover"
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

skip() { echo "SKIP: $*"; exit 0; }
fail() { echo "FAIL: $*"; quit_test_app; exit 1; }
test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 10); do
    [ -z "$(test_pids)" ] && return 0
    sleep 0.5
  done
  kill -KILL $pids 2>/dev/null || true
}

grep -q '"kind": *"\(recording\|processing\)"' "$REAL_INDEX" 2>/dev/null && skip "a meeting records or processes"
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
[ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ] && skip "the Mac was used ${idle}s ago"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
strings "$TESTAPP/Contents/MacOS/sokki" | grep -q SOKKI_TEST_SHOW_WINDOWS \
  || fail "the test app is older than the hover timer; rebuild it"
swiftc -O -o "$mouse" "$here/post_mouse.swift"
export SOKKI_OWNER="$NAME"

silence="$out/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 16000 * 3); w.close()
PY
quit_test_app
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_SHOW_WINDOWS=1 -a "$TESTAPP"
for _ in $(seq 1 60); do [ -S "$SOCK" ] && [ -n "$(test_pids)" ] && break; sleep 0.5; done
[ -n "$(test_pids)" ] || fail "the test app did not start"
sleep 3

req() {
  python3 -c 'import json,socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((sys.argv[2]+"\n").encode())
print(s.makefile().readline().strip())' "$SOCK" "$1"
}
away() { "$mouse" move 40 40; }

# 1. The call row.
req '{"cmd":"meeting_ask","app":"Zoom"}' | grep -q '"ok": *true' || fail "meeting_ask refused"
for _ in $(seq 1 20); do "$mouse" row >/dev/null 2>&1 && break; sleep 0.25; done
read -r rx ry rw _ < <("$mouse" row) || fail "no call row on screen"
"$mouse" move $((rx + 120)) $((ry + 40))
sleep 0.5
screencapture -x -R"$((rx - 4)),$((ry - 4)),$((rw + 8)),112" "$out/row-held.png" 2>/dev/null || true
sleep 5.5
away
sleep 2
"$mouse" row >/dev/null || fail "the call row went right after the mouse left"
req '{"cmd":"meeting_dismiss"}' >/dev/null
sleep 1
held=$(grep -o "Meeting prompt: the mouse held it [0-9.]* s" "$LOG" | tail -1 | grep -o "[0-9.]* s" | tr -d ' s' || echo 0)
awk -v h="$held" 'BEGIN { exit !(h >= 5 && h <= 8) }' || fail "the mouse held the row ${held} s, not about 6"
echo "ok: the mouse held the call row ${held} s, and it stayed after the mouse left"

# 2. A notice on the dictation pill.
req '{"cmd":"dictation_start"}' >/dev/null
sleep 2
req '{"cmd":"dictation_stop"}' >/dev/null
for _ in $(seq 1 40); do "$mouse" overlay >/dev/null 2>&1 && break; sleep 0.1; done
read -r ox oy ow oh < <("$mouse" overlay) || fail "no notice on the dictation pill (is the overlay off in the test app's settings?)"
"$mouse" move $((ox + ow / 2)) $((oy + oh / 2))
sleep 8
"$mouse" overlay >/dev/null || fail "the notice went while the mouse was on it"
screencapture -x -R"$ox,$oy,$ow,$oh" "$out/notice-held.png" 2>/dev/null || true
away
sleep 0.5
"$mouse" overlay >/dev/null || fail "the notice went at once when the mouse left (no grace)"
sleep 6
"$mouse" overlay >/dev/null && fail "the notice stayed 6 s after the mouse left"
grep -q "Hover timer: the mouse held it" "$LOG" || fail "the log has no hover hold for the notice"
echo "ok: the notice stood still under the mouse and went after it left"

quit_test_app
echo "PASS"
