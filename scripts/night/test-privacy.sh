#!/usr/bin/env bash
# Background test: the privacy choices for client meetings (10 Dec 2026,
# docs/research/privacy-for-business-2026-12.md). In the test app "Sokki
# Test" (org.sokki.test, its own data folder), with made-up data:
# a processed meeting whose speakers.json holds three voices (the user's,
# a named guest's, an unnamed one's), voice profiles of the user and of
# two others (consent ticked), and in "Deine Daten" two meeting clips and
# one dictation clip. Sokki Test starts with both choices off: nothing may
# change. Then the settings file is edited as `sokki config` would
# (`meetings.only_my_voice` true, `meetings.meeting_clips` "none"), and the
# running app must, within seconds: drop every voice but the user's from
# speakers.json and the profiles (names and addresses stay), and delete the
# meeting clips while the dictation stays. Prints PASS or the first step
# that failed.
#
# Never touches /Applications/Sokki.app or Robin's data: the test app's
# files are backed up first and put back afterwards. No window, no mouse,
# no keyboard: runs while Robin works. Refuses while Robin's Sokki records
# or processes a meeting. Run it through the queue (Sokki Test is shared):
#   ~/.local/bin/build-slot submit --name "<task>: privacy test" -- scripts/night/test-privacy.sh
# Build the test app first: scripts/test-dictation.sh --build
set -euo pipefail
ID=org.sokki.test
NAME="Sokki Test"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
MEETING=meeting-20261210-030000-007

