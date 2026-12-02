#!/usr/bin/env bash
# Background test: the notes space ("Notes ⇧⌘N", Notizraum A, Robin
# 2 Dec 2026) in the real window of the test app "Sokki Test"
# (org.sokki.test, its own data folder). A made-up notes folder with
# subfolders and a [[link]]; a made-up standalone note from before the space.
# Checks: the sidebar row opens the space; the tree shows the folder; a note
# opens; an edit made outside Sokki shows in the window within seconds; a
# new file from outside shows in the tree; "New note" writes a file; the old
# standalone note was copied into the folder once; "Sokki" leads back.
# Prints PASS or the first step that failed.
#
# Never touches /Applications/Sokki.app, Robin's data or any real vault:
# the notes folder is made up inside the test app's data folder, and the
# test app's settings and meeting index are backed up first and put back
# afterwards. Runs in the background, also while Robin works: the window is
# off-screen and never focused (SOKKI_TEST_WINDOW=1), and the helper presses
# buttons through Accessibility, no mouse, no keyboard. It refuses while
# Robin's Sokki records or processes a meeting. Run it through the queue:
#   ~/.local/bin/build-slot submit --name "<task>: notes space test" -- scripts/night/test-notes-space.sh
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
VAULT="$DATA/night-notes-space"
NOTE_ID=note-20261201-090000-000

fail() { echo "FAIL: $*"; exit 1; }

# --- refusals -------------------------------------------------------------
[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then. Run it while the Mac is unlocked."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q notes_space_open <<<"$bin_strings" \
  || fail "the test app is older than the notes space; rebuild it: scripts/test-dictation.sh --build"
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

backup="$(mktemp -d)"
for f in settings_store.json meetings/index.json; do
  if [ -f "$DATA/$f" ]; then mkdir -p "$backup/$(dirname "$f")"; cp -p "$DATA/$f" "$backup/$f"; fi
done
restore() {
  quit_test_app
  for f in settings_store.json meetings/index.json; do
    if [ -f "$backup/$f" ]; then cp -p "$backup/$f" "$DATA/$f"; else rm -f "$DATA/$f"; fi
  done
  rm -rf "$DATA/meetings/$NOTE_ID" "$VAULT" "$backup"
}
trap restore EXIT
quit_test_app

# --- a made-up notes folder and an old standalone note --------------------
rm -rf "$VAULT"
mkdir -p "$VAULT/Projects/Garden" "$VAULT/.obsidian"
echo '{}' > "$VAULT/.obsidian/app.json"
printf '%s\n' "Foundation before the frost. Compare the [[Wood offers]] first." "" \
  "## Open" "- [ ] Ask about the permit" > "$VAULT/Projects/Garden/Plan.md"
printf '%s\n' "Larch or Douglas fir." > "$VAULT/Projects/Garden/Wood offers.md"
printf '%s\n' "- Milk" "- Apples" > "$VAULT/Shopping.md"
mkdir -p "$DATA/meetings/$NOTE_ID"
printf '%s\n' "Old standalone note" "with a second line" > "$DATA/meetings/$NOTE_ID/notes.md"
python3 - "$DATA" "$NOTE_ID" <<'PY'
import json, sys, datetime
data, nid = sys.argv[1:]
path = f"{data}/meetings/index.json"
try:
    index = json.load(open(path))
except FileNotFoundError:
    index = []
index = [r for r in index if r.get("id") != nid]
index.insert(0, {
    "id": nid, "started_at": datetime.datetime.now().astimezone().isoformat(),
    "duration_s": 0.0, "status": {"kind": "done"}, "tracks": [], "source_app": None,
    "title": "Old standalone note", "note_path": None, "speakers": [], "warnings": [],
    "summary_missing": None, "audio_deleted": False, "online": None, "note_only": True,
})
json.dump(index, open(path, "w"))
PY

jq --arg vault "$VAULT" '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.notes_space_dir = $vault
  | .settings.notes_space_imported = []
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.phone_link_enabled = false' \
  "${backup}/settings_store.json" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once"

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
"$ax" "$pid" wait "Meetings" 30 || fail "step 1: the window has no Meetings row"
"$ax" "$pid" press "Notes ⇧⌘N" 10 \
  || fail "step 1: no \"Notes ⇧⌘N\" row in the sidebar"
"$ax" "$pid" wait "Projects" 10 || fail "step 2: the tree does not show the made-up folder"
"$ax" "$pid" gone "Meeting starten*" 2 && "$ax" "$pid" gone "Start meeting*" 2 \
  || fail "step 2: the recording bar still shows inside the notes space"
step "the space is open, the bar is gone"
[ -f "$VAULT/Old standalone note.md" ] || fail "step 3: the old standalone note was not copied into the folder"
grep -q "with a second line" "$VAULT/Old standalone note.md" || fail "step 3: the copy lacks the note's text"
"$ax" "$pid" wait "Old standalone note" 5 || fail "step 3: the copied note is not in the tree"
step "the old standalone note is a file in the folder"

# The tree remembers open folders from an earlier run: open only what is
# closed.
"$ax" "$pid" wait "Garden" 1 || "$ax" "$pid" press "Projects" 5 || fail "step 4: could not open Projects"
"$ax" "$pid" wait "Plan" 1 || "$ax" "$pid" press "Garden" 5 || fail "step 4: could not open Garden"
"$ax" "$pid" press "Plan" 5 || fail "step 4: could not open Plan"
"$ax" "$pid" wait "Foundation before the frost*" 10 || fail "step 4: the note's text is not shown"
step "a note opens with its text"

t0=$(python3 -c 'import time; print(time.time())')
printf '%s\n' "Changed outside Sokki." > "$VAULT/Projects/Garden/Plan.md"
"$ax" "$pid" wait "Changed outside Sokki*" 10 || fail "step 5: an edit from outside does not show"
t1=$(python3 -c 'import time; print(time.time())')
step "an outside edit shows after $(python3 -c "print(round($t1-$t0,1))") s"
printf '%s\n' "x" > "$VAULT/From Obsidian.md"
"$ax" "$pid" wait "From Obsidian" 10 || fail "step 6: a new file from outside is not in the tree"
step "a new file from outside shows in the tree"

"$ax" "$pid" press "New note" 5 || fail "step 7: no \"New note\" button"
for _ in $(seq 1 20); do [ -f "$VAULT/Projects/Garden/Untitled.md" ] && break; sleep 0.25; done
[ -f "$VAULT/Projects/Garden/Untitled.md" ] || fail "step 7: \"New note\" wrote no file next to the open note"
step "\"New note\" writes Untitled.md next to the open note"

"$ax" "$pid" press "Back to Sokki" 5 || fail "step 8: no \"‹ Sokki\" back button"
"$ax" "$pid" wait "Meetings" 5 || fail "step 8: back did not show Sokki's sidebar"
step "\"Sokki\" leads back"

# Opening again must not copy the old note a second time.
"$ax" "$pid" press "Notes ⇧⌘N" 5 || fail "step 9: no Notes row"
sleep 1
[ ! -f "$VAULT/Old standalone note 2.md" ] || fail "step 9: the old note was copied twice"
step "the old note is copied once"
grep -h "Notes space" "$HOME/Library/Logs/$ID/"*.log 2>/dev/null | tail -3 || true
echo "PASS"
