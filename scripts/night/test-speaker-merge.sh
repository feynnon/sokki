#!/usr/bin/env bash
# Background test: a speaker given to someone Sokki knows is merged, the voice
# is checked before it is learned, and "Undo" puts everything back (Ablauf
# 3, Robin 29 Nov 2026). Clicks through the real window of the test app
# "Sokki Test" (org.sokki.test, its own data folder): a made-up meeting
# where "Speaker 3" is Lea Brandt split off (its voice close to Lea's
# profile). Clicks Sokki's proposal, checks the meeting's speakers.json,
# its note and the test app's voice-profiles.json, clicks "Undo" and
# checks they are back. Prints PASS or the first step that failed.
#
# Never touches /Applications/Sokki.app or Robin's data: the test app's
# meetings, settings and voice profiles are backed up first and put back
# afterwards. Runs in the background, also while Robin works: the window
# is off-screen and never focused (SOKKI_TEST_WINDOW=1), and the helper
# presses buttons and fills fields through Accessibility, with no mouse and
# no keyboard (Robin 2026-11-30). It refuses while Robin's Sokki records or
# processes a meeting. Sokki Test is shared by all sessions: run it through
# the queue so no other test restarts the app midway:
#   ~/.local/bin/build-slot submit --name "<task>: speaker test" -- scripts/night/test-speaker-merge.sh
# Build the test app first: scripts/test-dictation.sh --build
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID=org.sokki.test
NAME="Sokki Test"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
MEETING=meeting-20261129-030000-002
TITLE="Wochenplanung (Test)"
NOTES="$DATA/night-notes-merge"

fail() { echo "FAIL: $*"; exit 1; }

# --- refusals -------------------------------------------------------------
[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
# A locked screen hides every window from Accessibility (seen 30 Nov 2026:
# Finder's too): the test then runs once Robin is back at the Mac.
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then. Run it while the Mac is unlocked."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
if grep -q /usr/bin/tccutil <<<"$bin_strings"; then
  fail "the test app still contains tccutil; rebuild it from current meetings"
fi
grep -q learn_voice_sample <<<"$bin_strings" \
  || fail "the test app is older than the merge check; rebuild it: scripts/test-dictation.sh --build"
grep -q SOKKI_TEST_WINDOW <<<"$bin_strings" \
  || fail "the test app cannot show its window off-screen; rebuild it: scripts/test-dictation.sh --build"
swiftc -O -o "$ax" "$here/ax.swift" 2>/dev/null || fail "could not build the Accessibility helper"

# --- the test app, and only it -------------------------------------------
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

# --- a made-up meeting in the test app's own data folder -----------------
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
printf '%s\n' "# $TITLE" "" "## Summary" "- Lea Brandt plant den Release." "" "## Transcript" \
  "[00:04] Lea Brandt: Ich plane den Release." "[00:09] Mara Lind: Gut." \
  "[00:15] Speaker 3: Und ich schreibe die Notiz dazu." > "$note"
cat > "$backup/seed.py" <<'PY'
import json, sys, datetime, math, random
data, mid, title, note = sys.argv[1:]
random.seed(7)
def unit(v):
    n = math.sqrt(sum(x * x for x in v)); return [x / n for x in v]
def rnd(): return unit([random.gauss(0, 1) for _ in range(192)])
lea, jonas, mara = rnd(), rnd(), rnd()
# Lea further from the mic: nearer her profile than anyone else's (cos
# ~0.5), but below the threshold at which Sokki names a voice by itself
# (voices::enrich_meetings), so the person names her.
split = unit([0.5 * a + 0.866 * b for a, b in zip(lea, rnd())])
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
    "speakers": ["Lea Brandt", "Mara Lind", "Speaker 3"],
    "warnings": [], "summary_missing": None, "audio_deleted": True, "online": True,
})
json.dump(index, open(path, "w"))
json.dump([
    {"name": "Lea Brandt", "embedding": lea, "track": "system", "speech_s": 120.0},
    {"name": "Mara Lind", "embedding": mara, "track": "mic", "speech_s": 200.0},
    {"name": "Speaker 3", "embedding": split, "track": "system", "speech_s": 18.0},
], open(f"{data}/meetings/{mid}/speakers.json", "w"))
now = datetime.datetime.now(datetime.timezone.utc).isoformat()
json.dump({"version": 1, "profiles": [
    {"name": "Lea Brandt", "embeddings": [lea], "emails": ["lea@example.com"], "consent_at": now},
    {"name": "Jonas Weber", "embeddings": [jonas], "emails": ["jonas@example.org"], "consent_at": now},
]}, open(f"{data}/voice-profiles.json", "w"))
PY
python3 "$backup/seed.py" "$DATA" "$MEETING" "$TITLE" "$note"
lea_samples() {
  python3 -c "import json,sys; p=[x for x in json.load(open(sys.argv[1]))['profiles'] if x['name']=='Lea Brandt']; print(len(p[0]['embeddings']) if p else 0)" "$DATA/voice-profiles.json"
}
has_speaker3() { grep -q '"Speaker 3"' "$DATA/meetings/$MEETING/speakers.json"; }
# Lea's entries in the meeting's speakers.json: one after the merge (two
# chips with one name on 30 Nov 2026).
lea_entries() { grep -o '"Lea Brandt"' "$DATA/meetings/$MEETING/speakers.json" | wc -l | tr -d ' '; }

