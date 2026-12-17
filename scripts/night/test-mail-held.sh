#!/usr/bin/env bash
# Background test: a voice guess alone never gets the notes mail (16 Dec
# 2026: a 1:1 call with one external guest; the guest's voice matched a
# known person who was neither in the call nor invited, and the notes went
# to that person). Made-up meetings, a made-up calendar
# (SOKKI_TEST_CALENDAR) and a dry send (SOKKI_TEST_MAIL_DRY: nothing leaves
# the Mac, the mail is written to a file, SOKKI_TEST_MAIL_DRY_OUT). The
# mails are due a few seconds after start (`mail_at`), as if the automatic
# send's wait had run out:
#   A. Google Meet call, the user organises it, one guest Lea Brandt on the
#      invite. Speakers: the user (named_by me), Lea (guest_list), and
#      Jonas Weber (voice), whose voice profile has an address. The mail
#      goes to Lea only, never to Jonas.
#   B. The same call without a calendar event or huddle; only Jonas (voice)
#      spoke. No mail at all. Then Jonas is confirmed the way the "Doch an
#      Jonas" button does it (`mail::release` → speakers::confirm: named_by
#      user) and the mail planned again; this time it goes to Jonas. (There
#      is no headless way to press the button: no local API or CLI command
#      sends a mail, so the test writes what `release` writes, then lets the
#      automatic send go.)
#   C. Jonas named by the user (named_by user) in a call whose guest list
#      has only Lea: the mail goes to him and Lea.
# Data level only, no window steps. Prints ok/FAIL per step and PASS at the
# end, or FAIL with every step that failed (so a build without the feature
# shows all of them).
#
# Own test app (TEST_ID/TEST_NAME, default org.sokki.test.mailheld); its
# data is backed up and put back. Build it first:
#   TEST_ID=org.sokki.test.mailheld TEST_NAME="Sokki Test Mailheld" scripts/test-dictation.sh --build
# Run it through the queue:
#   ~/.local/bin/build-slot submit --name "mail held e2e" -- scripts/night/test-mail-held.sh
set -euo pipefail
ID="${TEST_ID:-org.sokki.test.mailheld}"
NAME="${TEST_NAME:-Sokki Test Mailheld}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
MA=meeting-20261216-040000-001
MB=meeting-20261216-040000-002
MC=meeting-20261216-040000-003
NOTES="$DATA/night-notes-mailheld"

fail() { echo "FAIL: $*"; exit 1; }
FAILED=()
bad() { echo "FAIL: $*"; FAILED+=("$*"); }
step() { echo "ok: $*"; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
[ -d "$TESTAPP" ] || fail "no test app $TESTAPP; build it (see the top of this script)"
grep -q SOKKI_TEST_MAIL_DRY_OUT <<<"$(strings "$TESTAPP/Contents/MacOS/sokki")" \
  || fail "the test app can't write dry mails; rebuild it"

test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 20); do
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
  rm -rf "$DATA/meetings/$MA" "$DATA/meetings/$MB" "$DATA/meetings/$MC" "$NOTES" "$backup"
}
trap restore EXIT
quit_test_app

mkdir -p "$DATA/meetings/$MA" "$DATA/meetings/$MB" "$DATA/meetings/$MC" "$NOTES" "$backup/out"
OUT="$backup/out"
note() { # note <id> <title> <speaker>...
  local id="$1" title="$2"
  shift 2
  {
    printf -- '---\ntype: meeting\nid: %s\nparticipants:\n' "$id"
    for s in "$@"; do printf -- '  - %s\n' "$s"; done
    printf -- '---\n\n# %s\n\n## Zusammenfassung\n\n' "$title"
    printf -- '- Das Team plant den Pilot mit dem Partner.\n- Der Start ist im Januar.\n\n'
    printf -- '## Transkript\n\n'
    for s in "$@"; do printf -- '**[00:%02d] %s:** Ein Satz zum Pilot.\n\n' "$((RANDOM % 50 + 5))" "$s"; done
    printf -- 'Von KI zusammengefasst. Lokal, kostenlos, Open Source. Diktier-App und Meeting-Notetaker: sokki.org\n'
  } > "$NOTES/$id.md"
}
note "$MA" "Pilot Partner A (Test)" "Mara Lind" "Lea Brandt" "Jonas Weber"
note "$MB" "Pilot Partner B (Test)" "Mara Lind" "Jonas Weber"
note "$MC" "Pilot Partner C (Test)" "Mara Lind" "Lea Brandt" "Jonas Weber"

