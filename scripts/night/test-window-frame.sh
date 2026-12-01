#!/usr/bin/env bash
# Background test: the main window comes back at the size the user left it
# at, and a frame saved on a screen that is gone falls back to the default
# (Robin, 30 Nov 2026: "the default size is a bit too small … Meetings
# aren't large enough"). src-tauri/src/window_frame.rs.
#
#  1. A saved frame that fits on this Mac's screen: the window opens at it.
#  2. The window is resized through Accessibility: the new size is saved,
#     and after a restart the window opens at that size.
#  3. A saved frame far off every screen: the window opens at the default.
#
# Runs in its own test app ("Sokki Test Window", org.sokki.test.window, its
# own data folder), never Robin's Sokki. Runs in the background, also while
# Robin works: the window is off-screen, transparent and never focused
# (SOKKI_TEST_WINDOW=1); Accessibility reads and sets its size, no mouse,
# no keyboard. Build the test app first:
#   TEST_ID=org.sokki.test.window TEST_NAME="Sokki Test Window" scripts/test-dictation.sh --build
# Prints PASS or the first step that failed.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID=org.sokki.test.window
NAME="Sokki Test Window"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
FRAME="$DATA/window-frame.json"
ax="${TMPDIR:-/tmp}/sokki-window-ax"

fail() { echo "FAIL: $*"; exit 1; }
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
# A locked screen hides every window from Accessibility: then only the log
# is checked (steps 1 and 3), and step 2, which resizes, is skipped.
locked=""
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  locked=1
  echo "the screen is locked: checking the log only, step 2 skipped (run again unlocked)"
fi
winsize() { if [ -n "$locked" ]; then echo "$1"; else "$ax" "$pid" winsize; fi; }
swiftc -O -o "$ax" "$here/ax.swift" 2>/dev/null || fail "could not build the Accessibility helper"

test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 20); do
    [ -z "$(test_pids)" ] && return 0
    sleep 0.5
  done
  kill -KILL $pids 2>/dev/null || true
}
trap quit_test_app EXIT

work="$(mktemp -d)"
silence="$work/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY

# Starts the test app and waits for its window; prints the new log lines.
pid=""
start() {
  quit_test_app
  local before
  before="$(wc -l <"$LOG" 2>/dev/null || echo 0)"
  open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
  for _ in $(seq 1 60); do
    pid="$(test_pids | head -1)"
    if [ -n "$pid" ] && tail -n +"$((before + 1))" "$LOG" 2>/dev/null | grep -q "Main window:"; then
      sleep 1
      tail -n +"$((before + 1))" "$LOG" | grep "Main window:" | head -1
      return 0
    fi
    sleep 0.5
  done
  fail "Sokki Test Window did not start or logged no window frame"
}

# This Mac's main screen, visible area, in points (menu bar and Dock off).
read -r sx sy sw sh < <(osascript -l JavaScript -e '
ObjC.import("AppKit");
const s = $.NSScreen.screens.objectAtIndex(0), f = s.visibleFrame, full = s.frame;
`${f.origin.x} ${full.size.height - f.origin.y - f.size.height} ${f.size.width} ${f.size.height}`')
echo "main screen visible area: ${sw}x${sh} at ${sx},${sy}"
w1=1000; h1=700
x1=$(python3 -c "print(int($sx) + 40)"); y1=$(python3 -c "print(int($sy) + 40)")

# 1 ------------------------------------------------------------------------
mkdir -p "$DATA"
printf '{"x":%s,"y":%s,"width":%s,"height":%s}' "$x1" "$y1" "$w1" "$h1" >"$FRAME"
line="$(start)"; echo "1: $line"
grep -q "restored ${w1}x${h1}" <<<"$line" || fail "step 1: the saved frame was not restored"
[ "$(winsize "$w1 $h1")" = "$w1 $h1" ] || fail "step 1: the window is $(winsize), expected $w1 $h1"
echo "ok: a saved frame on the screen comes back"

# 2 ------------------------------------------------------------------------
w2=1180; h2=800
if [ -z "$locked" ]; then
"$ax" "$pid" resize "$w2" "$h2" || fail "step 2: could not resize the window"
sleep 1.5
python3 - "$FRAME" "$w2" "$h2" "$x1" "$y1" <<'PY' || fail "step 2: the new size was not saved: $(cat "$FRAME")"
import json, sys
f = json.load(open(sys.argv[1])); w, h, x, y = map(float, sys.argv[2:])
assert (f["width"], f["height"], f["x"], f["y"]) == (w, h, x, y), f
PY
line="$(start)"; echo "2: $line"
grep -q "restored ${w2}x${h2}" <<<"$line" || fail "step 2: the size did not survive the restart"
[ "$("$ax" "$pid" winsize)" = "$w2 $h2" ] || fail "step 2: the window is $("$ax" "$pid" winsize) after the restart"
echo "ok: a resized window keeps its size across a restart"
fi

# 3 ------------------------------------------------------------------------
printf '{"x":-20000,"y":-20000,"width":%s,"height":%s}' "$w2" "$h2" >"$FRAME"
line="$(start)"; echo "3: $line"
grep -q "default .*fits on no connected screen" <<<"$line" || fail "step 3: a frame off every screen was not dropped"
expected="$(python3 -c "
import re,sys; m=re.search(r'default (\d+)x(\d+)', sys.argv[1]); print(m[1], m[2])" "$line")"
[ "$(winsize "$expected")" = "$expected" ] || fail "step 3: the window is $(winsize), expected the default $expected"
python3 -c "
w,h=map(int,'$expected'.split()); sw,sh=float('$sw'),float('$sh')
assert w == round(min(max(sw*0.8, 820), 1600)), w
assert h >= 600 and h <= 1000, h" || fail "step 3: the default $expected is not 80 % of the screen within the bounds"
echo "ok: a frame on a missing screen falls back to the default ($expected)"

rm -rf "$work"
if [ -n "$locked" ]; then echo "PASS (log only; step 2 skipped while locked)"; else echo PASS; fi
