#!/usr/bin/env bash
# Background test: the notes mail waits, and what happens in the wait is in
# it (Robin, 3 Dec 2026: "generell 15 min warten bis die summary verschickt
# wird, dann kann das vorher auffallen"). Two made-up meetings whose mails
# are due 45 s after start (`mail_at`), a made-up calendar
# (SOKKI_TEST_CALENDAR) and a dry send (SOKKI_TEST_MAIL_DRY: nothing leaves
# the Mac, the mail is written to a file, SOKKI_TEST_MAIL_DRY_OUT):
#   1. The first meeting shows "Notes go to … at …"; its speaker "Anna Berg"
#      is named "Bernd Kurz" in the wait.
#   2. The second meeting's "Don't send" holds its mail.
#   3. The first mail goes when due, to Bernd and not Anna, and its summary
#      says Bernd Kurz.
#   4. The held mail never goes.
# Drives the window off-screen through Accessibility (SOKKI_TEST_WINDOW=1,
# scripts/night/ax.swift), no mouse or keyboard. Prints PASS or the first
# step that failed.
#
# Own test app (TEST_ID/TEST_NAME, default org.sokki.test.sumnames); its
# data is backed up and put back. Build it first:
#   TEST_ID=org.sokki.test.sumnames TEST_NAME="Sokki Test Sumnames" scripts/test-dictation.sh --build
# Run it through the queue:
#   ~/.local/bin/build-slot submit --name "mail delay e2e" -- scripts/night/test-mail-delay.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID="${TEST_ID:-org.sokki.test.sumnames}"
NAME="${TEST_NAME:-Sokki Test Sumnames}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
M1=meeting-20261203-040000-001
M2=meeting-20261203-040000-002
T1="Wochenplanung Mail (Test)"
T2="Kundentermin Mail (Test)"
NOTES="$DATA/night-notes-maildelay"

fail() { echo "FAIL: $*"; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
# A locked screen hides every window from Accessibility: then the window
# steps are left out (WINDOW=0): the second meeting's mail is held in its
# record instead, and the first meeting's summary is edited on disk in the
# wait instead of renaming the speaker.
WINDOW="${WINDOW:-1}"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "note: the screen is locked; running without the window steps"
  WINDOW=0
fi
[ -d "$TESTAPP" ] || fail "no test app $TESTAPP; build it (see the top of this script)"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q SOKKI_TEST_MAIL_DRY_OUT <<<"$bin_strings" \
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
  rm -rf "$DATA/meetings/$M1" "$DATA/meetings/$M2" "$NOTES" "$backup"
}
trap restore EXIT
quit_test_app

mkdir -p "$DATA/meetings/$M1" "$DATA/meetings/$M2" "$NOTES" "$backup/out"
OUT="$backup/out"
note() { # note <id> <title>
  cat > "$NOTES/$1.md" <<NOTE
---
type: meeting
id: $1
participants:
  - Mara Lind
  - Anna Berg
  - Tom Feld
tags: [meeting]
---

# $2

## Zusammenfassung

- Anna Berg stellt die Quartalszahlen vor. Annas Plan überzeugt das Team.
- Tom Feld prüft die Kosten.

## Aufgaben

- [ ] **Anna Berg**: Bericht an Mara Lind schicken

## Transkript

**[00:04] Mara Lind:** Wer hat die Zahlen?

**[00:09] Anna Berg:** Ich habe die Quartalszahlen dabei.

**[00:20] Tom Feld:** Die Kosten prüfe ich.

Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org
NOTE
}
note "$M1" "$T1"
note "$M2" "$T2"
python3 - "$DATA" "$NOTES" "$M1" "$T1" "$M2" "$T2" "$backup/events.json" "$WINDOW" <<'PY'
import json, sys, datetime, math, random
data, notes, m1, t1, m2, t2, events, window = sys.argv[1:]
random.seed(5)
def unit(v):
    n = math.sqrt(sum(x * x for x in v)); return [x / n for x in v]
def rnd(): return unit([random.gauss(0, 1) for _ in range(192)])
now = datetime.datetime.now().astimezone()
due = (now + datetime.timedelta(seconds=45)).isoformat()
path = f"{data}/meetings/index.json"
try:
    index = json.load(open(path))
except FileNotFoundError:
    index = []
