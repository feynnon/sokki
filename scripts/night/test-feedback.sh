#!/usr/bin/env bash
# Background test: "Feedback" in the sidebar, end to end in the test app
# "Sokki Test" (org.sokki.test, its own data folder). A problem: type it,
# "Prepare ticket", the built-in model writes the report (the test app is
# set to Claude Code, which must see nothing before the yes), "May Sokki
# send this?", Send. Then a wish: no model, straight to the question. In
# test mode Sokki writes what it would send to feedback-test-sent.json
# instead of sending; this checks that file: kind, report, parts, no home
# folder, no user name. Prints PASS or the first step that failed.
#
# Off-screen window, Accessibility presses only (SOKKI_TEST_WINDOW=1): runs
# while Robin works. The model run is heavy: through the queue, with your
# own test app copy (TESTAPP), e.g.
#   ~/.local/bin/build-slot submit --name "feedback: e2e" -- env TESTAPP=… \
#     bash -c 'scripts/test-dictation.sh --build && scripts/night/test-feedback.sh'
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# TEST_ID/TEST_NAME/TESTAPP as for scripts/test-dictation.sh --build.
ID="${TEST_ID:-org.sokki.test}"
NAME="${TEST_NAME:-Sokki Test}"
TESTAPP="${TESTAPP:-$HOME/Applications/$NAME.app}"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
SENT="$DATA/feedback-test-sent.json"
USER_NAME="Mara Lind"

fail() { echo "FAIL: $*"; [ -n "${LOG:-}" ] && grep -h "Feedback" "$LOG" 2>/dev/null | tail -8; exit 1; }

