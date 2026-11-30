#!/bin/bash
# The coach end to end in a test app, without a person and without tokens:
# a made-up call (macOS voices: "Ich" on the microphone, another voice on
# the call), processed by the test app with the summary and the coach on a
# fake Claude Code CLI (scripts/fake-llm-cli: for the coach's prompt it
# quotes the first words of turns 1 and 2 and adds one made-up quote that
# must be dropped). Then checks coach.jsonl, the index, and `sokki coach
# run` through the socket.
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
wav Anna mic "Hallo zusammen, heute planen wir die Herbstaktion für den Laden. [[slnc 7000]] Das mache ich selbst, ich habe ja eh den Kontakt zur Druckerei. [[slnc 6000]]"
wav "Flo (German (Germany))" system "[[slnc 5000]] Wer kümmert sich um die Druckerei und um die Dateien für die Plakate? [[slnc 6500]] Gut, und was brauchst du von mir für die Fotos?"
LEN=$(afinfo "$S/system.wav" | awk '/estimated duration/ {print $3}')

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
grep -E "Coach:" "$LOG" | tail -4 | sed 's/^/        /'
quit

echo
if (( fails == 0 )); then echo "PASS"; else echo "$fails FAILED"; exit 1; fi