# The records, speakers, voice profiles and calendar. `plan <ids>` (re)plans
# the mails of those meetings a few seconds from now.
python3 - "$DATA" "$NOTES" "$MA" "$MB" "$MC" "$backup/events.json" <<'PY'
import json, sys, datetime, math, random
data, notes, ma, mb, mc, events = sys.argv[1:]
random.seed(16)
def unit(v):
    n = math.sqrt(sum(x * x for x in v)); return [x / n for x in v]
def rnd(): return unit([random.gauss(0, 1) for _ in range(192)])
now = datetime.datetime.now().astimezone()
path = f"{data}/meetings/index.json"
try:
    index = json.load(open(path))
except FileNotFoundError:
    index = []
index = [r for r in index if r.get("id") not in (ma, mb, mc)]
person = lambda n, e, me=False: {"name": n, "email": f"mailto:{e}", "is_me": me, "status": "accepted", "kind": "person"}
spk = lambda n, track, by: {"name": n, "embedding": rnd(), "track": track, "speech_s": 60.0, "named_by": by}
meetings = [
    # id, title, minutes ago, speakers (name, track, named_by), calendar event?
    (ma, "Pilot Partner A (Test)", 50, [("Mara Lind", "mic", "me"), ("Lea Brandt", "system", "guest_list"), ("Jonas Weber", "system", "voice")], True),
    (mb, "Pilot Partner B (Test)", 150, [("Mara Lind", "mic", "me"), ("Jonas Weber", "system", "voice")], False),
    (mc, "Pilot Partner C (Test)", 250, [("Mara Lind", "mic", "me"), ("Lea Brandt", "system", "guest_list"), ("Jonas Weber", "system", "user")], True),
]
cal = []
for mid, title, ago, speakers, has_event in meetings:
    start = now - datetime.timedelta(minutes=ago)
    index.insert(0, {
        "id": mid, "started_at": start.isoformat(), "duration_s": 1800.0,
        "status": {"kind": "done"}, "tracks": [], "source_app": "Google Meet",
        "title": title, "note_path": f"{notes}/{mid}.md",
        "speakers": [s[0] for s in speakers], "warnings": [],
        "summary_missing": None, "audio_deleted": True, "online": True,
        "mail_at": None, "mail_held": False,
    })
    json.dump([spk(*s) for s in speakers], open(f"{data}/meetings/{mid}/speakers.json", "w"))
    if has_event:
        s = start.timestamp()
        cal.append({
            "title": title, "start": s, "end": s + 1800,
            "url": "https://meet.google.com/abc-defg-hij",
            "organizer": person("Mara Lind", "mara@example.com", True),
            "attendees": [
                person("Mara Lind", "mara@example.com", True),
                person("Lea Brandt", "lea@partner.example"),
            ],
        })
json.dump(index, open(path, "w"))
json.dump(cal, open(events, "w"))
# Jonas is known with an address: before 16 Dec 2026 that alone mailed him.
json.dump({"version": 1, "profiles": [
    {"name": "Jonas Weber", "embeddings": [rnd()], "emails": ["jonas@example.org"],
     "consent_at": now.isoformat()},
]}, open(f"{data}/voice-profiles.json", "w"))
PY
plan() { # plan <id>...: mail due in 8 s, as if the wait had run out
  python3 - "$DATA/meetings/index.json" "$@" <<'PY'
import json, sys, datetime
path, ids = sys.argv[1], sys.argv[2:]
due = (datetime.datetime.now().astimezone() + datetime.timedelta(seconds=8)).isoformat()
index = json.load(open(path))
for r in index:
    if r["id"] in ids:
        r["mail_at"] = due; r["mailed"] = None; r["mail_held"] = False
json.dump(index, open(path, "w"))
PY
}
plan "$MA" "$MB" "$MC"

