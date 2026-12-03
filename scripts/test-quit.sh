#!/bin/bash
# Quitting never crashes (KNOWN_ISSUES X25, src-tauri/src/quit.rs), tested in
# the test app without a person and without a window.
#
# Part 1, the quit loop: starts the test app N times with the auto-meeting
# listener on (a made-up voice on the test microphone, another made-up voice
# as the known one, so the speaker model runs), waits a few seconds, and
# quits it the way macOS does at Quit and at an update restart (the Quit
# AppleEvent). Counts the crash reports macOS writes for the test app.
# Part 2, a recording at quit: records a test meeting, quits 15 s into it,
# and checks the meeting was kept for processing at the next launch.
#
#   scripts/test-dictation.sh --build    # build the test app first
#   scripts/test-quit.sh [runs]          # default 20 runs
#   PLAIN_EXIT=1 scripts/test-quit.sh    # the old way out (exit()), to see the aborts
#   TEST_ID=… TEST_NAME=… scripts/test-quit.sh   # another test app
#
# Exit code 0 when no run left a crash report and the recording was kept.
# Made-up audio only (macOS `say`). Never touches Robin's Sokki.
set -euo pipefail

RUNS="${1:-20}"
ID="${TEST_ID:-org.sokki.test}"
NAME="${TEST_NAME:-Sokki Test}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REPORTS="$HOME/Library/Logs/DiagnosticReports"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"

[[ -d "$TESTAPP" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }
APP_ID="$(defaults read "$TESTAPP/Contents/Info" CFBundleIdentifier)"
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then
  echo "The test app still contains tccutil; rebuild it from current meetings." >&2
  exit 1
fi
REAL_INDEX="$HOME/Library/Application Support/$REAL_ID/meetings/index.json"
if [[ -f "$REAL_INDEX" ]] && jq -e '[(if type == "array" then . else (.meetings // []) end)[]
    | select(.status.kind == "recording" or .status.kind == "processing")] | length > 0' \
    "$REAL_INDEX" >/dev/null 2>&1; then
  echo "A meeting of Robin's is recording or processing; try again later." >&2
  exit 1
fi

running() { pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null; }
# The Quit AppleEvent, sent only to a running test app (a quit sent to a
# stopped one started it once, 2026-11-19). Waits up to 20 s for the exit.
quit_app() {
  running || return 0
  osascript -e "tell application id \"$APP_ID\" to quit" >/dev/null 2>&1 || true
  for _ in $(seq 1 40); do
    running || return 0
    sleep 0.5
  done
  echo "  did not quit in 20 s; killing it" >&2
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
  return 1
}
# Crash reports of the test app (matched by its bundle id in the header).
reports() {
  grep -l "\"bundleID\":\"$APP_ID\"" "$REPORTS"/*.ips 2>/dev/null | sort || true
}

WORK="$(mktemp -d)"
trap 'quit_app || true; rm -rf "$WORK"' EXIT
voice() { # text voice out.wav
  say -v "$2" -o "$WORK/v.aiff" "$1"
  ffmpeg -loglevel error -y -i "$WORK/v.aiff" -ar 16000 -ac 1 -c:a pcm_s16le "$3"
}
TALK="Wir sprechen kurz über den Plan für die nächste Woche. Die Druckerei braucht die Dateien bis Freitag, und der Flyer ist noch nicht fertig. Kannst du das übernehmen? Ja, das mache ich gleich morgen früh."
voice "$TALK $TALK $TALK" Anna "$WORK/mic.wav"
voice "Hallo, ich bin der bekannte Sprecher und rede nur kurz." "Eddy (German (Germany))" "$WORK/known.wav"
ffmpeg -loglevel error -y -f lavfi -i anullsrc=r=16000:cl=mono -t 1 -c:a pcm_s16le "$WORK/system.wav"

mkdir -p "$DATA"
jq --arg notes "$WORK/notes" '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = true
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.correction_enabled = false
  | .settings.meetings.summary_enabled = false
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.chat_notice_enabled = false
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.notes_dir = $notes' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"

# The speaker models, hard-linked (not copied) from the installed Sokki, so
# the listener's speaker check runs its C++ code (onnxruntime).
REAL_MODELS="$HOME/Library/Application Support/$REAL_ID/meeting-models"
mkdir -p "$DATA/meeting-models"
for f in "$REAL_MODELS"/*.onnx; do
  [[ -f "$f" && ! -f "$DATA/meeting-models/$(basename "$f")" ]] && ln "$f" "$DATA/meeting-models/"
done
ls "$DATA/meeting-models/"*.onnx >/dev/null 2>&1 || echo "No speaker model; the speaker check won't run" >&2

quit_app || true
BEFORE="$(reports)"
PLAIN=()
[[ -z "${PLAIN_EXIT:-}" ]] || PLAIN=(--env SOKKI_TEST_PLAIN_EXIT=1)

echo "Quit loop: $RUNS runs${PLAIN_EXIT:+ (old exit path)}…"
clean=0
for i in $(seq 1 "$RUNS"); do
  rm -rf "$DATA/meetings"
  open -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_MIC_CONTINUE=1 \
    --env SOKKI_TEST_SYSTEM="$WORK/system.wav" --env SOKKI_TEST_AUTO_KNOWN="$WORK/known.wav" \
    ${PLAIN[@]+"${PLAIN[@]}"} -a "$TESTAPP"
  # The quit lands 12–16 s after the listener opened: during the first
  # speaker check (about 14 s in, 0.7 s long), where the 3 Dec crash was.
  LINES=$(wc -l < "$LOG" 2>/dev/null || echo 0)
  for _ in $(seq 1 100); do
    tail -n +"$((LINES + 1))" "$LOG" 2>/dev/null | grep -q "Auto meeting: listening" && break
    sleep 0.2
  done
  sleep "$(printf '12.%d' $((RANDOM % 10)))"
  sleep "$(printf '0.%d' $((RANDOM % 10)))"
  sleep $((RANDOM % 4))
  quit_app || true
  sleep 2
  if tail -n +"$((LINES + 1))" "$LOG" | grep -q "Quit: everything saved"; then clean=$((clean + 1)); fi
done
# macOS writes a report a few seconds after the crash.
sleep 10
NEW="$(comm -13 <(echo "$BEFORE") <(reports) | grep . || true)"
CRASHES=$(echo -n "$NEW" | grep -c . || true)
echo "Runs: $RUNS, left through the clean path: $clean, crash reports: $CRASHES"
for f in $NEW; do
  python3 -I - "$f" <<'EOF'
import json, sys
text = open(sys.argv[1]).read()
body = json.loads(text.split("\n", 1)[1])
names = [t.get("name", "") for t in body["threads"]]
crashed = [n for t, n in zip(body["threads"], names) if t.get("triggered")]
print(f"  {sys.argv[1].rsplit('/', 1)[-1]}: {body['exception'].get('type')} {body['exception'].get('signal')}, thread {crashed}")
EOF
done

echo "Recording at quit…"
rm -rf "$DATA/meetings"
open -g --env SOKKI_TEST_MIC="$WORK/mic.wav" --env SOKKI_TEST_SYSTEM="$WORK/system.wav" \
  --env SOKKI_TEST_MEETING=1 --env SOKKI_TEST_HOLD_S=600 ${PLAIN[@]+"${PLAIN[@]}"} -a "$TESTAPP"
for _ in $(seq 1 60); do
  sleep 1
  tail -n 300 "$LOG" | grep -q "Test mode: meeting starts" && break
done
sleep 15
quit_app || true
sleep 1
KEPT=$(jq -c '[(if type == "array" then . else (.meetings // []) end)[]
  | {status: .status.kind, error: .status.error, duration_s, tracks}]' "$DATA/meetings/index.json" 2>/dev/null || echo "[]")
echo "Meetings after the quit: $KEPT"
MIC_OK=0
[[ -z "$(find "$DATA/meetings" -name 'mic*' -size +100k 2>/dev/null)" ]] || MIC_OK=1
tail -n 300 "$LOG" | grep -E "finalized at quit|Quit:" || true
rm -rf "$DATA/meetings"

ok=1
[[ "$CRASHES" -eq 0 ]] || ok=0
echo "$KEPT" | jq -e 'length == 1 and .[0].duration_s > 5 and (.[0].tracks | length) >= 1' >/dev/null || ok=0
[[ "$MIC_OK" -eq 1 ]] || { echo "No microphone audio found for the kept meeting"; ok=0; }
if [[ "$ok" -eq 1 ]]; then echo "PASS"; exit 0; else echo "FAIL"; exit 1; fi
