#!/usr/bin/env bash
# Stage test: "Join" leaves the call in front, not Sokki (Robin 2026-12-10:
# "Dann komme ich auf sokki, statt auf den neuen Google meets tab"). Runs
# while the person works, on backstage's hidden display
# (~/PycharmProjects/backstage, private repo feynnon/backstage): their
# screen, mouse and browser stay untouched.
#
# - The link opens in a stand-in app on the stage (call_standin.swift, via
#   SOKKI_TEST_OPEN_WITH), never in the person's browser; the default browser
#   isn't changed.
# - Sokki Test Focus runs with its main window open (as when it happened);
#   backstage's herd keeps its windows on the stage.
# - No focus guard: the test is who gets the front, so for the ~5 s after the
#   click the front app is the stand-in (or Sokki, if the fix broke). It waits
#   (up to WAIT_MIN minutes, default 30) until the Mac has been idle for IDLE
#   seconds (default 20) and puts the person's app back in front afterwards.
# - Pass: the stand-in got the link and was activated, Sokki was not
#   activated after it, and the stand-in is in front at the end.
#
# The night run's version with real clicks: scripts/night/test-popup-focus.sh.
# Build the test app first (through the queue):
#   TEST_ID=org.sokki.test.focus TEST_NAME="Sokki Test Focus" scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
BACKSTAGE=${BACKSTAGE:-$HOME/PycharmProjects/backstage}
ID=org.sokki.test.focus
NAME="Sokki Test Focus"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_INDEX="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"
SOKKI_SETTINGS="$HOME/Library/Application Support/org.sokki.app/settings_store.json"
STANDIN_ID=org.sokki.test.call
IDLE=${IDLE:-20}
WAIT_MIN=${WAIT_MIN:-30}  # how long to wait for that quiet moment
out=${OUT_DIR:-$HOME/sokki-night/join-focus-stage-$(date +%Y%m%d-%H%M)}
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

pids_of() { pgrep -f "^$1( |$)" || true; }
stop_pids() { # pids…
  [ $# -gt 0 ] || return 0
  kill -TERM "$@" 2>/dev/null || true
  for _ in $(seq 1 10); do kill -0 "$@" 2>/dev/null || return 0; sleep 0.5; done
  kill -KILL "$@" 2>/dev/null || true
}
started_stage=
cleanup() {
  set +e
  # shellcheck disable=SC2046
  stop_pids $(pids_of "$TESTAPP/Contents/MacOS/sokki") $(pids_of "$out/$STANDIN_ID.app/Contents/MacOS/standin")
  [ -n "${herd_pid:-}" ] && stop_pids "$herd_pid"
  [ -n "${act_pid:-}" ] && stop_pids "$act_pid"
  [ -n "${user_pid:-}" ] && "$out/activations" front "$user_pid" >/dev/null 2>&1
  [ -n "$started_stage" ] && "$BACKSTAGE/backstage" down >/dev/null
}
trap cleanup EXIT
trap 'exit 130' INT TERM
skip() { echo "SKIP: $*"; exit 0; }
fail() { echo "FAIL: $*"; exit 1; }
idle_s() { echo $(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 )); }

grep -q '"kind": *"\(recording\|processing\)"' "$REAL_INDEX" 2>/dev/null && skip "a meeting records or processes"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
[ -x "$BACKSTAGE/backstage" ] || fail "no backstage at $BACKSTAGE"
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
grep -qa SOKKI_TEST_OPEN_WITH "$TESTAPP/Contents/MacOS/sokki" || fail "the test app is older than SOKKI_TEST_OPEN_WITH; rebuild it"
[ -n "$(pids_of "$TESTAPP/Contents/MacOS/sokki")" ] && fail "$NAME already runs"

# The stand-in and the activation log.
swiftc -O -o "$out/activations" "$here/activations.swift"
app="$out/$STANDIN_ID.app"
mkdir -p "$app/Contents/MacOS"
swiftc -O -o "$app/Contents/MacOS/standin" "$here/call_standin.swift"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>$STANDIN_ID</string>
<key>CFBundleName</key><string>Sokki Call Stand-in</string>
<key>CFBundleExecutable</key><string>standin</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSPrincipalClass</key><string>NSApplication</string>
<key>CFBundleDocumentTypes</key><array><dict>
  <key>CFBundleTypeName</key><string>Any</string><key>CFBundleTypeRole</key><string>Viewer</string>
  <key>LSItemContentTypes</key><array><string>public.item</string></array>
</dict></array>
</dict></plist>
PLIST
codesign -s - --force "$app" >/dev/null 2>&1

# The stage.
if [ "$("$BACKSTAGE/backstage" status | head -1)" = "vdisplay: -" ]; then started_stage=1; fi
# To a file: `up` leaves the display and pointer running, which hold a pipe open.
"$BACKSTAGE/backstage" up > "$out/stage.txt" 2>&1 || fail "backstage up: $(cat "$out/stage.txt")"
read -r sid sx sy sw sh <<< "$(sed -n 's/^stage: //p' "$out/stage.txt")"
[ -n "${sid:-}" ] || fail "backstage: no stage"
echo "stage: display $sid at $sx,$sy ${sw}x$sh"

