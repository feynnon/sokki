#!/bin/bash
# `calendar.upcoming` hooks (src-tauri/src/meeting/before_hooks.rs), tested
# without a person in a test app, which never touches Robin's Sokki, hooks
# or calendar. The calendar is a file of made-up events
# (SOKKI_TEST_CALENDAR), the hooks are the test's own (SOKKI_HOOKS_DIR);
# each hook appends its stdin to a file.
#
#   - "prep" (before = "1m", no scope) runs once for the Zoom meeting 55 s
#     away, with title, link, people and the invitation's text;
#   - "no-invite" (scope = ["summary"]) runs too, without the invitation;
#   - "off" (enabled = false) and "early" (a meeting 10 min away, before 1m)
#     don't run, nor does a focus block with nobody else;
#   - after a quit and a new start, nothing runs twice.
#
#   TEST_ID=org.sokki.test.before TEST_NAME="Sokki Test Before" scripts/test-dictation.sh --build
#   TEST_ID=org.sokki.test.before TEST_NAME="Sokki Test Before" scripts/test-before-hooks.sh
#
# Exit code 0 when every check passed.
set -euo pipefail

ID="${TEST_ID:-org.sokki.test}"
NAME="${TEST_NAME:-Sokki Test}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"

quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

[[ -d "$TESTAPP" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }

WORK="$(mktemp -d)"
HOOKS="$WORK/hooks"
mkdir -p "$HOOKS" "$DATA"
ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=220:sample_rate=16000" -t 3 -c:a pcm_s16le "$WORK/mic.wav"
cat > "$HOOKS/hooks.toml" <<EOF
[[hook]]
name = "prep"
on = "calendar.upcoming"
before = "1m"
run = "cat >> '$WORK/prep.jsonl'; echo >> '$WORK/prep.jsonl'"

[[hook]]
name = "no-invite"
on = "calendar.upcoming"
before = "1m"
scope = ["summary"]
run = "cat >> '$WORK/no-invite.jsonl'; echo >> '$WORK/no-invite.jsonl'"

[[hook]]
name = "off"
on = "calendar.upcoming"
before = "1m"
enabled = false
run = "cat >> '$WORK/off.jsonl'"
EOF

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
  | .settings.meetings.reminders_enabled = false
  | .settings.meetings.own_calendars = []' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"
rm -f "$DATA/hooks/calendar-ran.json"

# Made-up events, relative to now.
now=$(date +%s)
jq -n --argjson now "$now" '
  def person(n): {name: n, email: ("mailto:" + (n|ascii_downcase|gsub(" ";".")) + "@example.com"), is_me: false, status: "accepted", kind: "person"};
  def ev(t; s; m; url): {title: t, start: ($now + s), end: ($now + s + m * 60), all_day: false, url: url, location: null, notes: null, attendees: [person("Anna Beispiel")]};
  [ev("Planung Herbstfest"; 55; 30; "https://zoom.us/j/123456789") + {notes: "Agenda: Halle, Budget."},
   ev("Fokuszeit"; 55; 60; null) + {attendees: []},
   ev("Später am Tag"; 600; 30; "https://meet.google.com/abc-defg-hij")]' > "$WORK/events.json"

start_app() {
  open -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_AUTO=1 \
    --env SOKKI_TEST_CALENDAR="$WORK/events.json" --env SOKKI_HOOKS_DIR="$HOOKS" \
    --env SOKKI_TEST_NO_LIVE=1 -a "$TESTAPP"
}
lines() { [[ -f "$1" ]] && grep -c . "$1" || echo 0; }

mkdir -p "$(dirname "$LOG")"
touch "$LOG"
quit_test_app
: > "$WORK/log.txt"
tail -F -n0 "$LOG" > "$WORK/log.txt" 2>/dev/null &
TAILPID=$!
trap 'quit_test_app; { kill $TAILPID; wait $TAILPID; } 2>/dev/null || true; rm -rf "$WORK"' EXIT
sleep 1
t0=$(date +%s)
start_app

END=$(( $(date +%s) + 90 ))
until [[ $(lines "$WORK/prep.jsonl") -ge 1 && $(lines "$WORK/no-invite.jsonl") -ge 1 ]] || (( $(date +%s) > END )); do sleep 1; done
ran_after=$(( $(date +%s) - t0 ))
# Wait out a few more ticks, then a quit and a new start, before the
# meeting begins.
sleep 12
quit_test_app
start_app
sleep 15
quit_test_app

echo "== log"
grep -E "Calendar hooks|Hook|hooks" "$WORK/log.txt" | grep -v "^$" | tail -20 || true
echo "== prep ran $(lines "$WORK/prep.jsonl")x (first after ${ran_after}s), no-invite $(lines "$WORK/no-invite.jsonl")x, off $(lines "$WORK/off.jsonl")x"

ok=1
check() { if eval "$2"; then echo "  ok   $1"; else echo "  FAIL $1"; ok=0; fi; }
P="$WORK/prep.jsonl"; N="$WORK/no-invite.jsonl"
check "prep ran once" '[[ $(lines "$P") == 1 ]]'
check "no-invite ran once" '[[ $(lines "$N") == 1 ]]'
check "a switched-off hook didn't run" '[[ ! -s "$WORK/off.jsonl" ]]'
check "event and title" '[[ $(jq -r "[.event,.meta.title]|join(\"|\")" "$P") == "calendar.upcoming|Planung Herbstfest" ]]'
check "only the Zoom meeting (no focus block, not the one in 10 min)" '! grep -q "Fokuszeit\|Später" "$P"'
check "the call link and app" '[[ $(jq -r "[.calendar.link,.meta.app]|join(\"|\")" "$P") == "https://zoom.us/j/123456789|Zoom" ]]'
check "who is invited" 'jq -e ".meta.participants|index(\"Anna Beispiel\")" "$P" >/dev/null'
check "the invitation without a scope" '[[ $(jq -r .calendar.invite "$P") == "Agenda: Halle, Budget." ]]'
check "no invitation with scope summary" '[[ $(jq -r ".calendar.invite // \"none\"" "$N") == none ]]'
check "minutes_before is the hook's" 'jq -e ".calendar.minutes_before == 1" "$P" >/dev/null'
check "the log names the run" 'grep -q "Calendar hooks: prep for a meeting in" "$WORK/log.txt"'
check "the ran list survived the restart" '[[ -s "$DATA/hooks/calendar-ran.json" ]]'

[[ $ok == 1 ]] && echo "PASS" || { echo "FAILED"; exit 1; }