index = [r for r in index if r.get("id") not in (m1, m2)]
cal = []
person = lambda n, e, me=False: {"name": n, "email": f"mailto:{e}", "is_me": me, "status": "accepted", "kind": "person"}
for i, (mid, title) in enumerate([(m1, t1), (m2, t2)]):
    start = now - datetime.timedelta(minutes=50 + 40 * i)
    index.insert(0, {
        "id": mid, "started_at": start.isoformat(), "duration_s": 1800.0,
        "status": {"kind": "done"}, "tracks": [], "source_app": "Zoom",
        "title": title, "note_path": f"{notes}/{mid}.md",
        "speakers": ["Mara Lind", "Anna Berg", "Tom Feld"], "warnings": [],
        "summary_missing": None, "audio_deleted": True, "online": True,
        "mail_at": None if (i == 1 and window == "0") else due,
        "mail_held": i == 1 and window == "0",
    })
    json.dump([
        {"name": "Mara Lind", "embedding": rnd(), "track": "mic", "speech_s": 100.0},
        {"name": "Anna Berg", "embedding": rnd(), "track": "system", "speech_s": 80.0},
        {"name": "Tom Feld", "embedding": rnd(), "track": "system", "speech_s": 40.0},
    ], open(f"{data}/meetings/{mid}/speakers.json", "w"))
    s = start.timestamp()
    cal.append({
        "title": title, "start": s, "end": s + 1800,
        "organizer": person("Mara Lind", "mara@example.com", True),
        "attendees": [
            person("Mara Lind", "mara@example.com", True),
            person("Anna Berg", "anna@example.com"),
            person("Bernd Kurz", "bernd@example.com"),
            person("Tom Feld", "tom@example.com"),
        ],
    })
json.dump(index, open(path, "w"))
json.dump(cal, open(events, "w"))
json.dump({"version": 1, "profiles": []}, open(f"{data}/voice-profiles.json", "w"))
PY

seed="${backup}/settings_store.json"
[ -f "$seed" ] || seed="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
jq '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.user_name = "Mara Lind"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = true
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.summary_enabled = true
  | .settings.meetings.llm_provider = "ollama"' \
  "$seed" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "no settings to start from"

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
started=$(date +%s)
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 \
  --env SOKKI_TEST_CALENDAR="$backup/events.json" --env SOKKI_TEST_MAIL_DRY=1 \
  --env SOKKI_TEST_MAIL_DRY_OUT="$OUT" -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "the test app did not start"

step() { echo "ok: $*"; }

if [ "$WINDOW" = 1 ]; then
  "$ax" "$pid" press "Meetings" 20 || fail "step 0: no Meetings section"
  "$ax" "$pid" press "$T1" 10 || fail "step 0: the first meeting is not in the list"
  "$ax" "$pid" wait "Notes go to*" 10 || fail "step 1: no waiting line under the speakers"
  step "1: the meeting says the notes go out later"
  "$ax" "$pid" press "Anna Berg" 5 || fail "step 1: no chip for Anna Berg"
  "$ax" "$pid" wait "Anna Berg is …" 5 || fail "step 1: the card did not open"
  "$ax" "$pid" set "AXTextField=Name" "Bernd Kurz" || fail "step 1: no name field"
  sleep 0.5
  "$ax" "$pid" press "Add*" 5 || fail "step 1: no Add"
  step "1: Anna Berg named Bernd Kurz while the mail waits"

  # The card closes when the name is saved; the list may scroll.
  sleep 1
  "$ax" "$pid" press "$T2*" 10 || { "$ax" "$pid" dump | grep -iE "Mail \(Test\)|Kundentermin|Wochenplanung|AXGroup.*dialog" | head -20; fail "step 2: the second meeting is not in the list"; }
  "$ax" "$pid" wait "Notes go to*" 10 || fail "step 2: no waiting line"
  "$ax" "$pid" press "Don't send" 5 || fail "step 2: no Don't send"
  step "2: the second meeting's mail held"
  WHO=bernd
else
  # The summary changes in the wait (what a rename does to it).
  sleep 5
  sed -i '' 's/Anna Berg stellt die Quartalszahlen vor. Annas Plan/Bernd Kurz stellt die Quartalszahlen vor. Bernds Plan/' "$NOTES/$M1.md"
  step "1: the summary changed on disk while the mail waits (no window)"
  WHO=anna
fi

for _ in $(seq 1 120); do [ -f "$OUT/$M1.txt" ] && break; sleep 1; done
[ -f "$OUT/$M1.txt" ] || fail "step 3: the first meeting's mail did not go"
waited=$(( $(date +%s) - started ))
mail="$(cat "$OUT/$M1.txt")"
grep -q "Bernd Kurz stellt die Quartalszahlen vor" <<<"$mail" || fail "step 3: the summary in the mail: $mail"
if [ "$WHO" = bernd ]; then
  grep -q "bernd@example.com" <<<"$mail" || fail "step 3: not to Bernd: $(head -1 "$OUT/$M1.txt")"
  if grep -q "anna@example.com" <<<"$mail"; then fail "step 3: still to Anna: $(head -1 "$OUT/$M1.txt")"; fi
  if grep -q "Anna" <<<"$mail"; then fail "step 3: the mail still says Anna"; fi
fi
step "3: the mail went when due (${waited} s after start, due at 45 s), saying Bernd Kurz"
head -12 "$OUT/$M1.txt" | sed 's/^/  | /'

sleep 15
if [ -f "$OUT/$M2.txt" ]; then fail "step 4: the held mail went anyway"; fi
python3 - "$DATA/meetings/index.json" "$M2" <<'PY' || fail "step 4: the second meeting isn't marked held"
import json, sys
r = [r for r in json.load(open(sys.argv[1])) if r["id"] == sys.argv[2]][0]
sys.exit(0 if r.get("mail_held") and not r.get("mail_at") else 1)
PY
step "4: the held mail did not go"
echo "PASS"
