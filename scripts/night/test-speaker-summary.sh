#!/usr/bin/env bash
# Background test: a speaker named again, and the summary follows (Robin,
# 3 Dec 2026: the transcript said B, the summary still A). Drives the real
# window of a test app through Accessibility, off-screen, with no mouse or
# keyboard (SOKKI_TEST_WINDOW=1, scripts/night/ax.swift), on a made-up
# meeting:
#   1. "Anna Berg" is named "Bernd Kurz": the name is unambiguous, so the
#      summary's prose, decisions and tasks say Bernd Kurz ("Bernds Plan"),
#      "Annabelle" stays, and so do the title and the person's own notes.
#      The search index's tasks have the new owner.
#   2. "Tom Feld" is named "Bernd Kurz" too (two speakers become one): the
#      summary model gets a pass over the summary (with SOKKI_TEST_LLM=1,
#      the built-in Gemma; otherwise the names are replaced word by word).
#   3. "Undo" puts the note back, and the summary stays put afterwards.
# Prints PASS or the first step that failed.
#
# Uses its own test app (TEST_ID/TEST_NAME, default org.sokki.test.sumnames)
# so it doesn't collide with other sessions; its data is backed up and put
# back. Build it first:
#   TEST_ID=org.sokki.test.sumnames TEST_NAME="Sokki Test Sumnames" scripts/test-dictation.sh --build
# Run it through the queue:
#   ~/.local/bin/build-slot submit --name "speaker summary e2e" -- env SOKKI_TEST_LLM=1 scripts/night/test-speaker-summary.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID="${TEST_ID:-org.sokki.test.sumnames}"
NAME="${TEST_NAME:-Sokki Test Sumnames}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
MEETING=meeting-20261203-030000-007
TITLE="Quartalsplanung (Test)"
NOTES="$DATA/night-notes-sumnames"