fail() { echo "FAIL: $*"; exit 1; }
step() { echo "ok: $*"; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q "Only my voice" <<<"$bin_strings" \
  || fail "the test app is older than the privacy choices; rebuild it: scripts/test-dictation.sh --build"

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
[ -d "$DATA/voice-data" ] && cp -Rp "$DATA/voice-data" "$backup/voice-data"
restore() {
  quit_test_app
  for f in settings_store.json meetings/index.json voice-profiles.json; do
    if [ -f "$backup/$f" ]; then cp -p "$backup/$f" "$DATA/$f"; else rm -f "$DATA/$f"; fi
  done
  rm -rf "$DATA/voice-data"
  [ -d "$backup/voice-data" ] && cp -Rp "$backup/voice-data" "$DATA/voice-data"
  rm -rf "$DATA/meetings/$MEETING" "$backup"
}
trap restore EXIT
quit_test_app

mkdir -p "$DATA/meetings/$MEETING"
rm -rf "$DATA/voice-data"
mkdir -p "$DATA/voice-data/clips"
python3 - "$DATA" "$MEETING" <<'PY'
import json, sys, datetime, math, random, wave
data, mid = sys.argv[1:]
random.seed(11)
def unit(v):
    n = math.sqrt(sum(x * x for x in v)); return [x / n for x in v]
def rnd(): return unit([random.gauss(0, 1) for _ in range(192)])
me, kim, unnamed, jonas = rnd(), rnd(), rnd(), rnd()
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
    "source_app": "Zoom", "title": "Kundentermin (Test)", "note_path": None,
    "speakers": ["Alex Muster", "Kim Beispiel", "Speaker 3"],
    "warnings": [], "summary_missing": None, "audio_deleted": True, "online": True,
    # Its speakers' samples were due an hour ago.
    "samples_until": (datetime.datetime.now().astimezone() - datetime.timedelta(hours=1)).isoformat(),
})
json.dump(index, open(path, "w"))
json.dump([
    {"name": "Alex Muster", "embedding": me, "track": "mic", "speech_s": 200.0, "sample": "0.wav"},
    {"name": "Kim Beispiel", "embedding": kim, "track": "system", "speech_s": 120.0},
    {"name": "Speaker 3", "embedding": unnamed, "track": "system", "speech_s": 30.0},
], open(f"{data}/meetings/{mid}/speakers.json", "w"))
now = datetime.datetime.now(datetime.timezone.utc).isoformat()
json.dump({"version": 1, "profiles": [
    {"name": "Alex Muster", "embeddings": [me], "emails": [], "consent_at": now},
    {"name": "Kim Beispiel", "embeddings": [kim], "emails": ["kim@example.com"], "consent_at": now},
    {"name": "Jonas Weber", "embeddings": [jonas], "emails": ["jonas@example.org"], "consent_at": now},
]}, open(f"{data}/voice-profiles.json", "w"))
import os
os.makedirs(f"{data}/meetings/{mid}/samples", exist_ok=True)
w = wave.open(f"{data}/meetings/{mid}/samples/0.wav", "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 16000); w.close()
vd = f"{data}/voice-data"
t = int(datetime.datetime.now().timestamp())
with open(f"{vd}/manifest.jsonl", "w") as m:
    for name, src in [("meeting-a", "meeting"), ("meeting-b", "meeting"), ("dictation-a", "dictation")]:
        w = wave.open(f"{vd}/clips/{name}.wav", "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
        w.writeframes(b"\0\0" * 32000); w.close()
        m.write(json.dumps({"file": f"clips/{name}.wav", "text": "erfundener Satz", "language": "de",
                            "seconds": 2.0, "source": src, "created": t}) + "\n")
PY

jq '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.user_name = "Alex Muster"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.keep_audio_days = 90
  | .settings.meetings.only_my_voice = false
  | .settings.meetings.meeting_clips = "keep"
  | .settings.meetings.speaker_sample_hours = 48' \
  "${backup}/settings_store.json" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once"

voices_in_meeting() {
  python3 -c "import json,sys; print(','.join(s['name'] for s in json.load(open(sys.argv[1])) if s.get('embedding')))" \
    "$DATA/meetings/$MEETING/speakers.json"
}
voices_in_profiles() {
  python3 -c "import json,sys; print(','.join(p['name'] for p in json.load(open(sys.argv[1]))['profiles'] if p.get('embeddings')))" \
    "$DATA/voice-profiles.json"
}
emails_kept() {
  python3 -c "import json,sys; print(','.join(e for p in json.load(open(sys.argv[1]))['profiles'] for e in p.get('emails',[])))" \
    "$DATA/voice-profiles.json"
}
clips() { ls "$DATA/voice-data/clips" | sort | tr '\n' ' '; }
manifest_sources() {
  python3 -c "import json,sys; print(','.join(json.loads(l)['source'] for l in open(sys.argv[1])))" \
    "$DATA/voice-data/manifest.jsonl"
}

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
[ -n "$(test_pids)" ] || fail "Sokki Test did not start"
sleep 8

# 0. Speaker samples whose 48 hours are up go at launch.
[ ! -d "$DATA/meetings/$MEETING/samples" ] || fail "step 0: the due speaker samples are still there"
grep -q '"sample"' "$DATA/meetings/$MEETING/speakers.json" && fail "step 0: speakers.json still names a sample"
step "due speaker samples deleted at launch"

# 1. Both off: nothing changes.
[ "$(voices_in_meeting)" = "Alex Muster,Kim Beispiel,Speaker 3" ] \
  || fail "step 1: with the switch off, the meeting's voices changed: $(voices_in_meeting)"
[ "$(voices_in_profiles)" = "Alex Muster,Kim Beispiel,Jonas Weber" ] \
  || fail "step 1: with the switch off, remembered voices changed: $(voices_in_profiles)"
[ "$(clips)" = "dictation-a.wav meeting-a.wav meeting-b.wav " ] \
  || fail "step 1: with clips kept, clips changed: $(clips)"
step "with both choices off, nothing changed"

# 2. Turned on as `sokki config` does: the running app applies it.
jq '.settings.meetings.only_my_voice = true | .settings.meetings.meeting_clips = "none"' \
  "$DATA/settings_store.json" > "$backup/next.json"
cp "$backup/next.json" "$DATA/settings_store.json"
for _ in $(seq 1 20); do
  [ "$(voices_in_meeting)" = "Alex Muster" ] && [ "$(clips)" = "dictation-a.wav " ] && break
  sleep 0.5
done
[ "$(voices_in_meeting)" = "Alex Muster" ] \
  || fail "step 2: the meeting still keeps others' voices: $(voices_in_meeting)"
python3 -c "import json,sys; s=json.load(open(sys.argv[1])); assert [x['name'] for x in s]==['Alex Muster','Kim Beispiel','Speaker 3'], s" \
  "$DATA/meetings/$MEETING/speakers.json" || fail "step 2: speakers lost their names"
step "speakers.json keeps only the user's voice, every name stays"
[ "$(voices_in_profiles)" = "Alex Muster" ] \
  || fail "step 2: remembered voices of others stay: $(voices_in_profiles)"
[ "$(emails_kept)" = "kim@example.com,jonas@example.org" ] \
  || fail "step 2: addresses were lost: $(emails_kept)"
step "voice profiles keep only the user's voice, addresses stay"
[ "$(clips)" = "dictation-a.wav " ] || fail "step 2: clips left: $(clips)"
[ "$(manifest_sources)" = "dictation" ] || fail "step 2: manifest left: $(manifest_sources)"
step "meeting clips deleted, the dictation stays"
echo PASS
