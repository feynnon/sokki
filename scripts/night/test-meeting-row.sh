#!/usr/bin/env bash
# Night test: the call row top right and the recording pill with a real
# mouse (docs/design/meeting-events.md, D3 and D5; Robin's picks
# 2026-11-30), in a test app with its own data, never Robin's Sokki: no
# meeting lands in his notes, his index or his hooks.
#
#   TEST_ID=org.sokki.test.night TEST_NAME="Sokki Test Night" scripts/test-dictation.sh --build
#   scripts/night/test-meeting-row.sh
#
# 1. `meeting_ask` (local API) brings up "Call in Zoom", on screen
#    (SOKKI_TEST_SHOW_WINDOWS=1). The mouse rests on the row for 6 s, then
#    clicks "Aufnehmen": the log must say the mouse held it about 6 s (D3)
#    and a test meeting must start.
# 2. The test meeting (a silent WAV as microphone) is stopped after 4 s: the
#    pill must come back and say nothing was saved (D5).
# The meeting key (D4) isn't tested here: a test app has no keyboard hook
# (that needs Accessibility for it, which is never asked for). The key's
# answer is a unit test in meeting/prompt.rs.
#
# Moves and clicks the real mouse: run ONLY when nobody uses the Mac (03:00),
# never during a meeting, never on a locked screen. The caller needs
# Accessibility to post mouse events.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID="${TEST_ID:-org.sokki.test.night}"
NAME="${TEST_NAME:-Sokki Test Night}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL="$HOME/Library/Application Support/org.sokki.app"
out=${OUT_DIR:-$HOME/sokki-night/meeting-row-$(date +%Y%m%d-%H%M)}
mouse="${TMPDIR:-/tmp}/sokki-post-mouse"
export SOKKI_OWNER="$NAME"
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

skip() { echo "SKIP: $*"; exit 0; }
fail() { echo "FAIL: $*"; exit 1; }
quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

# Another night script holds the front window (the release manager's run at
# 03:00): wait up to 20 min, else skip.
others() { ps -axo command= | grep "scripts/night/" | grep -v -e test-meeting-row -e "grep "; }
for _ in $(seq 1 40); do
  others >/dev/null || break
  sleep 30
done
others >/dev/null && skip "another night script still runs after 20 min: $(others | head -1)"
grep -q '"kind": *"\(recording\|processing\)"' "$REAL/meetings/index.json" 2>/dev/null && skip "a meeting records or processes in Sokki"
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
[ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ] && skip "the Mac was used ${idle}s ago"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then
  fail "the test app contains tccutil; rebuild it from current meetings"
fi
swiftc -O -o "$mouse" "$here/post_mouse.swift"

# The test app: its own data, Robin's settings with everything that reaches
# out turned off, a silent second as microphone, the windows on screen.
WORK="$(mktemp -d)"
ffmpeg -loglevel error -y -f lavfi -i anullsrc=r=16000:cl=mono -t 1 -c:a pcm_s16le "$WORK/mic.wav"
mkdir -p "$DATA" "$(dirname "$LOG")"
jq '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.reminders_enabled = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.chat_notice_enabled = false
  | .settings.meetings.slack_post_huddles = false' "$REAL/settings_store.json" > "$DATA/settings_store.json"
quit_test_app
touch "$LOG"
tail -F -n0 "$LOG" > "$WORK/log.txt" 2>/dev/null &
TAILPID=$!
trap '{ kill $TAILPID; wait $TAILPID; } 2>/dev/null || true; quit_test_app; rm -rf "$WORK"' EXIT
open -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_AUTO=1 \
  --env SOKKI_TEST_SHOW_WINDOWS=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -S "$DATA/sokki.sock" ] && break; sleep 0.5; done
sleep 3
send() {
  python3 -c 'import socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((sys.argv[2]+"\n").encode()); print(s.makefile().readline().strip())' "$DATA/sokki.sock" "$1"
}
seen() { grep -q "$1" "$WORK/log.txt"; }

# 1. The row; the mouse rests on it 6 s, then clicks "Aufnehmen".
reply=$(send '{"cmd":"meeting_ask","app":"Zoom"}')
echo "$reply" | grep -q '"ok": *true' || fail "meeting_ask: $reply"
for _ in $(seq 1 20); do "$mouse" row >/dev/null 2>&1 && break; sleep 0.25; done
read -r rx ry rw rh < <("$mouse" row) || fail "no call row on screen"
echo "ok: call row at $rx,$ry (${rw}x$rh)"
screencapture -x -R"$rx,$ry,$rw,$rh" "$out/row.png" 2>/dev/null || true
"$mouse" move $((rx + 120)) $((ry + 40))
sleep 0.6
screencapture -x -R"$rx,$ry,$rw,$rh" "$out/row-hover.png" 2>/dev/null || true
sleep 5.4
# "Aufnehmen ⌥M": the row's right end, 14 px in, the button about 130 wide.
"$mouse" click $((rx + rw - 14 - 65)) $((ry + 14 + 28))
for _ in $(seq 1 20); do seen "answer Some(\"record\")" && break; sleep 0.25; done
seen "answer Some(\"record\")" || fail "the click on Aufnehmen didn't answer the row"
held=$(grep -o "the mouse held it [0-9.]* s" "$WORK/log.txt" | tail -1 | grep -o "[0-9.]*$" || echo 0)
awk -v h="$held" 'BEGIN { exit !(h >= 5 && h <= 8) }' || fail "the mouse held it ${held:-0} s, not about 6"
echo "ok: the mouse held the row ${held} s, the click answered it"
for _ in $(seq 1 20); do seen "shown as recording" && break; sleep 0.25; done
seen "shown as recording" || fail "no test meeting started"
echo "ok: a test meeting started"

# 2. Stop after 4 s: no speech, and the pill says so.
sleep 4
send '{"cmd":"meeting_stop"}' >/dev/null
for _ in $(seq 1 120); do seen "Recording pill: no speech, nothing saved" && break; sleep 0.5; done
seen "Recording pill: no speech, nothing saved" || fail "the pill didn't say nothing was saved"
sleep 0.5
read -r px py pw ph < <("$mouse" pill) && screencapture -x -R"$px,$py,$pw,$ph" "$out/pill-no-speech.png" 2>/dev/null || true
echo "ok: the pill said nothing was saved"
echo "PASS"