seed="${backup}/settings_store.json"
[ -f "$seed" ] || seed="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
jq '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.user_name = "Mara Lind"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = true
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.mail_notes_in_person = false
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
mkdir -p "$(dirname "$LOG")"
touch "$LOG"
run_app() { # starts the test app in the background, test mode, dry mail
  open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 \
    --env SOKKI_TEST_CALENDAR="$backup/events.json" --env SOKKI_TEST_MAIL_DRY=1 \
    --env SOKKI_TEST_MAIL_DRY_OUT="$OUT" -a "$TESTAPP"
  for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
  [ -n "$(test_pids)" ] || fail "the test app did not start"
}
# The log lines about meeting $1 since byte $2.
log_of() { tail -c +"$(($2 + 1))" "$LOG" | grep -a "$1" || true; }
# Waits until the log says meeting $1 was handled (mailed, dry, or skipped).
wait_handled() {
  for _ in $(seq 1 60); do
    log_of "$1" "$2" | grep -qE "notes not mailed|notes would go to" && return 0
    [ -f "$OUT/$1.txt" ] && return 0
    sleep 1
  done
  return 1
}
to_of() { sed -n '1s/^To: //p' "$OUT/$1.txt" 2>/dev/null; }

# Run 1: all three mails fall due.
from=$(wc -c < "$LOG")
run_app
for m in "$MA" "$MB" "$MC"; do wait_handled "$m" "$from" || bad "$m: the app never handled its mail"; done
sleep 2

# A: Lea only.
to="$(to_of "$MA")"
if [ -z "$to" ]; then
  bad "A: no mail at all (Lea should get it): $(log_of "$MA" "$from" | tail -3)"
elif grep -q "jonas@example.org" <<<"$to"; then
  bad "A: the voice guess Jonas got the mail: To: $to"
elif ! grep -q "lea@partner.example" <<<"$to"; then
  bad "A: not to the guest Lea: To: $to"
else
  step "A: To: $to (not jonas@example.org)"
fi
if log_of "$MA" "$from" | grep -q "guessed name(s) held back"; then
  step "A: log: $(log_of "$MA" "$from" | grep "held back" | sed 's/.*Meeting/Meeting/' | tail -1)"
else
  bad "A: no 'guessed name(s) held back' line in the log"
fi

# B: nobody.
if [ -f "$OUT/$MB.txt" ]; then
  bad "B: a mail went with only a voice guess: To: $(to_of "$MB")"
else
  step "B: no mail ($(log_of "$MB" "$from" | grep -E "notes not mailed|would go" | sed 's/.*Meeting/Meeting/' | tail -1))"
fi

# C: Jonas (named by the user) and Lea.
to="$(to_of "$MC")"
if grep -q "jonas@example.org" <<<"$to" && grep -q "lea@partner.example" <<<"$to"; then
  step "C: To: $to"
else
  bad "C: the confirmed Jonas and the guest Lea should get it: To: ${to:-nothing} $(log_of "$MC" "$from" | tail -2)"
fi

# B, released: what `mail::release` writes (speakers::confirm: named_by
# user), then the mail planned again.
quit_test_app
python3 - "$DATA/meetings/$MB/speakers.json" <<'PY'
import json, sys
path = sys.argv[1]
speakers = json.load(open(path))
for s in speakers:
    if s["name"] == "Jonas Weber":
        s["named_by"] = "user"
json.dump(speakers, open(path, "w"))
PY
plan "$MB"
rm -f "$OUT/$MB.txt"
from=$(wc -c < "$LOG")
run_app
wait_handled "$MB" "$from" || bad "B released: the app never handled its mail"
sleep 1
to="$(to_of "$MB")"
if [ "$to" = "jonas@example.org" ]; then
  step "B released: To: $to"
else
  bad "B released: Jonas confirmed should get it: To: ${to:-nothing} $(log_of "$MB" "$from" | tail -2)"
fi

if [ "${#FAILED[@]}" -gt 0 ]; then
  echo "FAIL (${#FAILED[@]} step(s))"
  exit 1
fi
echo "PASS"
