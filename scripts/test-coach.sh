#!/bin/bash
# The coach end to end in a test app, without a person and without tokens:
# a made-up call (macOS voices: "Ich" on the microphone, another voice on
# the call), processed by the test app with the summary and the coach on a
# fake Claude Code CLI (scripts/fake-llm-cli: for the coach's prompt it
# quotes the first words of turns 1 and 2 and adds one made-up quote that
# must be dropped). Then checks coach.jsonl, the index, `sokki coach run`
# through the socket, and the two pages "Wer du bist" and "Diese Woche"
# (`sokki coach profile [--week]`: the fake answers with HTML holding a
# real and a made-up quote, a script, "read more" links and a Claude chip;
# in the window, a click on them is logged, not opened, in test mode).
#
#   TEST_ID=org.sokki.test.coach "TEST_NAME=Sokki Test Coach" scripts/test-dictation.sh --build   # once
#   scripts/test-coach.sh
#
# Its own test app and data folder. Started only with `open -g` (through
# scripts/test-meeting.sh, then once more for the CLI); quit by a signal to
# its own path. Never touches the installed Sokki or its data.
set -uo pipefail
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
W="$(cd "$(dirname "$0")/.." && pwd)"
export TEST_ID="${TEST_ID:-org.sokki.test.coach}"
export TEST_NAME="${TEST_NAME:-Sokki Test Coach}"
TESTAPP="$HOME/Applications/$TEST_NAME.app"
DATA="$HOME/Library/Application Support/$TEST_ID"
LOG="$HOME/Library/Logs/$TEST_ID/sokki.log"
[[ -d "$TESTAPP" ]] || { echo "No test app; build it first (see the top of this file)" >&2; exit 1; }
S="$(mktemp -d)"
quit() { pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true; }
trap 'quit; rm -rf "$S"' EXIT
fails=0
ok() { echo "  ok    $*"; }
bad() { echo "  FAIL  $*"; fails=$((fails + 1)); }

CLI="$W/target/cli/debug/sokki"
(cd "$W/crates/sokki" && CARGO_TARGET_DIR="$W/target/cli" cargo build -q) || { echo "can't build the CLI"; exit 1; }
mkdir -p "$S/cli" "$S/notes"
cp "$W/scripts/fake-llm-cli" "$S/cli/claude"
chmod +x "$S/cli/claude"

# A made-up planning call, four turns.
wav() { say -v "$1" -o "$S/$2.aiff" "$3" && afconvert -f WAVE -d LEI16@16000 -c 1 "$S/$2.aiff" "$S/$2.wav"; }
# After the call's four turns "Ich" talks on, so the profile (step 3) has
# the 300 words of the person it needs.
LONG="Also, ich fasse kurz zusammen, wie ich mir den Ablauf vorstelle. Zuerst klären wir bis Mittwoch die Motive für die Plakate, dann schicke ich die Dateien an die Druckerei, und am Freitag holen wir die Plakate ab. Für die Fotos nehmen wir die Bilder aus dem Sommer, die sind hell und freundlich, und das passt gut zum Herbst, finde ich. Den Text für das Schaufenster schreibe ich am Dienstag, dann kannst du ihn am Mittwoch lesen und mir sagen, was dir fehlt. Ich glaube, wir sollten diesmal weniger Rabatt geben und dafür mehr erzählen, warum die Sachen gut sind. Beim letzten Mal haben wir sehr viel über den Preis gesprochen und sehr wenig über die Qualität, und das war im Nachhinein schade. Außerdem möchte ich die Kundenkarte wieder einführen, weil viele danach gefragt haben. Die Karte ist einfach, sie kostet fast nichts, und die Leute kommen öfter wieder. Was ich noch nicht weiß, ist, wer am Samstag im Laden steht, wenn die Aktion beginnt. Ich kann vormittags, aber nachmittags habe ich einen anderen Termin. Vielleicht können wir das morgen noch einmal kurz besprechen. Dann zum Budget: Wir haben ungefähr so viel wie im letzten Jahr, und ich würde den größten Teil in die Plakate und in die Fotos stecken. Für Anzeigen im Netz würde ich dieses Mal nur wenig ausgeben, weil die beim letzten Mal kaum etwas gebracht haben. Lieber sprechen wir die Nachbarschaft direkt an, mit Flyern und mit einem kleinen Fest vor dem Laden. Ich mache dafür eine Liste mit allem, was wir brauchen, und schicke sie heute Abend herum. Wenn jemand etwas ergänzen will, schreibt es einfach dazu. Ich denke, so kommen wir gut durch die nächsten zwei Wochen, und am Ende schauen wir gemeinsam, was funktioniert hat und was wir beim nächsten Mal anders machen wollen. Eine Sache noch: Ich würde gern ausprobieren, ob wir die Plakate dieses Mal auf Recyclingpapier drucken. Das kostet kaum mehr, und es passt zu dem, was wir den Leuten erzählen wollen. Gut, dann wäre das von meiner Seite alles für heute, danke euch."
wav Anna mic "Hallo zusammen, heute planen wir die Herbstaktion für den Laden. [[slnc 7000]] Das mache ich selbst, ich habe ja eh den Kontakt zur Druckerei. [[slnc 6000]] $LONG"
wav "Flo (German (Germany))" system "[[slnc 5000]] Wer kümmert sich um die Druckerei und um die Dateien für die Plakate? [[slnc 6500]] Gut, und was brauchst du von mir für die Fotos?"
LEN=$( (afinfo "$S/system.wav"; afinfo "$S/mic.wav") | awk '/estimated duration/ {if ($3 > m) m = $3} END {print m}')

