#!/usr/bin/env bash
# Background test: "Sokki besser machen?" and the two report switches in
# the real app (Robin 3 Dec 2026, docs/research/optin-nudge-2026-12.md).
# In the test app "Sokki Test Optin" (org.sokki.test.optin, its own data
# folder):
#   1. A config from before the split ("Help improve" on) shows both new
#      switches on.
#   2. With both off, the card shows (test mode skips its timing rules,
#      which have unit tests); "Ja" turns both on, through the user's own
#      switch path, and the log says so; optin.json says it came from ask 1.
#   3. Turning "Fehlerberichte senden" off in Settings changes only that
#      switch, and Sokki never asks again (turned_off).
# Nothing reaches the counter (SOKKI_TEST_NO_COUNTER). Prints PASS or the
# first step that failed.
#
# Never touches /Applications/Sokki.app or Robin's data. Runs in the
# background, also while Robin works: the window is off-screen and never
# focused (SOKKI_TEST_WINDOW=1), the helper presses through Accessibility.
# Run it through the queue:
#   ~/.local/bin/build-slot submit --name "<task>: optin" -- scripts/night/test-optin.sh
# Build the test app first:
#   TEST_ID=org.sokki.test.optin "TEST_NAME=Sokki Test Optin" scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID="${TEST_ID:-org.sokki.test.optin}"
NAME="${TEST_NAME:-Sokki Test Optin}"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
CONFIG="$DATA/voice-data/config.json"
OPTIN="$DATA/optin.json"

fail() { echo "FAIL: $*"; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
if ioreg -n Root -d1 -a 2>/dev/null | grep -A1 ScreenIsLocked | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: TEST_ID=$ID \"TEST_NAME=$NAME\" scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q optin_setup_due <<<"$bin_strings" \
  || fail "the test app is older than the opt-in card; rebuild it"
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
for f in settings_store.json voice-data/config.json optin.json; do
  [ -f "$DATA/$f" ] && { mkdir -p "$backup/$(dirname "$f")"; cp -p "$DATA/$f" "$backup/$f"; }
done
restore() {
  quit_test_app
  for f in settings_store.json voice-data/config.json optin.json; do
    if [ -f "$backup/$f" ]; then cp -p "$backup/$f" "$DATA/$f"; else rm -f "$DATA/$f"; fi
  done
  rm -rf "$backup"
}
trap restore EXIT
quit_test_app

shared="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
start_from="$backup/settings_store.json"
[ -f "$start_from" ] || start_from="$shared"
[ -f "$start_from" ] || fail "no settings to start from; run scripts/test-dictation.sh once"
# Onboarding done, German, the window shows, nothing reaches outside.
jq '.settings.onboarding_completed = true
  | .settings.app_language = "de"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.supporter_code = ""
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

start() {
  open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_WINDOW=1 \
    --env SOKKI_TEST_NO_COUNTER=1 --env SOKKI_TEST_OPTIN="${1:-}" -a "$TESTAPP"
  for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
  pid="$(test_pids | head -1)"
  [ -n "$pid" ] || fail "the test app did not start"
}
log_mark() { wc -l <"$LOG" 2>/dev/null || echo 0; }
log_since() { tail -n +"$(( $1 + 1 ))" "$LOG" 2>/dev/null; }
# Not "tail | grep -q": with pipefail, grep stopping early fails the pipe.
in_log() { local text; text="$(log_since "$mark")"; grep -qF "$1" <<<"$text"; }

mkdir -p "$DATA/voice-data"

# 1. Before the split: "Help improve" on. Both new switches show on.
printf '{"improve": true, "install_id": "test-optin-0000"}' >"$CONFIG"
rm -f "$OPTIN"
start ""
"$ax" "$pid" press "Einstellungen" 30 || fail "step 1: no Einstellungen in the sidebar"
"$ax" "$pid" wait "Fehlerberichte senden" 10 || fail "step 1: no switch Fehlerberichte senden"
"$ax" "$pid" wait "Nutzung teilen" 2 || fail "step 1: no switch Nutzung teilen"
e="$("$ax" "$pid" value "AXCheckBox=Fehlerberichte senden" 2>/dev/null || true)"
u="$("$ax" "$pid" value "AXCheckBox=Nutzung teilen" 2>/dev/null || true)"
[ "$e" = "1" ] && [ "$u" = "1" ] || fail "step 1: after the split the switches read errors=$e usage=$u, want 1 1"
echo "ok: Help improve on before → both switches on"
quit_test_app

# 2. Both off: the card asks; Ja turns both on.
printf '{"improve": false, "errors": false, "install_id": "test-optin-0000"}' >"$CONFIG"
rm -f "$OPTIN"
mark="$(log_mark)"
start due
"$ax" "$pid" wait "Sokki besser machen?" 30 || fail "step 2: the card did not show"
"$ax" "$pid" wait "Was geteilt wird" 2 || fail "step 2: no link to what's shared"
"$ax" "$pid" press "Ja, teilen" 5 || fail "step 2: could not press Ja, teilen"
"$ax" "$pid" gone "Sokki besser machen?" 5 || fail "step 2: the card stayed after Ja"
for _ in $(seq 1 20); do
  jq -e '.errors == true and .improve == true' "$CONFIG" >/dev/null 2>&1 && break
  sleep 0.25
done
jq -e '.errors == true and .improve == true' "$CONFIG" >/dev/null || fail "step 2: config.json: $(cat "$CONFIG")"
in_log "consent changed: Errors off -> on, by: User" || fail "step 2: no log line for Errors"
in_log "consent changed: Improve off -> on, by: User" || fail "step 2: no log line for Improve"
in_log "Opt-in: asked" || fail "step 2: the ask wasn't counted"
jq -e '.asks == 1 and .how.source == "ask" and .how.ask == 1' "$OPTIN" >/dev/null \
  || fail "step 2: optin.json: $(cat "$OPTIN")"
echo "ok: the card asks once; Ja turns both on, logged, from ask 1"

# 3. Turning one off by hand: only that one, and never asked again.
mark="$(log_mark)"
"$ax" "$pid" press "Einstellungen" 10 || fail "step 3: no Einstellungen"
"$ax" "$pid" wait "AXCheckBox=Fehlerberichte senden" 10 || fail "step 3: no switch"
# The page loads the switches' state a moment after it shows.
sleep 1.5
for try in 1 2; do
  "$ax" "$pid" press "AXCheckBox=Fehlerberichte senden" 10 || fail "step 3: could not press the switch"
  for _ in $(seq 1 20); do
    jq -e '.errors == false' "$CONFIG" >/dev/null 2>&1 && break 2
    sleep 0.25
  done
  echo "  (switch press $try had no effect: $("$ax" "$pid" value "AXCheckBox=Fehlerberichte senden" 2>/dev/null))"
done
jq -e '.errors == false and .improve == true' "$CONFIG" >/dev/null || {
  "$ax" "$pid" dump | grep -n -i -E "checkbox|fehler|nutzung|teilen" | head -20
  echo "switch now: $("$ax" "$pid" value "AXCheckBox=Fehlerberichte senden" 2>/dev/null || true)"
  fail "step 3: config.json: $(jq -c '{errors, improve}' "$CONFIG")"
}
in_log "consent changed: Errors on -> off, by: User" || fail "step 3: no log line"
jq -e '.turned_off == true' "$OPTIN" >/dev/null || fail "step 3: optin.json: $(cat "$OPTIN")"
echo "ok: one switch off changes only itself; Sokki never asks again"
echo "PASS"
