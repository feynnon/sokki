#!/usr/bin/env bash
# Background test: Einstellungen › Coach in the real app (Coach-Weg A,
# 2026-12-03). Opens Coach in the test app "Sokki Test Profile"
# (org.sokki.test.profile, its own data folder), presses the gear on the
# profile, checks that Einstellungen opens with the bar "Coach ›
# Einstellungen" and the Coach group; then sets the prompt with `sokki coach
# prompt --set` as a Claude session would, and checks that the open window
# says "zuletzt geändert von Claude" without a restart; then
# `--reset` and "Sokkis Prompt"; then "Coach" in the bar goes back to the
# profile. Prints PASS or the first step that failed.
#
# Never touches /Applications/Sokki.app or Robin's data: the test app's
# settings and profiles are backed up first and put back afterwards. Runs in
# the background, also while Robin works: the window is off-screen and never
# focused (SOKKI_TEST_WINDOW=1), the helper presses through Accessibility.
# Run it through the queue:
#   ~/.local/bin/build-slot submit --name "<task>: coach settings" -- scripts/night/test-coach-settings.sh
# Build the test app first:
#   TEST_ID=org.sokki.test.profile "TEST_NAME=Sokki Test Profile" scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
ID="${TEST_ID:-org.sokki.test.profile}"
NAME="${TEST_NAME:-Sokki Test Profile}"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
PROFILES="$DATA/coach/profiles"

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
grep -q coach_default_prompt <<<"$bin_strings" \
  || fail "the test app is older than Einstellungen › Coach; rebuild it"
# This checkout's CLI (the test app's bundled one may be older).
cli="${SOKKI_CLI:-$repo/crates/sokki/target/debug/sokki}"
[ -x "$cli" ] || fail "no sokki CLI (scripts/build-sokki-cli.sh)"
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
[ -f "$DATA/settings_store.json" ] && cp -p "$DATA/settings_store.json" "$backup/settings_store.json"
[ -d "$PROFILES" ] && cp -Rp "$PROFILES" "$backup/profiles"
fresh=""
restore() {
  quit_test_app
  if [ -n "${fresh:-}" ]; then rm -f "$DATA/settings_store.json"
  elif [ -f "$backup/settings_store.json" ]; then cp -p "$backup/settings_store.json" "$DATA/settings_store.json"; fi
  rm -rf "$PROFILES"
  if [ -d "$backup/profiles" ]; then mkdir -p "$(dirname "$PROFILES")"; cp -Rp "$backup/profiles" "$PROFILES"; fi
  rm -rf "$backup"
}
trap restore EXIT
quit_test_app

# A made-up profile, so the profile page (with its gear) shows.
mkdir -p "$PROFILES/me"
python3 - "$PROFILES/me" <<'PY'
import json, sys, time, datetime
now = int(time.time() * 1000)
side = {"words": 0, "languages": [], "i_per_1000": 0.0}
p = {
    "subject": "me", "created_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
    "created_ms": now, "model": "Test", "provider": "claude_cli",
    "meeting_ids": ["m1"], "from_ms": now - 86_400_000, "to_ms": now, "left_out": 0,
    "html": "<p>Du stellst gute Fragen.</p>",
    "vocab": {"me": side, "others": side, "signature_me": [], "signature_others": [], "fillers": [], "method": ""},
    "cites": {"kept": 0, "moved": 0, "unverified": 0}, "own_prompt": False,
}
stamp = datetime.datetime.fromtimestamp(now / 1000, datetime.timezone.utc).strftime("%Y%m%d-%H%M%S%f")[:-3]
json.dump(p, open(f"{sys.argv[1]}/{stamp}.json", "w"))
PY

if [ ! -f "$backup/settings_store.json" ]; then
  shared="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
  [ -f "$shared" ] || fail "no settings to start from; run scripts/test-dictation.sh once"
  cp -p "$shared" "$backup/settings_store.json"
  fresh=1
fi
# Settings: onboarding done, German, the window shows, nothing reaches
# outside the app, the coach writes nothing itself, Sokki's own prompt.
jq '.settings.onboarding_completed = true
  | .settings.app_language = "de"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.coach_enabled = true
  | .settings.meetings.coach_profile_auto = false
  | .settings.meetings.coach_profile_prompt = ""
  | .settings.meetings.coach_profile_prompt_by = ""
  | .settings.meetings.coach_profile_prompt_at_ms = 0
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false' \
  "$backup/settings_store.json" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once"

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "the test app did not start"

"$ax" "$pid" press "Coach" 30 || fail "step 1: no Coach section in the window"
"$ax" "$pid" wait "Dein Profil" 10 || fail "step 1: no profile page"
"$ax" "$pid" press "Einstellungen fürs Profil" 5 || fail "step 1: no gear on the profile"
"$ax" "$pid" wait "Muster markieren" 5 || fail "step 2: Einstellungen did not open at the Coach group"
"$ax" "$pid" wait "Profil jede Woche schreiben" 2 || fail "step 2: no weekly profile switch"
"$ax" "$pid" wait "Modell fürs Profil" 2 || fail "step 2: no model for the profile"
"$ax" "$pid" wait "Sokkis Prompt" 2 || fail "step 2: the prompt isn't Sokki's"
"$ax" "$pid" wait "Zurück zum Coach" 2 || fail "step 2: no bar back to the coach"
echo "ok: the gear opens Einstellungen at the Coach group, with the bar back"

# As a Claude session would: the open window shows it without a restart.
printf 'Schreib mir drei kurze Sätze über meine Meetings.\n' \
  | SOKKI_DATA_DIR="$DATA" CLAUDECODE=1 "$cli" coach prompt --set
"$ax" "$pid" wait "Eigener Prompt · zuletzt geändert von Claude*" 5 \
  || { "$ax" "$pid" dump | grep -i prompt | head; fail "step 3: the window doesn't say Claude changed the prompt"; }
echo "ok: sokki coach prompt --set (as Claude) shows in the open window"
got="$(SOKKI_DATA_DIR="$DATA" "$cli" coach prompt 2>/dev/null)"
[ "$got" = "Schreib mir drei kurze Sätze über meine Meetings." ] || fail "step 3: sokki coach prompt shows: $got"
SOKKI_DATA_DIR="$DATA" SOKKI_BY=Test "$cli" coach prompt --reset
"$ax" "$pid" wait "Sokkis Prompt · zuletzt geändert von Test*" 5 || fail "step 4: --reset didn't show"
echo "ok: --reset is back to Sokki's prompt"

"$ax" "$pid" press "Zurück zum Coach" 5 || fail "step 5: could not press Coach in the bar"
"$ax" "$pid" wait "Dein Profil" 5 || fail "step 5: the bar didn't go back to the profile"
echo "ok: Coach in the bar goes back to the profile"
echo "PASS"