echo "1. A made-up call, processed with the summary and the coach (fake CLI)"
NOTES_DIR="$S/notes" LLM_PROVIDER=claude_cli CLI_PATH="$S/cli/claude" COACH=1 \
  "$W/scripts/test-meeting.sh" "$S/mic.wav" "$S/system.wav" "$(echo "$LEN + 1" | bc)" > "$S/meeting.txt" 2>&1
grep -E "New note|Coach|Summary by|ERROR" "$S/meeting.txt" | sed 's/^/        /' | head -20
DIR="$(ls -td "$DATA/meetings"/meeting-*/ 2>/dev/null | head -1)"
MID="$(basename "${DIR%/}")"
FILE="$DIR/coach.jsonl"
NOTE="$(ls -t "$S/notes"/*.md 2>/dev/null | head -1)"
if [[ -f "$FILE" ]]; then ok "coach.jsonl written for $MID ($(wc -l < "$FILE" | tr -d ' ') marks)"; else bad "no coach.jsonl in ${DIR:-the meetings folder}"; fi
grep -q "niemand gesagt" "$FILE" 2>/dev/null && bad "the made-up quote was kept" || ok "the made-up quote was dropped"
grep -qE "Coach: meeting $MID read in .*: [1-9][0-9]* marks kept, 3 proposed, 1 dropped \(1 quote not found" "$S/meeting.txt" \
  && ok "log: marks kept, 3 proposed, 1 dropped (quote not found)" || bad "no 'Coach: meeting … read' line with 1 dropped"
# Every kept quote is in the note's transcript, word for word.
python3 -I - "$FILE" "$NOTE" <<'PY' && ok "every kept quote is in the transcript" || bad "a kept quote is not in the transcript"
import json, re, sys
norm = lambda s: " ".join(re.sub(r"[^\w]+", " ", s.lower()).split())
note = norm(open(sys.argv[2]).read())
marks = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
sys.exit(0 if marks and all(norm(m["quote"]) in note for m in marks) else 1)
PY
N_FILE=$(grep -c . "$FILE" 2>/dev/null || echo 0)
N_INDEX=$(sqlite3 -readonly "$DATA/index.sqlite" "SELECT count(*) FROM coach_marks WHERE source_id = 'm:$MID'" 2>/dev/null || echo -1)
[[ "$N_INDEX" == "$N_FILE" ]] && ok "index: $N_INDEX coach_marks" || bad "index has $N_INDEX coach_marks, the file $N_FILE"

echo "2. sokki coach run through the socket (the app idle in test mode)"
export SOKKI_DATA_DIR="$DATA"
unset SOKKI_SOCKET SOKKI_SCOPE SOKKI_HOOK SOKKI_APP_DATA
say -o "$S/quiet.aiff" "[[slnc 1000]]" && afconvert -f WAVE -d LEI16@16000 -c 1 "$S/quiet.aiff" "$S/quiet.wav"
open -g --env SOKKI_TEST_MIC="$S/quiet.wav" --env SOKKI_TEST_AUTO=1 -a "$TESTAPP"
for _ in $(seq 1 60); do "$CLI" status >/dev/null 2>&1 && break; sleep 0.5; done
OUT=$("$CLI" coach run "$MID" 2>&1)
echo "$OUT" | grep -q "read before" && ok "a read meeting is not read again" || bad "coach run without --again: $OUT"
OUT=$("$CLI" coach run "$MID" --again --json 2>&1)
echo "$OUT" | jq -e '.meetings == 1 and .dropped == 1 and .marks >= 1' >/dev/null \
  && ok "coach run --again: $OUT" || bad "coach run --again: $OUT"
