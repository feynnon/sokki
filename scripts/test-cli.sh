#!/bin/bash
# End-to-end test of the `sokki` command line against a test app, without a person: made-up
# meetings and dictations (crates/sokki-index fixtures), the app in headless test mode
# (src-tauri/src/test_mic.rs), then the CLI checks the socket API, the index the app keeps current,
# the pass over older meetings at start (calendar event kept, "Speaker 2" named by a known voice and
# by the guest list, everywhere: note, speakers.json, segments.jsonl, index), a dictation from
# SOKKI_TEST_MIC, and a speaker rename through the socket.
#
#   TEST_ID=org.sokki.testcli "TEST_NAME=Sokki Test CLI" scripts/test-dictation.sh --build   # once
#   scripts/test-cli.sh
#
# Its own test app and data folder (TEST_ID, TEST_NAME as for test-dictation.sh). Started only with
# `open -g`; quit by a signal to its own path. Never touches the installed Sokki or its data.
set -uo pipefail
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
W="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
trap 'rm -rf "$S"' EXIT
CLI="$W/target/cli/debug/sokki"
(cd "$W/crates/sokki" && CARGO_TARGET_DIR="$W/target/cli" cargo build -q) || { echo "can't build the CLI"; exit 1; }
ID="${TEST_ID:-org.sokki.testcli}"
TESTAPP="$HOME/Applications/${TEST_NAME:-Sokki Test CLI}.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL="${SOKKI_SETTINGS:-$HOME/Library/Application Support/$REAL_ID/settings_store.json}"
export SOKKI_DATA_DIR="$DATA"
unset SOKKI_SOCKET SOKKI_SCOPE SOKKI_HOOK SOKKI_APP_DATA
fails=0
ok() { echo "  ok    $*"; }
bad() { echo "  FAIL  $*"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
quit_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 20); do pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0; sleep 0.5; done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

[[ -d "$TESTAPP" ]] || { echo "no test app"; exit 1; }
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then echo "tccutil in the app; stop"; exit 1; fi
if codesign -dv "$TESTAPP" 2>&1 | grep -q "Signature=adhoc"; then echo "ad hoc signed; stop"; exit 1; fi
quit_app

echo "== made-up data in $DATA"
rm -rf "$DATA"
mkdir -p "$DATA"
# A fake Claude Code as the language model (scripts/fake-llm-cli): it writes the context sentences
# for search by meaning ("Testkontext <n>: …") without a model or tokens.
mkdir -p "$S/cli" && cp "$W/scripts/fake-llm-cli" "$S/cli/claude" && chmod +x "$S/cli/claude"
(cd "$W/crates/sokki-index" && CARGO_TARGET_DIR="$W/target/cli" cargo run -q --example make_fixture --features fixtures -- "$DATA")
# The app's settings: the installed Sokki's, minus everything that reaches outside it (as test-dictation.sh),
# plus agent access and a notes folder inside the test data.
jq --arg notes "$DATA/notes" --arg cli "$S/cli/claude" '.settings.onboarding_completed = true
  | .settings.dictation_cleanup_enabled = false
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.overlay_style = "none"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.user_name = "Ich"
  | .settings.meetings.llm_provider = "claude_cli"
  | .settings.meetings.cli_path = $cli
  | .settings.meetings.notes_dir = $notes' "$REAL" > "$DATA/settings_store.json"
say -v Anna -o "$S/dict.aiff" "Bitte die Reisekostenabrechnung bis Donnerstag an die Buchhaltung schicken."
afconvert -f WAVE -d LEI16@16000 -c 1 "$S/dict.aiff" "$S/dict.wav"

