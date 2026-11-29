#!/bin/bash
# Empty meetings leave the list (2026-11-29), in the test app ("Sokki Test",
# org.sokki.test), with made-up data only:
#   1. At start, a meeting with next to nothing said (2 words) and one where
#      nothing was recorded go to the Trash; a real one, one named by hand
#      and one whose transcription failed stay.
#   2. `sokki meeting delete ID` deletes a meeting through the socket, and
#      says so when there is no such meeting.
# For the stop itself (a meeting with 2 words gets no note), run
# scripts/test-meeting.sh with a short WAV; see docs/research/empty-meetings-2026-11.md.
#
#   scripts/test-dictation.sh --build    # the test app
#   scripts/test-empty-meetings.sh
#
# Safety: the app is started only with `open -g`, never from a shell;
# nothing touches Robin's Sokki or its data. Test files go to the Trash.
set -euo pipefail
W="$(cd "$(dirname "$0")/.." && pwd)"
ID="${TEST_ID:-org.sokki.test}"
TESTAPP="${TESTAPP:-$HOME/Applications/${TEST_NAME:-Sokki Test}.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
CLI="${SOKKI_CLI:-$W/crates/sokki/target/debug/sokki}"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL="$HOME/Library/Application Support/$REAL_ID/settings_store.json"
export SOKKI_DATA_DIR="$DATA"
unset SOKKI_SOCKET SOKKI_SCOPE SOKKI_HOOK SOKKI_APP_DATA
fails=0
ok() { echo "  ok    $*"; }
bad() { echo "  FAIL  $*"; fails=$((fails + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }
quit_app() {
  osascript -e "tell application id \"$ID\" to quit" 2>/dev/null || true
  for _ in $(seq 1 20); do pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0; sleep 0.5; done
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

[[ -d "$TESTAPP" ]] || { echo "no test app; run scripts/test-dictation.sh --build" >&2; exit 1; }
[[ -x "$CLI" ]] || (cd "$W/crates/sokki" && cargo build -q)
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then echo "tccutil in the app; stop" >&2; exit 1; fi
quit_app

echo "== made-up meetings in $DATA"
rm -rf "$DATA/meetings" "$DATA/notes"
M="$DATA/meetings"; N="$DATA/notes"
mkdir -p "$M" "$N"
note() { # id body
  printf '# Test\n\n## Zusammenfassung\n\n- Test.\n\n## Transkript\n\n%s\n' "$2" > "$N/$1.md"
}
note two '**[00:40] Speaker 1:** Okay gut.'
note real '**[00:03] Anna Test:** Wir schicken das Angebot morgen bis zehn Uhr raus.'
note named '**[00:05] Speaker 1:** Ja.'
note broken '**[00:05] Speaker 1:** Ja.'
for id in two real named broken nothing; do mkdir -p "$M/$id"; printf x > "$M/$id/mic.flac"; done
jq -n --arg n "$N" '[
  {id:"two", started_at:"2026-11-27T06:31:06+01:00", duration_s:41, status:{kind:"done"}, tracks:["mic.flac"], note_path:($n+"/two.md")},
  {id:"real", started_at:"2026-11-27T07:00:00+01:00", duration_s:60, status:{kind:"done"}, tracks:["mic.flac"], note_path:($n+"/real.md")},
  {id:"named", started_at:"2026-11-27T08:00:00+01:00", duration_s:30, status:{kind:"done"}, tracks:["mic.flac"], note_path:($n+"/named.md"), title:"Mein Test", title_by_hand:true},
  {id:"broken", started_at:"2026-11-27T09:00:00+01:00", duration_s:30, status:{kind:"done"}, tracks:["mic.flac"], note_path:($n+"/broken.md"), warnings:["Parts of the audio couldn'"'"'t be transcribed."]},
  {id:"nothing", started_at:"2026-11-29T04:47:37+01:00", duration_s:15, status:{kind:"failed", error:"Nothing was recorded."}, tracks:[]}
] | map({source_app:null, title:null, speakers:[], warnings:[], summary_missing:null, audio_deleted:false, online:null, title_by_hand:false, title_provisional:false, sample:false, mailed:null} + .)' > "$M/index.json"
jq --arg notes "$N" '.settings.onboarding_completed = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.phone_link_enabled = false
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.notes_dir = $notes' "$REAL" > "$DATA/settings_store.json"

echo "== start (open -g; test mode needs a microphone file: 3 s of silence, nothing is pasted)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ffmpeg -loglevel error -f lavfi -t 3 -i anullsrc=r=16000:cl=mono "$WORK/silence.wav"
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
rm -f "$DATA/sokki.sock"
open -g --env SOKKI_TEST_MIC="$WORK/silence.wav" --env SOKKI_TEST_HOLD_S=2 -a "$TESTAPP"
for _ in $(seq 1 60); do [[ -S "$DATA/sokki.sock" ]] && break; sleep 0.5; done
check "the app listens on its socket" '[[ -S "$DATA/sokki.sock" ]]'
ids() { jq -r '[.[].id] | sort | join(",")' "$M/index.json"; }
check "two words and nothing recorded left the list ($(ids))" '[[ "$(ids)" == "broken,named,real" ]]'
check "the 2-word note went to the Trash" '[[ ! -f "$N/two.md" && ! -d "$M/two" && ! -d "$M/nothing" ]]'
check "the real note stays" '[[ -f "$N/real.md" && -d "$M/real" ]]'
tail -c +"$FROM" "$LOG" | grep -E "moved to the Trash|but kept|empty note stays" | sed 's/^/    /' || true

echo "== sokki meeting delete"
check "delete a meeting" '"$CLI" meeting delete real'
check "it left the list ($(ids))" '[[ "$(ids)" == "broken,named" && ! -d "$M/real" ]]'
check "the note stays, as with the app's Delete" '[[ -f "$N/real.md" ]]'
check "an unknown id is an error" '! "$CLI" meeting delete no-such-meeting 2>/dev/null'
tail -c +"$FROM" "$LOG" | grep -E "delete via the local API" | sed 's/^/    /' || true

quit_app
echo "== $fails failure(s)"
exit $((fails > 0))