rm -f "$FILE"
OUT=$("$CLI" coach run --all 2>&1)
echo "$OUT" | grep -qE "^Coach: 1 meeting read" && ok "coach run --all: $(echo "$OUT" | head -1)" || bad "coach run --all: $OUT"
[[ -f "$FILE" ]] && ok "coach.jsonl written again" || bad "coach run --all wrote no coach.jsonl"
N=$("$CLI" sql "SELECT count(*) FROM coach_marks" 2>/dev/null | tail -1)
[[ "$N" == "$(grep -c . "$FILE")" ]] && ok "sokki sql: $N coach_marks" || bad "sokki sql says $N coach_marks"
OFF=$("$CLI" config meetings.coach_enabled 2>&1)
[[ "$OFF" == "true" ]] && ok "sokki config meetings.coach_enabled → true" || bad "sokki config meetings.coach_enabled → $OFF"
"$CLI" config meetings.coach_enabled false >/dev/null 2>&1
sleep 2
OUT=$("$CLI" coach run "$MID" --again 2>&1)
echo "$OUT" | grep -q "coach is off" && ok "off: $OUT" || bad "coach run while off: $OUT"
"$CLI" config meetings.coach_enabled true >/dev/null 2>&1
sleep 2
grep -E "Coach:" "$LOG" | tail -4 | sed 's/^/        /'

echo "3. The pages: sokki coach profile [--week] (fake CLI: one real quote, one made up, a script)"
PDIR="$DATA/coach/profiles/me"
WDIR="$DATA/coach/profiles/me-week"
rm -rf "$DATA/coach/profiles"
OUT=$("$CLI" coach profile --json 2>&1)
echo "$OUT" | jq -e '.fresh == true and .meetings == 1 and .cites_kept == 1 and .cites_unverified == 1' >/dev/null \
  && ok "written now: 1 meeting, 1 quote kept, 1 made-up quote marked" || bad "coach profile: $OUT"
HTML=$(echo "$OUT" | jq -r '.html // ""')
# Anything goes since 2 Dec 2026: the model's HTML is stored as written;
# the app's sandboxed frame is the boundary (test-profile-sandbox.sh).
echo "$HTML" | grep -q "<script>alert(2)</script>" \
  && ok "stored HTML is the model's, script and all (nothing cleaned)" || bad "the stored profile was changed: $HTML"
echo "$HTML" | grep -q 'data-cite="'"$MID"'@' && echo "$HTML" | grep -q 'data-label="' \
  && ok "the real quote is a citation with its meeting's label" || bad "no checked citation in: $HTML"
echo "$HTML" | grep -q '<span data-unverified="">Das hat hier niemand gesagt</span>' \
  && ok "the made-up quote is marked, not a link" || bad "the made-up quote: $HTML"