echo "== start (open -g, test mode: dictates dict.wav 3 s after launch)"
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
# SOKKI_TEST_SEARCH: the window's search (commands/search.rs) types these, one letter at a time.
open -g --env SOKKI_TEST_MIC="$S/dict.wav" --env SOKKI_TEST_HOLD_S=6 --env SOKKI_TEST_CALENDAR="$DATA/test-calendar.json" --env SOKKI_TEST_SEARCH="Druckerei|Rahmenvertrag" --env SOKKI_TEST_MEANING="Wann endet der Vertrag mit dem Druckdienstleister?" -a "$TESTAPP"
for _ in $(seq 1 60); do [[ -S "$DATA/sokki.sock" ]] && break; sleep 0.5; done
check "the app listens on its socket" '[[ -S "$DATA/sokki.sock" ]]'
check "socket only for this user (0600)" '[[ "$(stat -f %Lp "$DATA/sokki.sock")" == 600 ]]'
"$CLI" events > "$S/events.jsonl" 2>/dev/null &
EVENTS=$!
for _ in $(seq 1 40); do [[ -f "$DATA/index.sqlite" ]] && break; sleep 0.5; done
sleep 1
n=$(sqlite3 "$DATA/index.sqlite" "select count(*) from sources where kind='meeting'" 2>/dev/null || echo 0)
check "the app built the index at start ($n meetings)" '[[ "$n" == 3 ]]'

st=$("$CLI" status --json)
echo "  status: $st" | cut -c1-200
check "status over the socket" 'echo "$st" | jq -e ".ok and .state.meeting.phase == \"idle\"" >/dev/null'
notes=$("$CLI" notes --json)
check "notes over the socket: 3" '[[ "$(echo "$notes" | jq ".notes | length")" == 3 ]]'
sp=$("$CLI" speakers meeting-20261103-100000-001 --json)
check "speakers over the socket" 'echo "$sp" | jq -e ".speakers | map(.name) | index(\"Speaker 3\")" >/dev/null'

echo "== older meetings: calendar event kept, speakers named by a known voice and the guest list"
M1=meeting-20261110-140000-002
M2=meeting-20261117-090000-003
for _ in $(seq 1 60); do tail -c +"$FROM" "$LOG" 2>/dev/null | grep -q "Older meetings:" && break; sleep 0.5; done
pass=$(tail -c +"$FROM" "$LOG" | grep "Older meetings:" | tail -1 | sed 's/.*Older meetings/Older meetings/')
echo "  $pass"
check "the pass ran: 1 event kept, 1 by voice, 1 from the guest list, 2 meetings" 'echo "$pass" | grep -q "1 calendar event(s) kept, speakers named: 1 by voice, 0 from the call app, 1 from the guest list, in 2 meeting(s)"'
check "voice: the note says Lars Probe" 'grep -q "Lars Probe" "$DATA"/notes/*Herbstaktion*.md && ! grep -q "Speaker 2" "$DATA"/notes/*Herbstaktion*.md'
check "voice: speakers.json says Lars Probe" 'jq -e "map(.name) | index(\"Lars Probe\")" "$DATA/meetings/$M1/speakers.json" >/dev/null'
check "voice: segments.jsonl says Lars Probe, speaker id kept (s3)" 'grep "Lars Probe" "$DATA/meetings/$M1/segments.jsonl" | jq -e "select(.speaker_id == \"s3\")" >/dev/null'
check "calendar: event.json kept for the third meeting" 'jq -e ".title == \"Onboarding review\"" "$DATA/meetings/$M2/event.json" >/dev/null'
check "guest list: the note says Pia Probe" 'grep -q "Pia Probe" "$DATA"/notes/*Onboarding*.md'
check "the first meeting's Speaker 3 stays unnamed (no voice, no guest left)" 'grep -q "Speaker 3" "$DATA"/notes/*Rahmenvertrag*.md'
check "backups of the two changed meetings" '[[ "$(ls -d "$DATA"/backups/speaker-names-*/meeting-* 2>/dev/null | wc -l | tr -d " ")" == 2 ]]'
for _ in $(seq 1 20); do
  [[ "$("$CLI" sql "SELECT count(*) FROM meeting_people WHERE speaker IN ('Lars Probe','Pia Probe')" 2>/dev/null | tail -1)" == 2 ]] && break
  sleep 0.5
done
check "index: both new names in meeting_people" '[[ "$("$CLI" sql "SELECT count(*) FROM meeting_people WHERE speaker IN ('"'"'Lars Probe'"'"','"'"'Pia Probe'"'"')" | tail -1)" == 2 ]]'
pia=$("$CLI" sql "SELECT person_id, spoke FROM meeting_invitees WHERE meeting_id = '$M2' AND name = 'Pia Probe'" --json)
check "index: Pia Probe was invited and spoke" 'echo "$pia" | jq -e ".rows[0].spoke == 1 and .rows[0].person_id == \"pia-probe\"" >/dev/null'
check "index: the kept event's title on the meeting" '[[ "$("$CLI" sql "SELECT calendar_title FROM meetings WHERE id = '"'"'$M2'"'"'" | tail -1)" == "Onboarding review" ]]'
check "index: a due date (bis Freitag, 6 Nov)" '"$CLI" tasks --due-by 2026-11-30 --status all --json | jq -e ".results[0].due == \"2026-11-06\"" >/dev/null'

