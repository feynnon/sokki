#!/bin/bash
# End-to-end test of `sokki doctor` and readiness.json (src-tauri/src/readiness.rs,
# crates/sokki/src/doctor.rs) against a test app, without a person: the app in headless test mode
# with a fresh data folder, then
#   - the app writes readiness.json at start; it holds codes only, never text
#   - `sokki doctor --json` asks the running app and agrees with the file
#   - a made-up problem (`<data>/test-readiness`, test mode only) reaches the file within seconds,
#     the doctor says it in words with its fix and exits 1; `--fix` has the app do it (logged only
#     in test mode: never System Settings or a window)
#   - taking it away rewrites the file
#   - with the app quit, the doctor says "not running", the start command, and the last state
#
#   TEST_ID=org.sokki.testdoctor "TEST_NAME=Sokki Test Doctor" scripts/test-dictation.sh --build  # once
#   scripts/test-doctor.sh
#
# Its own test app and data folder. Started only with `open -g`; quit by a signal to its own path.
# Never touches the installed Sokki or its data. OUT=<file> keeps the doctor's text output.
set -uo pipefail
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
W="$(cd "$(dirname "$0")/.." && pwd)"
S="$(mktemp -d)"
trap 'rm -rf "$S"' EXIT
CLI="$W/target/cli/debug/sokki"
(cd "$W/crates/sokki" && CARGO_TARGET_DIR="$W/target/cli" cargo build -q) || { echo "can't build the CLI"; exit 1; }
ID="${TEST_ID:-org.sokki.testdoctor}"
TESTAPP="$HOME/Applications/${TEST_NAME:-Sokki Test Doctor}.app"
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
codes() { jq -r '[.problems[].code] | sort | join(",")' "$@"; }

[[ -d "$TESTAPP" ]] || { echo "no test app at $TESTAPP"; exit 1; }
if strings "$TESTAPP/Contents/MacOS/sokki" | grep -q /usr/bin/tccutil; then echo "tccutil in the app; stop"; exit 1; fi
quit_app

echo "== made-up setup in $DATA"
rm -rf "$DATA"
mkdir -p "$DATA"
mkdir -p "$S/cli" && cp "$W/scripts/fake-llm-cli" "$S/cli/claude" && chmod +x "$S/cli/claude"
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
# One second of silence: test mode needs a microphone file.
python3 -c 'import wave; w=wave.open("'"$S"'/silence.wav","wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000); w.writeframes(b"\0\0"*16000); w.close()'

echo "== app not running yet"
out=$("$CLI" doctor); code=$?
echo "$out" | sed 's/^/    /'
check "not running: exit 1" '[[ $code == 1 ]]'
check "not running: says how to start it" 'echo "$out" | grep -q "open -g -a Sokki"'

echo "== start (open -g, test mode)"
FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
open -g --env SOKKI_TEST_MIC="$S/silence.wav" -a "$TESTAPP"
for _ in $(seq 1 60); do [[ -f "$DATA/readiness.json" ]] && break; sleep 0.5; done
check "readiness.json written at start" '[[ -f "$DATA/readiness.json" ]]'
echo "    $(jq -c . "$DATA/readiness.json")"
check "it holds codes only (code, level, fix, free_bytes, newest, state)" \
  'jq -e "[.problems[] | keys[] | select(IN(\"code\",\"level\",\"fix\",\"free_bytes\",\"newest\",\"state\") | not)] | length == 0" "$DATA/readiness.json" >/dev/null'
check "no names, paths or keys in it" '! grep -qiE "Ich|/Users/|notes|sk-|key" "$DATA/readiness.json"'
# The real states of this test app (Sokki Test's own permissions; the speech model the app picked from
# the shared models folder). A missing model is a unit test (readiness::tests::speech_model_states):
# the app picks a downloaded one by itself.
for _ in $(seq 1 30); do [[ -S "$DATA/sokki.sock" ]] && break; sleep 0.5; done
j=$("$CLI" doctor --json)
check "doctor --json: the app answers" 'echo "$j" | jq -e ".running == true and (.version | length > 0)" >/dev/null'
check "doctor --json agrees with readiness.json" '[[ "$(echo "$j" | codes)" == "$(codes "$DATA/readiness.json")" ]]'

echo "== a made-up problem: the shortcut"
echo shortcut > "$DATA/test-readiness"
for _ in $(seq 1 20); do jq -e 'any(.problems[]; .code == "shortcut")' "$DATA/readiness.json" >/dev/null 2>&1 && break; sleep 0.5; done
check "readiness.json follows within seconds" 'jq -e "any(.problems[]; .code == \"shortcut\")" "$DATA/readiness.json" >/dev/null'
out=$("$CLI" doctor); code=$?
echo "$out" | sed 's/^/    /'
[[ -n "${OUT:-}" ]] && echo "$out" > "$OUT"
check "doctor says it in words" 'echo "$out" | grep -q "Shortcut: The dictation shortcut isn.t registered"'
check "with its fix" 'echo "$out" | grep -q "Fix: sokki doctor --fix shortcut"'
check "exit 1 while there are errors" '[[ $code == 1 ]]'
check "Accessibility is reported as the app's own, never the terminal's" \
  '! jq -e "any(.problems[]; .code == \"accessibility\")" "$DATA/readiness.json" >/dev/null || echo "$out" | grep -q "Sokki.s own permission"'
fx=$("$CLI" doctor --fix shortcut); fcode=$?
check "--fix: the app takes it ($fx)" '[[ $fcode == 0 ]]'
for _ in $(seq 1 10); do tail -c +"$FROM" "$LOG" | grep -q "Test mode: would fix shortcut" && break; sleep 0.5; done
check "--fix: done by the app (logged in test mode)" 'tail -c +"$FROM" "$LOG" | grep -q "Test mode: would fix shortcut"'
check "--fix of an unknown code fails" '! "$CLI" doctor --fix no_such_thing >/dev/null 2>&1'

rm -f "$DATA/test-readiness"
for _ in $(seq 1 20); do jq -e 'any(.problems[]; .code == "shortcut") | not' "$DATA/readiness.json" >/dev/null 2>&1 && break; sleep 0.5; done
check "fixed: readiness.json drops it" 'jq -e "any(.problems[]; .code == \"shortcut\") | not" "$DATA/readiness.json" >/dev/null'
n=$(tail -c +"$FROM" "$LOG" | grep -c "Readiness: ")
check "written only on change ($n log lines for 3 states)" '[[ $n -ge 3 && $n -le 4 ]]'

echo "== quit"
quit_app
out=$("$CLI" doctor); code=$?
echo "$out" | sed 's/^/    /'
check "quit: not running, last state shown" 'echo "$out" | grep -q "is not running. As it last saw" && echo "$out" | grep -q "Speech model"'
check "quit: exit 1" '[[ $code == 1 ]]'

echo
if [[ $fails == 0 ]]; then echo "ALL OK"; else echo "$fails FAILED"; fi
exit $((fails > 0))
