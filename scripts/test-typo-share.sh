#!/bin/bash
# End-to-end test of "Share my typos" (src-tauri/src/typo_share.rs) without a person.
# A test app built against a local counter (counter/, `wrangler dev --local`) gets made-up typo
# pairs in its own data folder: some that may leave the Mac, a name, the user's own word, a
# sentence as the word before. A minute after start it sends what is due; this checks what the
# local counter stored. Never touches Robin's Sokki or the real counter.
#
# Once (or let this script start the counter):
#   SOKKI_COUNTER_URL=http://localhost:8787 TEST_ID=org.sokki.test.typos \
#     TEST_NAME="Sokki Test Typos" scripts/test-dictation.sh --build
# Then:
#   scripts/test-typo-share.sh
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
ID="${TEST_ID:-org.sokki.test.typos}"
NAME="${TEST_NAME:-Sokki Test Typos}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
SOKKI_SETTINGS="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"
STATE="${STATE:-$(mktemp -d)/wrangler}"
quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}
[[ -d "$TESTAPP" ]] || { echo "No test app at $TESTAPP" >&2; exit 1; }
strings "$TESTAPP/Contents/MacOS/sokki" | grep -c "http://localhost:8787" >/dev/null \
  || { echo "The test app wasn't built with SOKKI_COUNTER_URL=http://localhost:8787" >&2; exit 1; }

WORK="$(mktemp -d)"
COUNTER_PID=""
# the local counter is a tree of processes (npx, wrangler, workerd): all carry this run's folder
cleanup() {
  quit_test_app
  [[ -n "$COUNTER_PID" ]] && kill "$COUNTER_PID" 2>/dev/null
  pkill -f -- "--persist-to $STATE" 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT
if lsof -nP -iTCP:8787 -sTCP:LISTEN >/dev/null 2>&1; then
  echo "FAIL: port 8787 is taken (another local counter?)"; exit 1
fi
# a local counter with its own database
(cd "$REPO/counter" && npx -y wrangler@4 d1 execute verbatim-counter --local --persist-to "$STATE" --file schema.sql >/dev/null)
(cd "$REPO/counter" && npx -y wrangler@4 dev --local --persist-to "$STATE" --port 8787 >"$WORK/counter.log" 2>&1) &
COUNTER_PID=$!
for _ in $(seq 1 60); do curl -sf localhost:8787/total >/dev/null && break; sleep 1; done
curl -sf localhost:8787/total >/dev/null || { echo "FAIL: local counter didn't start"; cat "$WORK/counter.log"; exit 1; }

say -v Anna -o "$WORK/say.aiff" "Kurzer Test."
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/say.aiff" "$WORK/say.wav"
quit_test_app
rm -rf "$DATA"
mkdir -p "$DATA/voice-data"
# the user's languages; a made-up word of their own in the Wörterbuch
jq '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.spoken_languages = ["de", "en"]
  | .settings.custom_words = ["Zorbix"]
  | .settings.meetings.glossary = []
  | .settings.vocabulary_learned = []
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.phone_link_enabled = false' "$SOKKI_SETTINGS" > "$DATA/settings_store.json"
NOW=$(($(date +%s) * 1000))
# made-up pairs: three may leave, three may not
cat > "$DATA/word_judge.jsonl" <<J
{"t":$NOW,"word":"nciht","verdict":"typo","correct":"nicht","action":{"kind":"fix","fix":"nicht"},"from":"mac","before":"das"}
{"t":$NOW,"word":"Tarnsio","verdict":"typo","correct":"Tarnisio","action":{"kind":"fix","fix":"Tarnisio"},"from":"mac"}
{"t":$NOW,"word":"zorbxi","verdict":"typo","correct":"Zorbix","action":{"kind":"fix","fix":"Zorbix"},"from":"mac"}
{"t":$NOW,"word":"wierd","verdict":"misspelling","correct":"weird","action":{"kind":"fix","fix":"weird"},"from":"mac","before":"Lea"}
J
AT="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
cat > "$DATA/autocorrect_fixes.jsonl" <<J
{"at":"$AT","app":"com.example","what":"fixed","typed":"hbae","fix":"habe","ms":20}
{"at":"$AT","app":"com.example","what":"fixed","typed":"teh plan","fix":"the plan works now","ms":20}
J
RAND="$(openssl rand -hex 16)"
echo "{\"typos\": true, \"typos_until\": 0, \"last_typos\": 0, \"install_id\": \"$RAND\"}" > "$DATA/voice-data/config.json"

FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
open -g --env SOKKI_TEST_MIC="$WORK/say.wav" -a "$TESTAPP"
echo "Waiting for the first sync (about 70 s)…"
for _ in $(seq 1 150); do
  tail -c +"$FROM" "$LOG" 2>/dev/null | grep -qE "typo pairs shared|typos not sent" && break
  sleep 1
done
tail -c +"$FROM" "$LOG" | grep -E "Your data" || true
ROWS=""
for _ in 1 2 3 4 5; do
  ROWS="$(cd "$REPO/counter" && npx -y wrangler@4 d1 execute verbatim-counter --local --persist-to "$STATE" --json \
    --command "SELECT typed, meant, kind, source, lang, before FROM typos ORDER BY typed" 2>/dev/null \
    | jq -r '.[0].results[] | [.typed, .meant, .kind, .source, .lang, .before] | @tsv' 2>/dev/null)" || true
  [[ -n "$ROWS" ]] && break
  sleep 3
done
echo "$ROWS"
fail=0
has() { awk -F'\t' -v w="$1" '$1 == w {f = 1} END {exit !f}' <<<"$ROWS"; }
row() { awk -F'\t' -v r="$1" '$0 == r {f = 1} END {exit !f}' <<<"$ROWS"; }
for w in nciht wierd hbae; do has "$w" || { echo "FAIL: missing $w"; fail=1; }; done
for w in Tarnsio zorbxi "teh plan"; do has "$w" && { echo "FAIL: $w left the Mac"; fail=1; }; done
row "$(printf 'nciht\tnicht\tswap\tjudge\tde\tdas')" || { echo "FAIL: nciht row"; fail=1; }
has wierd && ! awk -F'\t' '$1 == "wierd" && $6 != "" {f = 1} END {exit !f}' <<<"$ROWS" \
  || { echo "FAIL: a capitalised word before must not leave"; fail=1; }
[[ $fail == 0 ]] && echo "PASS: 3 pairs shared; a name, an own word, a capitalised word before and a phrase stayed"
exit $fail