echo "== search in the window (passages, thread, people)"
for _ in $(seq 1 40); do tail -c +"$FROM" "$LOG" 2>/dev/null | grep -q "Test mode, people" && break; sleep 0.5; done
tail -c +"$FROM" "$LOG" | grep -E "Test mode, (search|thread|people)" | sed 's/^.*Test mode/  Test mode/' | cut -c1-200
sl=$(tail -c +"$FROM" "$LOG" | grep -o 'search "Druckerei": [0-9]* passages' | grep -o '[0-9]* passages' | grep -o '[0-9]*')
check "search finds Druckerei (${sl:-0} passages)" '[[ "${sl:-0}" -ge 3 ]]'
mx=$(tail -c +"$FROM" "$LOG" | grep -o 'per keystroke: .*(max [0-9.]* ms)' | grep -o 'max [0-9.]*' | grep -o '[0-9.]*' | sort -n | tail -1)
check "every keystroke's search under 100 ms (max ${mx:-?} ms)" '[[ -n "$mx" ]] && awk -v m="$mx" "BEGIN{exit !(m < 100)}"'
check "the thread of Rahmenvertrag ends in its decision" 'tail -c +"$FROM" "$LOG" | grep -E "thread \"Rahmenvertrag\": [0-9]+ steps" | grep -q "first.*decision"'
check "people for the person filter" 'tail -c +"$FROM" "$LOG" | grep -qE "people for the filter: [1-9]"'

echo "== dictation"
for _ in $(seq 1 120); do
  tail -c +"$FROM" "$LOG" 2>/dev/null | grep -qE "Test mode, (not pasted|edited)" && break
  sleep 0.5
done
tail -c +"$FROM" "$LOG" | grep -E "Test mode|Local API|Index" | cut -c1-160
sleep 2
d=$("$CLI" search Reisekostenabrechnung --kind dictation --json 2>&1)
echo "  search: $(echo "$d" | jq -c '[.results[] | {cite, app, text}]' 2>/dev/null | cut -c1-240)"
check "the new dictation is searchable" '[[ "$(echo "$d" | jq ".results | length")" -ge 1 ]]'
check "it has the app it went into" 'echo "$d" | jq -e ".results[0].app != null" >/dev/null'
check "the event stream saw the dictation listen" 'grep -q "\"dictation\":\"listening\"" "$S/events.jsonl"'
check "the event stream got the hook event dictation.done" 'grep -q "\"event\":\"dictation.done\"" "$S/events.jsonl"'

echo "== rename a speaker through the socket; the app rewrites the note, the index follows"
"$CLI" name meeting-20261103-100000-001 "Speaker 3" "Kim Beispiel" --forget && ok "renamed" || bad "rename"
sleep 2
r=$("$CLI" search Datenschutzerklärung --person kim --section transcript --json)
echo "  search: $(echo "$r" | jq -c '[.results[] | {cite, speaker, speaker_id, person_id, channel}]' | cut -c1-240)"
check "found as Kim Beispiel, same speaker id s3" 'echo "$r" | jq -e ".results[0].speaker == \"Kim Beispiel\" and .results[0].speaker_id == \"s3\" and .results[0].person_id == \"kim-beispiel\"" >/dev/null'
check "the note has the new name" 'grep -q "Kim Beispiel" "$DATA"/notes/*Rahmenvertrag*.md'
check "the event stream got meeting.speakers_named" 'grep -q "\"event\":\"meeting.speakers_named\"" "$S/events.jsonl"'

