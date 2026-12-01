#!/bin/bash
# The word judge end to end in a test app (src-tauri/src/word_judge.rs), without a
# keyboard, a person or tokens: made-up words go in as autocorrect reports them (the
# test-only `word_typed` request on the app's socket), the judge waits for the pause
# and asks a fake Claude Code CLI (scripts/fake-llm-cli), and the answers must become
# rules: a typo fix, a Wörterbuch word, nothing for an untrusted or unsure answer.
# Words only the case of a known word ("interesse") and known words never reach the
# judge. The log must never name a word.
#
#   TEST_ID=org.sokki.test.judge TEST_NAME="Sokki Test Judge" scripts/test-dictation.sh --build
#   scripts/test-word-judge.sh
#
# Safety as in test-dictation.sh: `open -g` only, its own data folder, nothing touches
# Robin's Sokki; test mode never teaches the real Mac's spell checker.
set -uo pipefail

W="$(cd "$(dirname "$0")/.." && pwd)"
ID="${TEST_ID:-org.sokki.test.judge}"
NAME="${TEST_NAME:-Sokki Test Judge}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"
SOCK="$DATA/sokki.sock"

quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

[[ -d "$TESTAPP" ]] || { echo "No test app; run: TEST_ID=$ID TEST_NAME=\"$NAME\" scripts/test-dictation.sh --build" >&2; exit 1; }
WORK="$(mktemp -d)"
trap 'quit_test_app; rm -rf "$WORK"' EXIT
say -v Anna -o "$WORK/say.aiff" "[[slnc 1000]]"
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/say.aiff" "$WORK/say.wav"
mkdir -p "$WORK/cli"
cp "$W/scripts/fake-llm-cli" "$WORK/cli/claude"
chmod +x "$WORK/cli/claude"
export FAKE_CLI_LOG="$WORK/cli/calls.log"

quit_test_app
sleep 1
mkdir -p "$DATA"
rm -f "$DATA/word_judge.jsonl" "$DATA/dictionary_declined_words.txt"
jq --arg cli "$WORK/cli/claude" '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.autocorrect_add_words = true
  | .settings.spoken_languages = ["en", "de"]
  | .settings.typo_fixes = []
  | .settings.vocabulary_learned = []
  | .settings.vocabulary_rejected = []
  | .settings.custom_words = []
  | .settings.abbreviations = []
  | .settings.meetings.glossary = ["Brannwick"]
  | .settings.meetings.llm_provider = "claude_cli"
  | .settings.meetings.cli_path = $cli
  | .settings.meetings.cli_model = "haiku"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.phone_link_enabled = false' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"

FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
since() { tail -c +"$FROM" "$LOG" 2>/dev/null; }
rm -f "$SOCK"   # a socket file left by the last run answers nothing
open -g --env SOKKI_TEST_MIC="$WORK/say.wav" -a "$TESTAPP"
# ready once the socket answers a status request
for _ in $(seq 1 120); do
  python3 -I - "$SOCK" <<'PY' 2>/dev/null && break
import json, socket, sys
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.sendall(b'{"cmd":"status"}\n')
sys.exit(0 if s.makefile().readline() else 1)
PY
  sleep 0.5
done

typed() {
  python3 -I - "$SOCK" "$1" "$2" <<'PY'
import json, socket, sys
s = socket.socket(socket.AF_UNIX)
s.connect(sys.argv[1])
s.sendall((json.dumps({"cmd": "word_typed", "word": sys.argv[2], "context": sys.argv[3]}) + "\n").encode())
print(s.makefile().readline().strip())
PY
}

fail=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; fail=1; fi; }

T0=$(date +%s)
R=$(typed morgne "Wir sehen uns morgne")
check "the socket takes a typed word in test mode" '[[ "$R" == *"\"ok\":true"* ]]'
typed Quorbitzel "Wir sehen uns morgne bei Quorbitzel" >/dev/null
typed Abstimmugn "Die Abstimmugn" >/dev/null
typed Zelvanno "Frag Zelvanno" >/dev/null
typed interesse "Kein interesse" >/dev/null   # only the case: autocorrect's job
typed Haus "Das Haus" >/dev/null              # a known word
typed Brannwick "Mit Brannwick" >/dev/null    # in the Wörterbuch

# the judge waits for a 30 s pause, then asks
for _ in $(seq 1 90); do
  [[ $(grep -c . "$DATA/word_judge.jsonl" 2>/dev/null || echo 0) -ge 4 ]] && break
  sleep 1
done
echo "     judged after $(( $(date +%s) - T0 )) s"
J="$DATA/word_judge.jsonl"
S="$DATA/settings_store.json"
check "four words judged, once each" '[[ $(grep -c . "$J" 2>/dev/null) -eq 4 ]]'
check "words of one paragraph went in one call (3 calls for 4 words)" \
  '[[ $(grep -c "You check words" "$FAKE_CLI_LOG" 2>/dev/null) -eq 3 ]]'
check "a typo became a typo fix" \
  '[[ "$(jq -r ".settings.typo_fixes[] | select(.typed == \"morgne\") | .fix" "$S")" == morgen ]]'
check "its capital stays in the fix" \
  '[[ "$(jq -r ".settings.typo_fixes[] | select(.typed == \"abstimmugn\") | .fix" "$S")" == Abstimmung ]]'
check "a new word went into the Wörterbuch" \
  'jq -e ".settings.meetings.glossary | index(\"Quorbitzel\")" "$S" >/dev/null'
check "a new word the model spells differently is not trusted" \
  '! jq -e ".settings.meetings.glossary | index(\"Zelvannoq\")" "$S" >/dev/null && grep -q "\"word\":\"Zelvanno\".*\"kind\":\"nothing\"" "$J"'
check "case-only, known and Wörterbuch words never reach the judge" \
  '! grep -qE "\"word\":\"(interesse|Haus|Brannwick)\"" "$J"'
check "the CLI ran without tools, MCP or settings" \
  'grep "You check words" "$FAKE_CLI_LOG" | head -1 | grep -q -- "--tools  --strict-mcp-config --setting-sources "'
check "the pill gets what was learned (hidden in a test app)" \
  'since | grep -q "word judge: pill for 3 learned, shown: false"'
check "the log counts, names no word" \
  'since | grep -q "word judge: 4 words in 3 paragraphs judged" && ! since | grep -qE "morgne|Quorbitzel|Abstimmugn|Zelvanno|interesse"'

# judged once: the same word again doesn't go to the judge again
N=$(grep -c "You check words" "$FAKE_CLI_LOG")
typed morgne "Bis morgne" >/dev/null
sleep 40
check "a judged word is not judged again" '[[ $(grep -c "You check words" "$FAKE_CLI_LOG") -eq $N ]]'
exit $fail
