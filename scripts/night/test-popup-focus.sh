#!/usr/bin/env bash
# Night test: a real click on a Sokki popup leaves the person where they are
# (Robin 2026-12-05: "wenn ein Meeting aufpoppt, ich das x klicke … dann ist
# sokki danach offen"). The background test (scripts/test-popup-focus.sh)
# asks the window server; this one clicks.
#
# Runs against its own test app "Sokki Test Focus" (org.sokki.test.focus,
# its own data folder), never /Applications/Sokki.app, in test mode with
# SOKKI_TEST_SHOW_WINDOWS=1 so its rows show on screen. TextEdit is put in
# front; after each click it must still be the front app.
#
# 1. The calendar reminder's X.
# 2. The call question's X ("not now").
# 3. The recording pill's stop button.
# 4. "Join" on a calendar reminder: the call's link (a local page standing
#    in for Meet) opens in the default browser, and the browser ends up in
#    front, not Sokki (Robin 2026-12-10: "Dann komme ich auf sokki, statt auf
#    den neuen Google meets tab"). Sokki's main window is open, as when it
#    happened. Clicked by the test hook, not the mouse: the click itself
#    activates nothing (case 1).
# 5. Opening Sokki from the installed app's pill still works: run
#    scripts/night/test-pill-click.sh after the release is installed.
#
# Moves the mouse: run ONLY when nobody uses the Mac (night run), never on a
# locked screen. The caller needs Accessibility to post mouse events.
# Build the test app first (through the queue):
#   TEST_ID=org.sokki.test.focus TEST_NAME="Sokki Test Focus" scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID=org.sokki.test.focus
NAME="Sokki Test Focus"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
SOCK="$DATA/sokki.sock"
REAL_ID=org.sokki.app
REAL_INDEX="$HOME/Library/Application Support/$REAL_ID/meetings/index.json"
SOKKI_SETTINGS="$HOME/Library/Application Support/$REAL_ID/settings_store.json"
out=${OUT_DIR:-$HOME/sokki-night/popup-focus-$(date +%Y%m%d-%H%M)}
mouse="${TMPDIR:-/tmp}/sokki-post-mouse-focus"
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

skip() { echo "SKIP: $*"; exit 0; }
test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/sokki( |$)" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 10); do
    [ -z "$(test_pids)" ] && return 0
    sleep 0.5
  done
  kill -KILL $(test_pids) 2>/dev/null || true
}
fail() { echo "FAIL: $*"; quit_test_app; exit 1; }

grep -q '"kind": *"\(recording\|processing\)"' "$REAL_INDEX" 2>/dev/null && skip "a meeting records or processes"
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
[ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ] && skip "the Mac was used ${idle}s ago"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
strings "$TESTAPP/Contents/MacOS/sokki" | grep -q SokkiFloatingPanel \
  || fail "the test app is older than the fix; rebuild it"
swiftc -O -o "$mouse" "$here/post_mouse.swift"
export SOKKI_OWNER="$NAME"

silence="$out/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 16000 * 30); w.close()
PY
mkdir -p "$DATA" "$(dirname "$LOG")"
touch "$LOG"
jq '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.chat_notice = "never"
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.summary_enabled = false
  | .settings.meetings.reminders_enabled = true
  | .settings.meetings.own_calendars = []' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"
now=$(date +%s)
jq -n --argjson now "$now" '[{title: "Wochenplanung Herbstaktion", start: ($now + 90), end: ($now + 1890),
  all_day: false, url: null, location: null, notes: null,
  attendees: [{name: "Anna", email: "mailto:anna@example.com", is_me: false, status: "accepted", kind: "person"}]}]' \
  > "$out/events.json"