[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
if ioreg -n Root -d1 -a 2>/dev/null | grep -A1 ScreenIsLocked | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app at $TESTAPP; build it: scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q feedback-test-sent <<<"$bin_strings" \
  || fail "the test app is older than Feedback; rebuild it: scripts/test-dictation.sh --build"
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
mkdir -p "$DATA"
if [ -f "$DATA/settings_store.json" ]; then
  cp -p "$DATA/settings_store.json" "$backup/settings_store.json"
  src="$backup/settings_store.json"
else
  # A new test app: Robin's settings, changed below like test-dictation.sh's.
  src="$REAL_DATA/settings_store.json"
fi
restore() {
  quit_test_app
  if [ -f "$backup/settings_store.json" ]; then cp -p "$backup/settings_store.json" "$DATA/settings_store.json"; fi
  rm -rf "$backup"
}
# Sokki's built-in language model, linked, not copied.
for f in gemma-4-E4B-it-Q4_K_M.gguf mtp-gemma-4-E4B-it.gguf; do
  if [[ -f "$REAL_DATA/meeting-models/llm/$f" && ! -f "$DATA/meeting-models/llm/$f" ]]; then
    mkdir -p "$DATA/meeting-models/llm"
    ln "$REAL_DATA/meeting-models/llm/$f" "$DATA/meeting-models/llm/"
  fi
done
trap restore EXIT
quit_test_app
rm -f "$SENT"

# English, the window shows, nothing reaches outside; the summaries' model
# is Claude Code, so the report must come from the built-in model.
jq --arg name "$USER_NAME" '.settings.onboarding_completed = true
  | .settings.app_language = "en"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.user_name = $name
  | .settings.meetings.llm_provider = "claude_cli"
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false' \
  "$src" > "$DATA/settings_store.json.new" 2>/dev/null \
  || fail "no settings to start from"
mv "$DATA/settings_store.json.new" "$DATA/settings_store.json"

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
LOG="$HOME/Library/Logs/$ID/sokki.log"

step() { echo "ok: $*"; }
check() { python3 - "$SENT" "$HOME" "$USER_NAME" "$1" <<'PY'
import json, sys
path, home, name, kind = sys.argv[1:]
raw = open(path).read()
b = json.loads(raw)
def bad(msg): print("bad: " + msg); sys.exit(1)
if b["kind"] != kind: bad(f"kind {b['kind']}")
if home in raw: bad("the home folder is in what goes out")
if name in raw: bad("the user's name is in what goes out")
parts = b["parts"]
for k in (["device", "setup", "usage"] if kind == "wish" else ["device", "setup", "settings", "usage"]):
    if not parts.get(k): bad(f"no {k} part")
if not any(l.startswith("Sokki 0.") for l in parts["device"]): bad("no version line")
if kind == "wish":
    if b["report"] is not None or "log" in parts or "settings" in parts: bad("a wish carries a report, log or settings")
else:
    r = b["report"]
    if not r or not r["title"] or not r["summary"]: bad(f"no report: {r}")
    if not b["written_by"]: bad("no model named")
    if "claude" in b["written_by"].lower(): bad(f"written by {b['written_by']}, a cloud model")
    print("report title:", r["title"])
    print("written by:", b["written_by"])
print("parts:", {k: len(v) for k, v in parts.items()})
PY
}

# --- a problem --------------------------------------------------------------
"$ax" "$pid" press "Feedback" 30 || fail "step 1: no Feedback row in the sidebar"
"$ax" "$pid" wait "Feedback to Sokki" 5 || fail "step 1: the window did not open"
"$ax" "$pid" set "AXTextArea=Your words" "Dictations don't arrive in Slack since this morning. In Notes they do." \
  || fail "step 2: could not type the problem"
t0=$(date +%s)
"$ax" "$pid" press "Prepare ticket" 5 || fail "step 2: no \"Prepare ticket\""
"$ax" "$pid" wait "Sokki is looking*" 5 || fail "step 3: the steps did not show"
step "Sokki is looking (steps on screen)"
"$ax" "$pid" press "Continue in the background" 5 || fail "step 3: no \"Continue in the background\""
"$ax" "$pid" wait "Looking…" 5 || fail "step 3: the sidebar does not say Sokki is looking"
step "goes on in the background, the sidebar says so"
"$ax" "$pid" wait "May Sokki send this?" 240 || fail "step 4: no question within 4 minutes"
step "the question opened by itself after $(( $(date +%s) - t0 )) s"
"$ax" "$pid" wait "written by *" 2 || fail "step 4: no report from the model (see the log lines below)"
"$ax" "$pid" press "Send" 5 || fail "step 5: no Send"
"$ax" "$pid" wait "Sent · F-TEST" 30 || fail "step 5: not sent"
check bug || fail "step 6: what goes out is wrong"
step "sent: report from the built-in model, no home folder, no name"
# A bounty (Robin 16.12.): offered after sending, since the test app has no
# supporter code. Test mode opens no browser; it writes the page it would open.
BOUNTY="${SENT%/*}/feedback-test-bounty.json"
rm -f "$BOUNTY"
"$ax" "$pid" wait "Put a bounty on it?" 5 || fail "step 6: no bounty offered"
"$ax" "$pid" press "€5" 5 || fail "step 6: no €5 chip"
"$ax" "$pid" press "Send bounty · €5" 5 || fail "step 6: no \"Send bounty · €5\""
"$ax" "$pid" wait "Thank you! €5 bounty on F-TEST*" 15 || fail "step 6: the bounty didn't show as paid"
grep -q 'sokki.org/sponsor/#bounty=5&ticket=F-TEST&t=' "$BOUNTY" || fail "step 6: wrong sponsor page in $BOUNTY"
step "bounty: €5 chosen, the sponsor page it would open is right, shown as paid"
"$ax" "$pid" press "Done" 5 || fail "step 6: no Done"

# --- a wish ------------------------------------------------------------------
rm -f "$SENT"
"$ax" "$pid" press "Feedback" 10 || fail "step 7: no Feedback row"
"$ax" "$pid" press "I wish Sokki could…" 5 || fail "step 7: no wish choice"
"$ax" "$pid" set "AXTextArea=Your words" "A weekly digest of open tasks on Monday morning." \
  || fail "step 7: could not type the wish"
t1=$(date +%s)
"$ax" "$pid" press "Prepare ticket" 5 || fail "step 7: no \"Prepare ticket\""
"$ax" "$pid" wait "May Sokki send this?" 15 || fail "step 8: no question for the wish"
step "the wish's question after $(( $(date +%s) - t1 )) s"
"$ax" "$pid" press "Send" 5 || fail "step 8: no Send"
"$ax" "$pid" wait "Sent · F-TEST" 30 || fail "step 8: not sent"
check wish || fail "step 9: what goes out for the wish is wrong"
step "wish sent: device, setup, usage; no report, no log"
grep -h "Feedback: " "$LOG" | tail -6
echo "PASS"