# Settings: onboarding done, English, the window shows, nothing reaches
# outside the app (no mail, no detection, no updates, no tray).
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
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false' \
  "${backup}/settings_store.json" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once"

# Test mode (no shortcuts, no permission resets) with nothing driven: a
# silent "microphone" and SOKKI_TEST_AUTO with detection off.
silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "Sokki Test did not start"

# --- the presses -----------------------------------------------------------
step() { echo "ok: $*"; }
"$ax" "$pid" press "Meetings" 20 || fail "step 1: no Meetings section in the window"
"$ax" "$pid" press "$TITLE" 10 || fail "step 2: the made-up meeting is not in the list"
step "the made-up meeting is open"
# The chip shows Sokki's guess ("Lea?") when the voice matches Lea
# elsewhere; otherwise it says "Speaker 3" and Lea is typed.
if "$ax" "$pid" press "Lea?" 5; then
  "$ax" "$pid" wait "Speaker 3 is …" 5 || fail "step 3: the speaker card did not open"
  step "the chip proposes Lea"
  "$ax" "$pid" press "same voice*" 5 || fail "step 4: no \"same voice\" row in the card"
else
  "$ax" "$pid" press "Speaker 3" 5 || fail "step 3: no chip for Speaker 3"
  "$ax" "$pid" wait "Speaker 3 is …" 5 || fail "step 3: the speaker card did not open"
  step "the card is open (no proposal)"
  "$ax" "$pid" set "Name" "Lea" || fail "step 4: could not type into the name field"
  sleep 0.5
  "$ax" "$pid" press "Lea Brandt speaks*" 5 || fail "step 4: typing \"Lea\" does not offer Lea Brandt, who spoke here too"
fi
"$ax" "$pid" wait "Merged Speaker 3 with Lea Brandt." 10 || fail "step 4: no merge line under the chips"
sleep 1
if has_speaker3; then fail "step 5: speakers.json still has Speaker 3"; fi
if grep -q "Speaker 3:" "$note"; then fail "step 5: the note still has Speaker 3"; fi
[ "$(lea_entries)" = 1 ] || fail "step 5: speakers.json has Lea Brandt $(lea_entries) times, expected once"
[ "$(lea_samples)" = 2 ] || fail "step 5: Lea's profile has $(lea_samples) voice samples, expected 2 (learned)"
"$ax" "$pid" wait "Voice learned." 3 || fail "step 5: the line does not say the voice was learned"
step "merged into Lea, voice checked and learned"
"$ax" "$pid" press "Undo" 5 || fail "step 6: no Undo"
sleep 2
has_speaker3 || fail "step 6: Undo did not bring Speaker 3 back in speakers.json"
grep -q "Speaker 3:" "$note" || fail "step 6: Undo did not bring Speaker 3 back in the note"
[ "$(lea_samples)" = 1 ] || fail "step 6: Lea's profile has $(lea_samples) voice samples after Undo, expected 1"
step "Undo put note, speakers and profile back"
echo "PASS"