[[ $(ls "$PDIR"/*.json 2>/dev/null | wc -l | tr -d ' ') == 1 ]] && ok "one version on disk" || bad "versions on disk: $(ls "$PDIR" 2>&1)"
echo "$HTML" | grep -q "Dein Job, geraten" && echo "$HTML" | grep -q 'data-saw="[^"]*by_hour' \
  && ok "\"Wer du bist\": the model got the lasting numbers (by_hour)" || bad "Wer du bist without its numbers: $(echo "$HTML" | grep -o 'data-saw="[^"]*"')"
jq -e '.kind == "who" and .edition == 2 and (.numbers.usual.meetings >= 1)' "$(ls "$PDIR"/*.json | tail -1)" >/dev/null \
  && ok "stored: kind who, edition 2, the numbers counted on the Mac" || bad "stored who page: $(jq -c '{kind, edition, numbers}' "$(ls "$PDIR"/*.json | tail -1)" 2>&1 | head -c 300)"
OUT=$("$CLI" coach profile --json 2>&1)
echo "$OUT" | jq -e '.fresh == false' >/dev/null && ok "within four weeks: the newest, not a new one" || bad "second call: $OUT"
# Due as well, so the app may already be writing it in the background
# (the hidden window asks for the pages): the CLI waits for that one
# instead of writing a second (fresh false then); one version either way.
OUT=$("$CLI" coach profile --week --json 2>&1)
echo "$OUT" | jq -e '.meetings == 1 and .cites_kept == 1 and .cites_unverified == 1' >/dev/null \
  && ok "\"Diese Woche\" written (fresh: $(echo "$OUT" | jq -r .fresh)): the meeting of this week, quotes checked" || bad "coach profile --week: $OUT"
WHTML=$(echo "$OUT" | jq -r '.html // ""')
echo "$WHTML" | grep -q "Diese Woche ausprobieren" && echo "$WHTML" | grep -q 'data-saw="week usual' \
  && ok "\"Diese Woche\": the model got the week against the usual" || bad "the week page: $(echo "$WHTML" | grep -o 'data-saw="[^"]*"')"
[[ $(ls "$WDIR"/*.json 2>/dev/null | wc -l | tr -d ' ') == 1 && $(ls "$PDIR"/*.json | wc -l | tr -d ' ') == 1 ]] \
  && ok "its own folder (me-week), \"Wer du bist\" untouched" || bad "folders: $(ls "$PDIR" "$WDIR" 2>&1)"
OUT=$("$CLI" coach profile --week --json 2>&1)
echo "$OUT" | jq -e '.fresh == false' >/dev/null && ok "until Monday: the newest week, not a new one" || bad "second --week call: $OUT"
echo "Drei Sätze über die Woche, eigener Wochenprompt." | "$CLI" coach prompt --week --set >/dev/null 2>&1
sleep 2
# `sokki config` prints JSON.
[[ "$("$CLI" config meetings.coach_week_prompt 2>&1)" == '"Drei Sätze über die Woche, eigener Wochenprompt."' ]] \
  && ok "sokki coach prompt --week --set: saved as the week's prompt" || bad "week prompt: $("$CLI" config meetings.coach_week_prompt 2>&1)"
[[ "$("$CLI" config meetings.coach_profile_prompt 2>&1)" == '""' ]] && ok "\"Wer du bist\" keeps Sokki's prompt" || bad "the who prompt changed too: $("$CLI" config meetings.coach_profile_prompt 2>&1)"
OUT=$("$CLI" coach profile --week --again 2>&1)
echo "$OUT" | grep -q "written now" && grep -q "eigener Wochenprompt" "$S/cli/calls.log" \
  && ok "--week --again with the own week prompt" || bad "--week --again: $OUT"
"$CLI" coach prompt --week --reset >/dev/null 2>&1
sleep 2
"$CLI" config meetings.coach_profile_prompt "Eigener Prompt: schreib kurz." >/dev/null 2>&1
sleep 2
OUT=$("$CLI" coach profile --again 2>&1)
echo "$OUT" | grep -q "written now" && ok "--again: $(echo "$OUT" | head -1)" || bad "--again: $OUT"
[[ $(ls "$PDIR"/*.json 2>/dev/null | wc -l | tr -d ' ') == 2 ]] && ok "the older version is kept" || bad "versions on disk: $(ls "$PDIR" 2>&1)"
jq -e '.own_prompt == true' "$(ls "$PDIR"/*.json | tail -1)" >/dev/null && ok "the own prompt was used" || bad "own_prompt not set"
grep -q "Eigener Prompt: schreib kurz." "$S/cli/calls.log" && ok "the fake CLI got the own prompt" || bad "the own prompt never reached the CLI"
"$CLI" config meetings.coach_profile_prompt "" >/dev/null 2>&1
"$CLI" config meetings.coach_enabled false >/dev/null 2>&1
sleep 2
OUT=$("$CLI" coach profile --again 2>&1)
echo "$OUT" | grep -q "coach is off" && ok "off: $OUT" || bad "coach profile while off: $OUT"
"$CLI" config meetings.coach_enabled true >/dev/null 2>&1
grep -E "Coach: profile" "$LOG" | tail -2 | sed 's/^/        /'
quit

echo "4. The profile in the real window (off-screen, Accessibility only: no mouse, no keys)"
# The app of step 3 has to be gone, or pgrep finds it on its way out.
for _ in $(seq 1 40); do pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || break; sleep 0.5; done
AX="$S/ax"
if grep -A1 ScreenIsLocked <<<"$(ioreg -n Root -d1 -a 2>/dev/null)" | grep -q true; then
  echo "  SKIP  the screen is locked; Accessibility shows no windows then"
elif ! swiftc -O -o "$AX" "$W/scripts/night/ax.swift" 2>/dev/null; then
  bad "could not build the Accessibility helper"
else
  open -g --env SOKKI_TEST_MIC="$S/quiet.wav" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
  for _ in $(seq 1 40); do pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null && break; sleep 0.5; done
  PID=$(pgrep -f "^$TESTAPP/Contents/MacOS/" | head -1)
  "$AX" "$PID" press "Coach" 20 && ok "Coach opened" || bad "no Coach in the window"
  # The test app's language may be German or English.
  { "$AX" "$PID" wait "Wer du bist" 20 || "$AX" "$PID" wait "Who you are" 2; } && ok "\"Wer du bist\" is the first thing shown" || bad "no \"Wer du bist\""
  "$AX" "$PID" wait "Kurz gesagt" 10 && ok "the model's HTML is rendered (its heading reads \"Kurz gesagt\")" || bad "the fragment is not shown"
  "$AX" "$PID" wait "Das hat hier niemand gesagt" 5 && ok "the made-up quote shows as text" || bad "the made-up quote is missing"
  DUMP=$("$AX" "$PID" dump 2>/dev/null)
  # Its script ran in the frame only: no alert (no allow-modals), the app's
  # page is still there.
  echo "$DUMP" | grep -qE "alert\(" && bad "script text in the window: $(echo "$DUMP" | grep -E "alert" | head -3)" || ok "the profile's script shows no text and no dialog"
  "$AX" "$PID" wait "Wer du bist" 2 || "$AX" "$PID" wait "Who you are" 2 && ok "the app's page is still shown" || bad "the app's page is gone"
  # "Read more" and the Claude chip: the frame asks, Rust checks and (in
  # test mode) only logs. Two seconds apart: one open at a time.
  : > "$S/opened"
  N0=$(wc -l < "$LOG")
  "$AX" "$PID" press "Mehr zu Big Five" 5 && sleep 2.3
  "$AX" "$PID" press "Mehr woanders" 5 && sleep 2.3
  "$AX" "$PID" press "Frag Claude" 5 && sleep 1
  tail -n +"$((N0 + 1))" "$LOG" | grep -E "Coach: (opening|asking|a page|a link|a question)" > "$S/opened"
  sed 's/^/        /' "$S/opened"
  grep -q "Coach: opening a page's link to de.wikipedia.org" "$S/opened" && ok "a \"read more\" link to Wikipedia: opened" || bad "the Wikipedia link wasn't opened"
  grep -q "evil.example.*refused" "$S/opened" && ! grep -q "opening a page's link to evil" "$S/opened" \
    && ok "a link elsewhere: refused" || bad "the link to evil.example wasn't refused"
  grep -qE "Coach: asking claude \(46 characters\)" "$S/opened" && ok "the Claude chip: a new chat with its question (46 characters, entities read as the page shows them)" || bad "the Claude chip didn't ask"
  Q=$(jq -r '.html' "$(ls "$PDIR"/*.json | head -1)" | sed -n 's/.*data-label="[^"]*">\([^<]*\)<\/a>.*/\1/p' | head -1)
  if [[ -n "$Q" ]] && "$AX" "$PID" press "$Q*" 5; then
    "$AX" "$PID" wait "Fake meeting about the test" 10 && ok "a click on the quote opens its meeting" || bad "the quote didn't open the meeting"
  else
    bad "no clickable quote \"$Q\" in the window"
  fi
  "$AX" "$PID" press "Coach" 10
  if "$AX" "$PID" press "Diese Woche*" 5 2>/dev/null || "$AX" "$PID" press "This week*" 5; then
    "$AX" "$PID" wait "Diese Woche ausprobieren" 10 && ok "\"Diese Woche\": its page shows" || bad "the week page doesn't show"
  else
    bad "no \"Diese Woche\" in the Coach's list"
  fi
  quit
fi

echo
if (( fails == 0 )); then echo "PASS"; else echo "$fails FAILED"; exit 1; fi
