#!/bin/bash
# A click on one of Sokki's floating windows must not bring Sokki forward
# (Robin 2026-12-05: "wenn ein Meeting aufpoppt, ich das x klicke … dann ist
# sokki danach offen"). Checked without a person and without a click: a test
# app builds each window, off every screen or hidden, and the window server is
# asked whether it carries the "prevents activation" tag, the one thing that
# keeps a click from activating the app (docs/research/
# floating-window-focus-2026-12.md). The frontmost app must stay the same
# throughout. The real click is the night run: scripts/night/test-popup-focus.sh.
#
#   reminder  the calendar reminder's rows, closed by the test hook
#   prompt    the call question ("Call in Zoom"), three in a row, each
#             answered "not now"
#   quit      Sokki quits while a reminder row is up, and while the recording
#             pill is up
#   pill      the recording pill of a test meeting
#   dictation the dictation pill, shown during the test dictation
#   restart   the main window after an update: Sokki notes at quit how it was,
#             and a new version starting right after brings it back only so
#             (closed stays closed, open comes back behind); a person opening
#             Sokki gets a normal start
#
#   TEST_ID=org.sokki.test.focus TEST_NAME="Sokki Test Focus" scripts/test-dictation.sh --build
#   TEST_ID=org.sokki.test.focus TEST_NAME="Sokki Test Focus" scripts/test-popup-focus.sh [case …]
#
# Exit code 0 when every window of every case leaves the app in front alone.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
ID="${TEST_ID:-org.sokki.test}"
NAME="${TEST_NAME:-Sokki Test}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"
CASES=("$@")
[[ ${#CASES[@]} -gt 0 ]] || CASES=(dictation reminder prompt pill quit restart)

# Right after a quit LaunchServices can still think the app runs (error
# -600): try again for a few seconds.
open_app() {
  for _ in 1 2 3 4 5; do
    open "$@" 2>/dev/null && return 0
    sleep 1
  done
  open "$@"
}
test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/sokki( |$)" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [[ -n "$pids" ]] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 10); do
    [[ -z "$(test_pids)" ]] && return 0
    sleep 0.5
  done
  kill -KILL $(test_pids) 2>/dev/null || true
}

[[ -d "$TESTAPP" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then
  echo "The test app still contains tccutil; rebuild it from current meetings." >&2
  exit 1
fi

WORK="$(mktemp -d)"
TAGS="$WORK/window-tags"
swiftc -O -o "$TAGS" "$REPO/scripts/window-tags.swift"
ffmpeg -loglevel error -y -f lavfi -i "sine=frequency=220:sample_rate=16000" -t 30 -c:a pcm_s16le "$WORK/mic.wav"
mkdir -p "$DATA" "$(dirname "$LOG")"
touch "$LOG"
trap 'quit_test_app; rm -rf "$WORK"' EXIT

settings() {
  jq '.settings.onboarding_completed = true
    | .settings.start_hidden = true
    | .settings.autostart_enabled = false
    | .settings.update_checks_enabled = false
    | .settings.show_tray_icon = false
    | .settings.meetings.detection_enabled = false
    | .settings.meetings.auto_start_enabled = false
    | .settings.meetings.phone_link_enabled = false
    | .settings.meetings.mail_notes_auto = false
    | .settings.meetings.chat_notice_enabled = false
    | .settings.meetings.slack_post_huddles = false
    | .settings.meetings.summary_enabled = false
    | .settings.meetings.reminders_enabled = true
    | .settings.meetings.own_calendars = []' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"
}

events() {
  local now; now=$(date +%s)
  jq -n --argjson now "$now" '
    [{title: "Wochenplanung Herbstaktion", start: ($now + 40), end: ($now + 1840), all_day: false,
      url: "https://zoom.us/j/123456789", location: null, notes: null,
      attendees: [{name: "Anna", email: "mailto:anna@example.com", is_me: false, status: "accepted", kind: "person"}]}]'
}

front_app() { lsappinfo info -only bundleid "$(lsappinfo front)" | sed 's/.*="\(.*\)"/\1/'; }
log_since() { tail -n +"$((start + 1))" "$LOG"; }
wait_log() { # pattern [seconds]
  local end=$(( $(date +%s) + ${2:-40} ))
  while (( $(date +%s) < end )); do
    log_since | grep -q "$1" && return 0
    sleep 0.3
  done
  return 1
}
# The Quit AppleEvent, as at a release install; only to a running test app.
ask_to_quit() {
  [[ -n "$(test_pids)" ]] || return 0
  osascript -e "tell application id \"$ID\" to quit" >/dev/null 2>&1 || true
  for _ in $(seq 1 40); do
    [[ -z "$(test_pids)" ]] && return 0
    sleep 0.5
  done
  quit_test_app
}
launch_main() { # starts the test app with its main window as the settings say
  start=$(wc -l < "$LOG")
  open_app -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_AUTO=1 \
    --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
}
note() { # version open front
  jq -n --arg v "$1" --argjson open "$2" --argjson front "$3" \
    '{version: $v, at: (now | floor), open: $open, front: $front}' > "$DATA/window-at-quit.json"
}

restart_case() {
  local ok=1 front_before
  front_before="$(front_app)"
  settings
  jq '.settings.start_hidden = false' "$DATA/settings_store.json" > "$WORK/s.json"
  cp "$WORK/s.json" "$DATA/settings_store.json"
  rm -f "$DATA/window-at-quit.json"

  # 1. A quit notes the window.
  launch_main
  wait_log "Test mode: the main window is off-screen" || { echo "   no main window at a normal start"; ok=0; }
  sleep 3
  ask_to_quit
  log_since | grep -q "Main window at quit: open true, in front false" \
    || { echo "   the quit noted nothing, or wrongly"; ok=0; }
  [[ -f "$DATA/window-at-quit.json" ]] || { echo "   no note on disk"; ok=0; }

  # 2. An update, window closed before: it stays closed.
  note 0.0.1 false false
  launch_main
  wait_log "Back after an update: the main window was closed and stays closed" \
    || { echo "   closed before the update: no 'stays closed'"; ok=0; }
  sleep 4
  log_since | grep -q "Test mode: the main window is off-screen" \
    && { echo "   closed before the update: the window came up anyway"; ok=0; }
  [[ -f "$DATA/window-at-quit.json" ]] && { echo "   the note was not used up"; ok=0; }
  quit_test_app

  # 3. An update, window open behind other apps: back behind them.
  note 0.0.1 true false
  launch_main
  wait_log "Back after an update: the main window comes back behind other apps" \
    || { echo "   open before the update: it didn't come back behind"; ok=0; }
  quit_test_app

  # 4. The same version: a person opening Sokki, a normal start.
  note "$(defaults read "$TESTAPP/Contents/Info" CFBundleShortVersionString)" false false
  launch_main
  wait_log "Test mode: the main window is off-screen" \
    || { echo "   a normal start showed no window"; ok=0; }
  quit_test_app

  [[ "$(front_app)" == "$ID" ]] && { echo "   the test app became the frontmost app"; ok=0; }
  echo "   front before: $front_before, after: $(front_app)"
  if (( ok )); then echo "   ok"; else echo "   FAILED"; return 1; fi
}

# macOS's crash reports of the test app. One can take half a minute to be
# written, so every case also checks that the app lived to its end.
crashes() { grep -l "\"bundleID\":\"$ID\"" "$HOME/Library/Logs/DiagnosticReports"/*.ips 2>/dev/null | sort || true; }
crashes_before="$(crashes)"

quit_case() {
  local ok=1
  settings
  events > "$WORK/events.json"
  start=$(wc -l < "$LOG")
  open_app -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_CALENDAR="$WORK/events.json" \
    --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
  wait_log "Meeting reminder shown: " || { echo "   no reminder"; ok=0; }
  sleep 2
  ask_to_quit
  log_since | grep -q "Quit: everything saved" || { echo "   reminder up: it did not quit properly"; ok=0; }
  start=$(wc -l < "$LOG")
  open_app -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_MEETING=1 \
    --env SOKKI_TEST_SYSTEM="$WORK/mic.wav" --env SOKKI_TEST_NO_LIVE=1 \
    --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
  wait_log "Floating window meeting_indicator: a click leaves the app in front alone" \
    || { echo "   no recording pill"; ok=0; }
  sleep 2
  ask_to_quit
  log_since | grep -q "Quit: everything saved" || { echo "   pill up: it did not quit properly"; ok=0; }
  if (( ok )); then echo "   ok"; else echo "   FAILED"; return 1; fi
}

# The rows are 488x108, the recording pill about 139x40, the dictation pill
# 266x50 or, with live text, 400 wide; with the display asleep the window
# server reports some of them about a tenth smaller.
DICTATION='(2[4-6][0-9]x(4[5-9]|50)|(3[6-9][0-9]|400)x(1[01][0-9]|120|1[78][0-9]))'
ROW='4[0-9][0-9]x(9[0-9]|10[0-9]|11[0-9])'
PILL='1[0-9][0-9]x(3[5-9]|4[0-2])'

FAILED=0
for c in "${CASES[@]}"; do
  quit_test_app
  if [[ "$c" == restart || "$c" == quit ]]; then
    echo "== $c"
    "${c}_case" || FAILED=1
    continue
  fi
  settings
  events > "$WORK/events.json"
  case "$c" in
    # A made-up mouse far off the row: the test hook then clicks after 4 s,
    # long enough to read the window.
    reminder) env=(--env SOKKI_TEST_CALENDAR="$WORK/events.json" --env SOKKI_TEST_REMINDER=close
        --env SOKKI_TEST_POINTER="2,2" --env SOKKI_TEST_WINDOW=1 --env SOKKI_TEST_AUTO=1)
      size="$ROW"; done_line="Test mode: reminder done, back on screen: false" ;;
    prompt) env=(--env SOKKI_TEST_PROMPTS=3 --env SOKKI_TEST_WINDOW=1)
      size="$ROW"; done_line="Test mode: prompts done, 3/3 shown" ;;
    pill) env=(--env SOKKI_TEST_MEETING=1 --env SOKKI_TEST_SYSTEM="$WORK/mic.wav"
        --env SOKKI_TEST_NO_LIVE=1 --env SOKKI_TEST_WINDOW=1)
      size="$PILL"; done_line="" ;;
    # No SOKKI_TEST_AUTO: test mode starts a dictation by itself.
    dictation) env=(--env SOKKI_TEST_PILL=1 --env SOKKI_TEST_WINDOW=1)
      size="$DICTATION"; done_line="" ;;
    *) echo "unknown case $c" >&2; exit 2 ;;
  esac
  case "$c" in
    dictation) told="Floating window recording_overlay: a click leaves" ;;
    pill) told="Floating window meeting_indicator: a click leaves" ;;
  esac
  start=$(wc -l < "$LOG")
  front_before="$(front_app)"
  open_app -g --env SOKKI_TEST_MIC="$WORK/mic.wav" "${env[@]}" -a "$TESTAPP"
  : > "$WORK/windows.txt"
  stole=0
  finished=0
  END=$(( $(date +%s) + 60 ))
  while (( $(date +%s) < END )); do
    sleep 0.3
    pid="$(test_pids | head -1)"
    [[ -n "$pid" ]] && "$TAGS" "$pid" >> "$WORK/windows.txt"
    [[ "$(front_app)" == "$ID" ]] && stole=1
    if [[ -n "$done_line" ]]; then
      log_since | grep -q "$done_line" && { finished=1; break; }
    elif grep -qE " $size " "$WORK/windows.txt" && log_since | grep -q "$told"; then
      # A pill stays while it records: seen for 3 s is enough.
      sleep 3
      "$TAGS" "$pid" >> "$WORK/windows.txt"
      [[ -n "$(test_pids)" ]] && finished=1
      break
    fi
  done
  quit_test_app
  echo "== $c"
  # Floating windows only (the main window, layer 0, may activate Sokki), and
  # only while ordered in: nothing can click a hidden one. For each window the
  # last look counts (a pill is tagged just after it shows).
  floating="$(grep -v -e " layer=0 " -e " 0x0 " "$WORK/windows.txt" | grep " onscreen=true " \
    | awk '{ id=$2; $1=$2=""; sub(/^ +/, ""); sub(/ onscreen=true/, ""); last[id]=$0 }
           END { for (i in last) print last[i] }' | sort -u || true)"
  echo "$floating" | sed 's/^/   /'
  ok=1
  echo "$floating" | grep -qE "^$size " || { echo "   no $c window seen"; ok=0; }
  echo "$floating" | grep -q "prevents_activation=false" && { echo "   a click would bring Sokki forward"; ok=0; }
  (( stole )) && { echo "   the test app became the frontmost app"; ok=0; }
  (( finished )) || { echo "   the case did not run to its end (crashed?)"; ok=0; }
  log_since | grep -q "the tag didn't stick" && { echo "   Sokki's own check: the tag didn't stick"; ok=0; }
  echo "   front before: $front_before"
  if (( ok )); then
    echo "   ok"
  else
    echo "   every window seen:"
    sed 's/^window //' "$WORK/windows.txt" | sort | uniq -c | sed 's/^/     /'
    echo "   FAILED"; FAILED=1
  fi
done
sleep 40
new="$(comm -13 <(echo "$crashes_before") <(crashes))"
if [[ -n "$new" ]]; then
  echo "== crash reports of the test app during this run"
  echo "$new" | sed 's/^/   /'
  FAILED=1
fi
exit $FAILED