fail() { echo "FAIL: $*"; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app $TESTAPP; build it (see the top of this script)"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q "summary follows a renamed speaker" <<<"$bin_strings" \
  || fail "the test app is older than this feature; rebuild it"
grep -q SOKKI_TEST_WINDOW <<<"$bin_strings" || fail "the test app can't hide its window; rebuild it"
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
for f in settings_store.json meetings/index.json voice-profiles.json; do
  if [ -f "$DATA/$f" ]; then mkdir -p "$backup/$(dirname "$f")"; cp -p "$DATA/$f" "$backup/$f"; fi
done
restore() {
  quit_test_app
  for f in settings_store.json meetings/index.json voice-profiles.json; do
    if [ -f "$backup/$f" ]; then cp -p "$backup/$f" "$DATA/$f"; else rm -f "$DATA/$f"; fi
  done
  rm -rf "$DATA/meetings/$MEETING" "$NOTES" "$backup"
}
trap restore EXIT
quit_test_app

mkdir -p "$DATA/meetings/$MEETING" "$NOTES"
note="$NOTES/$MEETING.md"
cat > "$note" <<EOF
---
type: meeting
id: $MEETING
participants:
  - Mara Lind
  - Anna Berg
  - Tom Feld
tags: [meeting]
---

# $TITLE

## Zusammenfassung

- Anna Berg stellt die Quartalszahlen vor. Annas Plan überzeugt das Team.
- Tom Feld und Anna Berg prüfen die Kosten.
- Annabelle aus dem Einkauf ist nicht betroffen.

## Entscheidungen

- Das Budget von Tom Feld bleibt.

## Aufgaben

- [ ] **Anna Berg**: Bericht an Mara Lind schicken <!-- t=00:20 -->

## Meine Notizen

- Anna Berg nach dem Plan fragen

## Transkript

**[00:04] Mara Lind:** Wer hat die Zahlen?

**[00:09] Anna Berg:** Ich habe die Quartalszahlen dabei, der Plan steht.

**[00:20] Tom Feld:** Die Kosten prüfe ich mit.

**[00:31] Anna Berg:** Den Bericht schicke ich dir morgen.

Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org
EOF
python3 - "$DATA" "$MEETING" "$TITLE" "$note" <<'PY'
import json, sys, datetime, math, random
data, mid, title, note = sys.argv[1:]
random.seed(11)
def unit(v):
    n = math.sqrt(sum(x * x for x in v)); return [x / n for x in v]
def rnd(): return unit([random.gauss(0, 1) for _ in range(192)])
path = f"{data}/meetings/index.json"
try:
    index = json.load(open(path))
except FileNotFoundError:
    index = []
index = [r for r in index if r.get("id") != mid]
index.insert(0, {
    "id": mid,
    "started_at": datetime.datetime.now().astimezone().isoformat(),
    "duration_s": 600.0, "status": {"kind": "done"}, "tracks": [],
    "source_app": "Zoom", "title": title, "note_path": note,
    "speakers": ["Mara Lind", "Anna Berg", "Tom Feld"],
    "warnings": [], "summary_missing": None, "audio_deleted": True, "online": True,
})
json.dump(index, open(path, "w"))
json.dump([
    {"name": "Mara Lind", "embedding": rnd(), "track": "mic", "speech_s": 100.0},
    {"name": "Anna Berg", "embedding": rnd(), "track": "system", "speech_s": 80.0},
    {"name": "Tom Feld", "embedding": rnd(), "track": "system", "speech_s": 40.0},
], open(f"{data}/meetings/{mid}/speakers.json", "w"))
json.dump({"version": 1, "profiles": []}, open(f"{data}/voice-profiles.json", "w"))
PY

# Settings: this app's own, or the shared test app's as a start.
seed="${backup}/settings_store.json"
[ -f "$seed" ] || seed="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
# The summary model: with SOKKI_TEST_LLM=1 the built-in Gemma (Sokki's
# downloaded files, linked, not copied); otherwise none, so the merge falls
# back to word by word.
provider=ollama
if [ -n "${SOKKI_TEST_LLM:-}" ]; then
  REAL_LLM="$REAL_DATA/meeting-models/llm"
  for f in gemma-4-E4B-it-Q4_K_M.gguf mtp-gemma-4-E4B-it.gguf; do
    [ -f "$REAL_LLM/$f" ] || fail "Sokki has not downloaded the language model"
    mkdir -p "$DATA/meeting-models/llm"
    [ -f "$DATA/meeting-models/llm/$f" ] || ln "$REAL_LLM/$f" "$DATA/meeting-models/llm/"
  done
  provider=builtin
fi
jq --arg provider "$provider" '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.user_name = "Mara Lind"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.summary_enabled = true
  | .settings.meetings.llm_provider = $provider' \
  "$seed" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once with its TEST_ID"

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "the test app did not start"

step() { echo "ok: $*"; }
summary() { awk '/^## Zusammenfassung/{on=1} /^## Meine Notizen/{on=0} on' "$note"; }
wait_log() { # wait_log <pattern> <seconds>
  for _ in $(seq 1 $(( $2 * 2 ))); do
    tail -c +"$FROM" "$LOG" 2>/dev/null | grep -qE "$1" && return 0
    sleep 0.5
  done
  return 1
}
name_speaker() { # name_speaker <chip> <new name> <row to press>
  "$ax" "$pid" press "$1" 5 || fail "no chip for $1"
  "$ax" "$pid" wait "$1 is …" 5 || fail "the card for $1 did not open"
  "$ax" "$pid" set "AXTextField=Name" "$2" || fail "could not type into the name field"
  sleep 0.5
  "$ax" "$pid" press "$3" 5 || fail "no \"$3\" in the card for $1"
}

"$ax" "$pid" press "Meetings" 20 || fail "step 0: no Meetings section"
"$ax" "$pid" press "$TITLE" 10 || fail "step 0: the made-up meeting is not in the list"
step "the made-up meeting is open"

# 1. Unambiguous: replaced word by word, at once.
t0=$(python3 -c 'import time; print(time.time())')
name_speaker "Anna Berg" "Bernd Kurz" "Add*"
wait_log "summary follows a renamed speaker \(replaced" 30 || fail "step 1: no summary update in the log"
ms=$(python3 -c "import time; print(int((time.time()-$t0)*1000))")
s="$(summary)"
grep -q "Bernd Kurz stellt die Quartalszahlen vor. Bernds Plan überzeugt das Team." <<<"$s" || fail "step 1: summary prose: $s"
grep -q "Tom Feld und Bernd Kurz prüfen die Kosten." <<<"$s" || fail "step 1: second line: $s"
grep -q "Annabelle aus dem Einkauf" <<<"$s" || fail "step 1: Annabelle changed"
grep -q -- "- \[ \] \*\*Bernd Kurz\*\*: Bericht an Mara Lind schicken <!-- t=00:20 -->" <<<"$s" || fail "step 1: task owner: $s"
grep -q "Anna" <<<"$(grep -v Annabelle <<<"$s")" && fail "step 1: the summary still says Anna: $s"
grep -q "^- Anna Berg nach dem Plan fragen" "$note" || fail "step 1: the person's own notes changed"
grep -q "^# $TITLE" "$note" || fail "step 1: the title changed"
step "1: Anna Berg → Bernd Kurz in the summary, own notes and title untouched (click to log: ${ms} ms)"
sleep 2
owner="$(sqlite3 "$DATA/index.sqlite" "SELECT owner FROM items i JOIN sources s ON s.id=i.source_id WHERE s.ref='$MEETING' AND i.kind='task';" 2>/dev/null || true)"
[ "$owner" = "Bernd Kurz" ] || fail "step 1: the index's task owner is \"$owner\""
step "1: the search index has the task under Bernd Kurz"

# 2. Two speakers become one: the model's pass (or, without a model, word by word).
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
name_speaker "Tom Feld" "Bernd Kurz" "Bernd Kurz speaks*"
"$ax" "$pid" wait "Updating the summary with the new name…" 5 \
  && step "2: the meeting shows that the summary is being updated" \
  || echo "note: the update line was not seen (done before the check)"
wait_log "summary follows a renamed speaker" 240 || fail "step 2: no summary update in the log"
how="$(tail -c +"$FROM" "$LOG" | grep -oE "summary follows a renamed speaker \([a-z ]+" | tail -1 | sed 's/.*(//')"
tail -c +"$FROM" "$LOG" | grep -E "summary model pass after a rename|summary follows a renamed speaker" | sed 's/^.*Meeting/  log: Meeting/' || true
s="$(summary)"
grep -q "Tom" <<<"$s" && fail "step 2: the summary still says Tom: $s"
grep -q "Das Budget von Bernd Kurz bleibt." <<<"$s" || fail "step 2: the decision: $s"
step "2: Tom Feld → Bernd Kurz ($how)"
echo "$s" | sed 's/^/  | /'
sleep 2
decision="$(sqlite3 "$DATA/index.sqlite" "SELECT text FROM items i JOIN sources s ON s.id=i.source_id WHERE s.ref='$MEETING' AND i.kind='decision';" 2>/dev/null || true)"
grep -q "Bernd Kurz" <<<"$decision" || fail "step 2: the index's decision is \"$decision\""
step "2: the search index has the decision with Bernd Kurz"

# 3. Undo: the note as before the merge, and it stays so.
"$ax" "$pid" press "Undo" 5 || fail "step 3: no Undo"
sleep 3
grep -q "Tom Feld und Bernd Kurz prüfen die Kosten." "$note" || fail "step 3: Undo did not bring the summary back"
grep -q "Das Budget von Tom Feld bleibt." "$note" || fail "step 3: Undo did not bring the decision back"
step "3: Undo put the summary back"
echo "PASS"