front() { lsappinfo info -only bundleid "$(lsappinfo front)" | sed 's/.*="\(.*\)"/\1/'; }
textedit_in_front() {
  open -a TextEdit
  for _ in $(seq 1 20); do [ "$(front)" = com.apple.TextEdit ] && return 0; sleep 0.25; done
  fail "could not put TextEdit in front"
}
still_there() { # what
  sleep 2
  [ "$(front)" = com.apple.TextEdit ] || fail "$1: the front app is now $(front), not TextEdit"
  echo "ok: $1: TextEdit stayed in front"
}
wait_for() { # post_mouse subcommand
  for _ in $(seq 1 60); do "$mouse" "$1" >/dev/null 2>&1 && return 0; sleep 0.25; done
  fail "no $1 on screen"
}
# The X sits over the row's top left corner, 14 px into the clear window, and
# shows once the mouse is on the row.
click_x() {
  read -r rx ry _ _ < <("$mouse" row)
  "$mouse" move $((rx + 120)) $((ry + 40))
  sleep 0.6
  "$mouse" click $((rx + 16)) $((ry + 16))
}
req() {
  python3 -c 'import json,socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((sys.argv[2]+"\n").encode())
print(s.makefile().readline().strip())' "$SOCK" "$1"
}

quit_test_app
start=$(wc -l < "$LOG")
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_SHOW_WINDOWS=1 \
  --env SOKKI_TEST_CALENDAR="$out/events.json" --env SOKKI_TEST_AUTO=1 \
  --env SOKKI_TEST_MEETING=1 --env SOKKI_TEST_SYSTEM="$silence" --env SOKKI_TEST_NO_LIVE=1 -a "$TESTAPP"
for _ in $(seq 1 60); do [ -S "$SOCK" ] && [ -n "$(test_pids)" ] && break; sleep 0.5; done
[ -n "$(test_pids)" ] || fail "the test app did not start"
log_since() { tail -n +"$((start + 1))" "$LOG"; }

# 1. The calendar reminder.
textedit_in_front
wait_for row
click_x
sleep 1
log_since | grep -q "Meeting reminder closed" || fail "reminder: the X was not hit (no 'Meeting reminder closed')"
still_there "calendar reminder, X"

# 2. The call question.
textedit_in_front
req '{"cmd":"meeting_ask","app":"Zoom"}' | grep -q '"ok": *true' || fail "meeting_ask refused"
wait_for row
click_x
sleep 1
"$mouse" row >/dev/null 2>&1 && fail "call question: still on screen after the X"
still_there "call question, X"

# 3. The recording pill's stop button (6 px in from the right, 28 wide).
textedit_in_front
req '{"cmd":"meeting_record"}' | grep -q '"ok": *true' || fail "meeting_record refused"
wait_for pill
sleep 2
read -r px py pw _ < <("$mouse" pill)
"$mouse" click $((px + pw - 20)) $((py + 20))
still_there "recording pill, stop"

quit_test_app

# 4. Join: the browser ends up in front.
browser=$(swift -e 'import AppKit; print(NSWorkspace.shared.urlForApplication(toOpen: URL(string: "https://example.com")!).flatMap { Bundle(url: $0)?.bundleIdentifier } ?? "")' 2>/dev/null)
[ -n "$browser" ] || fail "join: no default browser"
page="$out/call.html"
echo '<!doctype html><title>Sokki night test: call</title><p>Sokki night test: a stand-in for the call. Close this tab.</p>' > "$page"
now=$(date +%s)
jq -n --argjson now "$now" --arg url "file://$page" '[{title: "Wochenplanung Herbstaktion", start: ($now + 90),
  end: ($now + 1890), all_day: false, url: $url, location: null, notes: null, attendees: []}]' > "$out/events-join.json"
# The main window opens at the start (unfocused), as it was for Robin.
jq '.settings.start_hidden = false' "$DATA/settings_store.json" > "$out/s.json" && cp "$out/s.json" "$DATA/settings_store.json"
textedit_in_front
start=$(wc -l < "$LOG")
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_SHOW_WINDOWS=1 --env SOKKI_TEST_SHOW_MAIN=1 \
  --env SOKKI_TEST_CALENDAR="$out/events-join.json" --env SOKKI_TEST_REMINDER=join \
  --env SOKKI_TEST_OPEN_LINK=1 --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_MEETING=1 \
  --env SOKKI_TEST_SYSTEM="$silence" --env SOKKI_TEST_NO_LIVE=1 -a "$TESTAPP"
for _ in $(seq 1 120); do log_since | grep -q "Join: in front" && break; sleep 0.5; done
log_since | grep "Join:" || true
log_since | grep -q "Join: call opened" || fail "join: the link was not opened"
sleep 1
[ "$(front)" = "$browser" ] || fail "join: the front app is $(front), not the browser ($browser)"
echo "ok: join: the browser ($browser) is in front"

quit_test_app
echo "PASS"
