#!/usr/bin/env bash
# Background test: Google Calendar for a user before Google's review of the
# calendar scope (CALENDAR_VERIFIED = false, docs/research/
# google-calendar-2026-11.md). What a user does: one command,
#   sokki config meetings.gmail_testing true
# then Meetings › gear › Kalender › Google Kalender › "Verbinden …".
# In the test app "Sokki Test Gcal" (org.sokki.test.gcal, its own data
# folder), with Google's real client built in and no made-up calendar:
#   1. gmail_testing off: Settings shows no Google Kalender row.
#   2. `sokki config meetings.gmail_testing true` (the user's command,
#      against the test app's settings) while the app runs: the row shows
#      within the page's 15 s refresh.
#   3. "Verbinden …": Sokki hands over Google's sign-in URL with the
#      calendar scope and Sokki's client (SOKKI_TEST_OAUTH_URL_FILE instead
#      of the browser). The script prints the URL's path for a check in a
#      browser; nobody signs in.
# Prints PASS or the first step that failed.
#
# Never touches /Applications/Sokki.app or Robin's data. Runs in the
# background: the window is off-screen and never focused
# (SOKKI_TEST_WINDOW=1), the helper presses through Accessibility.
#   TEST_ID=org.sokki.test.gcal "TEST_NAME=Sokki Test Gcal" scripts/test-dictation.sh --build
#   scripts/night/test-gcal-testing.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
ID="${TEST_ID:-org.sokki.test.gcal}"
NAME="${TEST_NAME:-Sokki Test Gcal}"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
URLFILE="${TMPDIR:-/tmp}/sokki-gcal-oauth-url.txt"

fail() { echo "FAIL: $*"; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if ioreg -n Root -d1 -a 2>/dev/null | grep -A1 ScreenIsLocked | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: TEST_ID=$ID \"TEST_NAME=$NAME\" scripts/test-dictation.sh --build"
# Not "strings | grep -q": with pipefail, grep stopping early fails the pipe.
[ "$(strings "$TESTAPP/Contents/MacOS/sokki" | grep -c "apps.googleusercontent.com")" -gt 0 ] \
  || fail "the test app has no Google client built in"
swiftc -O -o "$ax" "$here/ax.swift" 2>/dev/null || fail "could not build the Accessibility helper"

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

backup="$(mktemp -d)"
[ -f "$DATA/settings_store.json" ] && cp -p "$DATA/settings_store.json" "$backup/"
restore() {
  quit_test_app
  if [ -f "$backup/settings_store.json" ]; then
    cp -p "$backup/settings_store.json" "$DATA/settings_store.json"
  else
    rm -f "$DATA/settings_store.json"
  fi
  rm -rf "$backup" "$URLFILE"
}
trap restore EXIT
quit_test_app

shared="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
start_from="$backup/settings_store.json"
[ -f "$start_from" ] || start_from="$shared"
[ -f "$start_from" ] || fail "no settings to start from; run scripts/test-dictation.sh once"
jq '.settings.onboarding_completed = true
  | .settings.app_language = "de"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.gmail_testing = false
  | .settings.meetings.google_calendars = []
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.phone_link_enabled = false' \
  "$start_from" > "$DATA/settings_store.json" || fail "could not write the test settings"

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
rm -f "$URLFILE"

open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_WINDOW=1 \
  --env SOKKI_TEST_NO_COUNTER=1 --env SOKKI_TEST_OAUTH_URL_FILE="$URLFILE" -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "the test app did not start"

# 1. Off: no Google row.
"$ax" "$pid" press "AXButton=Meetings" 30 || fail "step 1: no Meetings in the sidebar"
"$ax" "$pid" press "Meeting-Einstellungen" 10 || fail "step 1: no gear above the meetings list"
"$ax" "$pid" wait "Kalender des Mac" 10 \
  || { "$ax" "$pid" dump | head -60; fail "step 1: no Kalender group"; }
if "$ax" "$pid" wait "Google Kalender" 2 2>/dev/null; then
  fail "step 1: Google Kalender shows with gmail_testing off"
fi
echo "ok: gmail_testing off → no Google Kalender row"

# 2. The user's command, against the test app's settings.
SOKKI_SETTINGS="$DATA/settings_store.json" "$root/scripts/sokki" config meetings.gmail_testing true \
  || fail "step 2: sokki config refused gmail_testing"
"$ax" "$pid" wait "Google Kalender" 25 || fail "step 2: no Google Kalender row 25 s after the switch"
echo "ok: sokki config meetings.gmail_testing true → Google Kalender shows, app kept running"

# 3. Verbinden: Google's sign-in URL with the calendar scope.
"$ax" "$pid" press "Verbinden …" 5 || fail "step 3: no Verbinden button"
for _ in $(seq 1 20); do [ -s "$URLFILE" ] && break; sleep 0.5; done
[ -s "$URLFILE" ] || fail "step 3: Sokki opened no sign-in"
url="$(cat "$URLFILE")"
grep -q '^https://accounts.google.com/' <<<"$url" || fail "step 3: not Google's sign-in: ${url%%\?*}"
grep -q 'calendar.events.owned.readonly' <<<"$url" || fail "step 3: no calendar scope in the sign-in"
grep -q 'apps.googleusercontent.com' <<<"$url" || fail "step 3: no client in the sign-in"
grep -q 'redirect_uri=http%3A%2F%2F127.0.0.1' <<<"$url" || fail "step 3: no loopback redirect"
echo "ok: Verbinden → Google's sign-in with calendar.events.owned.readonly and Sokki's client"
if [ -n "${GCAL_URL_OUT:-}" ]; then cp "$URLFILE" "$GCAL_URL_OUT"; fi
echo "PASS"