standin_log="$out/standin.log"
: > "$standin_log"
open -g -n --env STANDIN_DISPLAY="$sid" --env STANDIN_LOG="$standin_log" "$app"
for _ in $(seq 1 40); do grep -q '^ready' "$standin_log" && break; sleep 0.25; done
grep -q '^ready' "$standin_log" || fail "the stand-in did not start: $(cat "$standin_log")"

# Sokki Test Focus: its own data, reminders on, the main window open.
silence="$out/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 16000 * 30); w.close()
PY
mkdir -p "$DATA" "$(dirname "$LOG")"; touch "$LOG"
jq '.settings.onboarding_completed = true
  | .settings.start_hidden = false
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
# A Meet link: a reminder row needs a call link (or other people) to show,
# and the link only ever reaches the stand-in, never the network.
link="https://meet.google.com/sok-kist-age"
now=$(date +%s)
jq -n --argjson now "$now" --arg url "$link" '[{title: "Wochenplanung Herbstaktion", start: ($now + 90),
  end: ($now + 1890), all_day: false, url: $url, location: null, notes: null, attendees: []}]' > "$out/events.json"

# Wait for a quiet moment: the front is taken for a few seconds.
for _ in $(seq 1 $((WAIT_MIN * 60))); do [ "$(idle_s)" -ge "$IDLE" ] && break; sleep 1; done
[ "$(idle_s)" -ge "$IDLE" ] || skip "the Mac was never idle for ${IDLE}s in $WAIT_MIN min"
now=$(date +%s)
jq --argjson now "$now" 'map(.start = $now + 90 | .end = $now + 1890)' "$out/events.json" > "$out/e.json" && mv "$out/e.json" "$out/events.json"
user_pid=$(lsappinfo info -only pid "$(lsappinfo front)" | sed 's/.*=//')
user_app=$(lsappinfo info -only bundleid "$(lsappinfo front)" | sed 's/.*="\(.*\)"/\1/')
echo "front before: $user_app"

"$out/activations" > "$out/activations.log" & act_pid=$!
start=$(wc -l < "$LOG")
t0=$(python3 -c 'import time; print(int(time.time()*1000))')
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_SHOW_WINDOWS=1 --env SOKKI_TEST_SHOW_MAIN=1 \
  --env SOKKI_TEST_CALENDAR="$out/events.json" --env SOKKI_TEST_REMINDER=join \
  --env SOKKI_TEST_OPEN_LINK=1 --env SOKKI_TEST_OPEN_WITH="$app" --env SOKKI_TEST_AUTO=1 \
  --env SOKKI_TEST_MEETING=1 --env SOKKI_TEST_SYSTEM="$silence" --env SOKKI_TEST_NO_LIVE=1 -a "$TESTAPP"
for _ in $(seq 1 40); do sokki_pid=$(pids_of "$TESTAPP/Contents/MacOS/sokki" | head -1); [ -n "$sokki_pid" ] && break; sleep 0.05; done
[ -n "${sokki_pid:-}" ] || fail "the test app did not start"
"$BACKSTAGE/bin/win" herd "$sx" "$sy" "$sw" "$sh" "$sokki_pid" > "$out/herd.log" 2>&1 & herd_pid=$!
log_since() { tail -n +"$((start + 1))" "$LOG"; }
for _ in $(seq 1 120); do log_since | grep -q "Join: in front" && break; sleep 0.5; done
sleep 1
front_end=$(lsappinfo info -only bundleid "$(lsappinfo front)" | sed 's/.*="\(.*\)"/\1/')
idle_end=$(idle_s)
stop_pids "$act_pid"; act_pid=
echo "--- Sokki log"
log_since | grep -E "Join:|Meeting reminder|Test mode: (clicked|would)|Meeting (started|recording)" | cut -c1-240 || true
echo "--- activations (ms after launch)"
awk -v t0="$t0" '{printf "%6d %s\n", $1 - t0, $2}' "$out/activations.log"
echo "--- stand-in"
cat "$standin_log"
echo "--- herd"
cat "$out/herd.log"
echo "front at the end: $front_end (Mac idle ${idle_end}s)"
echo "---"

log_since | grep -q "Join: call opened" || fail "the link was not opened"
grep -qx "opened $link" "$standin_log" || fail "the stand-in did not get the link"
grep -q " $STANDIN_ID " "$out/activations.log" || fail "the stand-in was never activated"
last=$(grep -E " ($STANDIN_ID|$ID) " "$out/activations.log" | tail -1 | cut -d' ' -f2)
[ "$last" = "$STANDIN_ID" ] || fail "Sokki was activated after the call"
if [ "$idle_end" -lt 6 ]; then
  echo "note: the Mac was used during the run; the front-app check is skipped"
else
  [ "$front_end" = "$STANDIN_ID" ] || fail "the front app is $front_end, not the call"
fi
echo "PASS"