echo "== search by meaning (embedding model, downloaded once: 334 MB)"
for _ in $(seq 1 1200); do tail -c +"$FROM" "$LOG" 2>/dev/null | grep -q "Test mode, meaning" && break; sleep 0.5; done
mn=$(tail -c +"$FROM" "$LOG" | grep "Test mode, meaning" | tail -1 | sed 's/^.*Test mode/Test mode/')
echo "  ${mn:0:300}"
check "a question in other words finds the contract meeting first" 'echo "$mn" | grep -q "first m:.*Druckerei" && ! echo "$mn" | grep -q "by words"'
check "every window has a vector" 'echo "$mn" | grep -qE "([1-9][0-9]*) of \1 windows with a vector"'
mm=$(echo "$mn" | grep -o "(max [0-9.]* ms)" | grep -o "[0-9.]*")
check "search by meaning under 100 ms, question vector included (max ${mm:-?} ms)" '[[ -n "$mm" ]] && awk -v m="$mm" "BEGIN{exit !(m < 100)}"'

echo "== context sentences by the person's CLI (fake Claude Code), windows embedded again"
q() { sqlite3 -readonly "$DATA/index.sqlite" "$1" 2>/dev/null; }
for _ in $(seq 1 240); do
  open=$(q "SELECT count(*) FROM windows w JOIN sources s ON s.id = w.source_id WHERE s.kind = 'meeting' AND w.context IS NULL")
  novec=$(q "SELECT count(*) FROM windows w WHERE NOT EXISTS (SELECT 1 FROM vectors v WHERE v.hash = w.hash)")
  [[ "$open" == 0 && "$novec" == 0 ]] && break; sleep 0.5
done
nctx=$(q "SELECT count(*) FROM windows WHERE context LIKE 'Testkontext %'")
nmw=$(q "SELECT count(*) FROM windows w JOIN sources s ON s.id = w.source_id WHERE s.kind = 'meeting'")
echo "  $(tail -c +"$FROM" "$LOG" | grep "wrote context for" | tail -1 | sed 's/^.*Search by meaning/Search by meaning/')"
check "every meeting window got its sentence ($nctx of $nmw)" '[[ -n "$nctx" && "$nctx" -gt 0 && "$nctx" == "$nmw" ]]'
check "and every window has its vector again (${novec:-?} without)" '[[ "$novec" == 0 ]]'
check "dictations got no sentence" '[[ "$(q "SELECT count(*) FROM windows w JOIN sources s ON s.id = w.source_id WHERE s.kind <> '"'"'meeting'"'"' AND w.context IS NOT NULL")" == 0 ]]'
check "the sentences came from sonnet" 'grep -q "claude -p .*--model sonnet" "$S/cli/calls.log"'

echo "== quit"
kill "$EVENTS" 2>/dev/null
quit_app
sleep 1
[[ -e "$DATA/sokki.sock" ]] && echo "  note  a SIGTERM quit leaves the socket file (no RunEvent::Exit); the next start replaces it"
off=$("$CLI" status 2>&1)
check "status says not running" 'echo "$off" | grep -q "not running"'
g=$("$CLI" get m:meeting-20261103-100000-001@00:05 --window 30s --json)
check "search and get work with the app closed" '[[ "$(echo "$g" | jq ".results | length")" -ge 1 ]]'
echo "== start again over the left socket"
# Test apps start only in test mode (SOKKI_TEST_MIC), so it dictates again.
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
open -g --env SOKKI_TEST_MIC="$S/dict.wav" --env SOKKI_TEST_HOLD_S=6 --env SOKKI_TEST_CALENDAR="$DATA/test-calendar.json" -a "$TESTAPP"
for _ in $(seq 1 60); do "$CLI" status >/dev/null 2>&1 && break; sleep 0.5; done
check "a second start replaces the old socket" '"$CLI" status --json | jq -e .ok >/dev/null'
for _ in $(seq 1 60); do tail -c +"$FROM" "$LOG" 2>/dev/null | grep -q "Older meetings:" && break; sleep 0.5; done
again=$(tail -c +"$FROM" "$LOG" | grep "Older meetings:" | tail -1 | sed 's/.*Older meetings/Older meetings/')
echo "  $again"
check "the second pass changes nothing" 'echo "$again" | grep -q "0 calendar event(s) kept, speakers named: 0 by voice, 0 from the call app, 0 from the guest list, in 0 meeting(s)"'
quit_app
echo "  log of reads: $(wc -l < "$DATA/agent-access.log") lines"
echo
[[ $fails == 0 ]] && echo "ALL PASSED" || { echo "$fails FAILED"; exit 1; }
