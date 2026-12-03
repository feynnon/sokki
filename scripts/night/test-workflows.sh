#!/usr/bin/env bash
# Background test of the Workflows page in the real app (card
# workflows-page, design E2): Sokki Test's window, off-screen, pressed
# through Accessibility (no mouse, no keyboard; runs while Robin works).
#
#  1. "Get my tasks done" switched on: the app writes the sokki-tasks hook
#     into the test's hooks.toml.
#  2. What the agent prepared (a made-up prepared.json): "Send" on the mail
#     (SOKKI_TEST_MAIL_DRY: no mail leaves) and "Done" on the note mark both
#     done in prepared.json.
#  3. "New workflow": a description goes to the person's real Claude Code
#     (about 30 s, a few cents of their subscription), which writes a hook
#     switched off and tests it; "Switch on" turns it on in hooks.toml.
#     SKIP_CHAT=1 leaves this step out.
#
# Never touches /Applications/Sokki.app, Robin's data or his hooks: the
# test app has its own data folder (backed up and put back), hooks come
# from a scratch folder (SOKKI_HOOKS_DIR), and "Install the skill" is not
# pressed. Run it through the queue so no other test restarts the app:
#   ~/.local/bin/build-slot submit --name "<task>: workflows test" -- scripts/night/test-workflows.sh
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
MEETING=wf-test-20261202
HOOKS="$DATA/night-hooks"
HSTATE="$DATA/night-hooks-state"

fail() { echo "FAIL: $*"; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: scripts/test-dictation.sh --build"
grep -q workflows_view <<<"$(strings "$TESTAPP/Contents/MacOS/sokki")" \
  || fail "the test app is older than the Workflows page; rebuild it: scripts/test-dictation.sh --build"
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
[ -f "$DATA/settings_store.json" ] && cp -p "$DATA/settings_store.json" "$backup/settings_store.json"
restore() {
  quit_test_app
  if [ -f "$backup/settings_store.json" ]; then cp -p "$backup/settings_store.json" "$DATA/settings_store.json"; fi
  rm -rf "$DATA/workflows/$MEETING" "$HOOKS" "$HSTATE" "$backup"
}
trap restore EXIT
quit_test_app

# A made-up meeting's prepared things, and an empty hooks folder.
rm -rf "$HOOKS" "$HSTATE"
mkdir -p "$DATA/workflows/$MEETING" "$HOOKS" "$HSTATE"
cat > "$DATA/workflows/$MEETING/prepared.json" <<'JSON'
{"v": 1, "meeting_id": "wf-test-20261202", "title": "Workflow test", "at": "2026-12-02T10:40:00+01:00",
 "agent": "Claude Code", "model": "", "seconds": 1.0, "items": [
  {"id": "1", "task": "Ask for a quote", "kind": "mail", "title": "Quote request (test)", "summary": "A made-up draft.",
   "to": ["quotes@example.org"], "subject": "Quote", "body": "Hello,\n\nplease send a quote.\n", "file": "", "status": "waiting"},
  {"id": "2", "task": "Find the venue", "kind": "note", "title": "Venue note (test)", "summary": "Nothing found.",
   "to": [], "subject": "", "body": "", "file": "", "status": "waiting"}]}
JSON
status_of() {
  python3 -c "import json,sys; p=json.load(open(sys.argv[1])); print([i['status'] for i in p['items'] if i['id']==sys.argv[2]][0])" \
    "$DATA/workflows/$MEETING/prepared.json" "$1"
}
hook_on() {
  python3 - "$HOOKS/hooks.toml" "$1" <<'PY'
import sys, tomllib
try:
    d = tomllib.load(open(sys.argv[1], "rb"))
except FileNotFoundError:
    print("missing"); sys.exit()
h = [x for x in d.get("hook", []) if x["name"] == sys.argv[2]]
print("missing" if not h else ("on" if h[0].get("enabled", True) else "off"))
PY
}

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

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 \
  --env SOKKI_HOOKS_DIR="$HOOKS" --env SOKKI_HOOKS_STATE="$HSTATE" --env SOKKI_TEST_MAIL_DRY=1 \
  -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "Sokki Test did not start"

step() { echo "ok: $*"; }
"$ax" "$pid" press "Workflows" 20 || fail "step 1: no Workflows in the sidebar"
"$ax" "$pid" wait "Note ready" 15 || { "$ax" "$pid" dump | head -80; fail "step 1: the Workflows page did not open"; }
step "the Workflows page is open"

# 1. The default, on.
"$ax" "$pid" press "AXCheckBox=Get my tasks done" 5 || fail "step 2: no switch for Get my tasks done"
for _ in $(seq 1 20); do [ "$(hook_on sokki-tasks)" = on ] && break; sleep 0.5; done
[ "$(hook_on sokki-tasks)" = on ] || {
  "$ax" "$pid" dump | grep -n -i -E "task|checkbox|claude|codex" | head -40
  fail "step 2: hooks.toml has no sokki-tasks hook switched on ($(hook_on sokki-tasks))"
}
grep -q '"\$SOKKI_BIN" workflow tasks --agent' "$HOOKS/hooks.toml" || fail "step 2: the hook's run line is not Sokki's"
step "Get my tasks done is on, its hook in hooks.toml"

# 2. Approve what was prepared.
"$ax" "$pid" press "Review" 10 || fail "step 3: no Review button (the prepared things don't show)"
"$ax" "$pid" wait "Quote request (test)" 5 || fail "step 3: the prepared mail is not in the panel"
"$ax" "$pid" press "Send" 5 || fail "step 3: no Send on the mail"
for _ in $(seq 1 20); do [ "$(status_of 1)" = done ] && break; sleep 0.5; done
[ "$(status_of 1)" = done ] || fail "step 3: the mail is $(status_of 1), expected done"
"$ax" "$pid" press "Done" 5 || fail "step 3: no Done on the note"
for _ in $(seq 1 20); do [ "$(status_of 2)" = done ] && break; sleep 0.5; done
[ "$(status_of 2)" = done ] || fail "step 3: the note is $(status_of 2), expected done"
step "the mail was sent (dry) and the note marked done"

# 3. A new workflow by chat, with the real Claude Code.
if [ "${SKIP_CHAT:-}" = 1 ]; then
  echo "skipped: the chat (SKIP_CHAT=1)"
else
  "$ax" "$pid" press "New workflow" 5 || fail "step 4: no New workflow button"
  "$ax" "$pid" set "Describe your workflow …" "After every meeting, append the meeting's title and date as one line to the file meetings-log.txt in the hooks folder" \
    || fail "step 4: could not type into the chat field"
  sleep 0.5
  "$ax" "$pid" press "Send" 5 || fail "step 4: no Send button in the chat"
  "$ax" "$pid" wait "Switch on" 240 || fail "step 4: no workflow card within 4 minutes"
  name="$(python3 - "$HOOKS/hooks.toml" <<'PY'
import sys, tomllib
d = tomllib.load(open(sys.argv[1], "rb"))
print([h["name"] for h in d.get("hook", []) if h["name"] != "sokki-tasks"][0])
PY
)"
  [ "$(hook_on "$name")" = off ] || fail "step 4: the new hook $name is $(hook_on "$name"), expected off"
  step "the agent wrote $name, switched off"
  "$ax" "$pid" press "Switch on" 5 || fail "step 5: could not press Switch on"
  for _ in $(seq 1 20); do [ "$(hook_on "$name")" = on ] && break; sleep 0.5; done
  [ "$(hook_on "$name")" = on ] || fail "step 5: $name is $(hook_on "$name") after Switch on"
  step "Switch on turned $name on"
fi
echo PASS
