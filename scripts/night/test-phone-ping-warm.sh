#!/bin/bash
# Background test, no window: the phone keyboard opening (its Ping) must not
# load the dictation cleanup model (Gemma, ~5 GB); a phone dictation must.
# On 3.12.2026 every keyboard open loaded it, 7 times in 5 hours for one
# dictation (docs/research/cleanup-load-on-ping-2026-12.md).
#
# Runs Sokki Test (test mode, SOKKI_TEST_AUTO: nothing is pressed) with the
# phone link on and a made-up phone paired, then plays the phone with the
# sokki-link examples:
#   1. ping as the phone, wait 20 s: the speech model loads, Gemma doesn't;
#   2. dictate a `say` clip as the phone: Gemma starts ("a phone dictation
#      started") and the dictation comes back cleaned.
#
#   scripts/test-dictation.sh --build          # the test app, once per change
#   (cd crates/sokki-link && cargo build --examples)
#   scripts/night/test-phone-ping-warm.sh
#
# Never touches Robin's Sokki: its settings are only read, its cleanup model
# is hard-linked, not copied.
set -euo pipefail

REPO="$(cd "$(dirname "$0")/../.." && pwd)"
ID=org.sokki.test
TESTAPP="$HOME/Applications/Sokki Test.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL="$HOME/Library/Application Support/$REAL_ID"
EX="${CARGO_TARGET_DIR:-$REPO/crates/sokki-link/target}/debug/examples"
[[ -x "$EX/ping" ]] || EX="$HOME/.cache/sokki-link-target/debug/examples"
[[ -x "$EX/ping" && -x "$EX/dictate" && -x "$EX/keys" ]] \
  || { echo "Build the link examples: (cd crates/sokki-link && cargo build --examples)" >&2; exit 1; }
[[ -d "$TESTAPP" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }

quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do
    pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0
    sleep 0.5
  done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

WORK="$(mktemp -d)"
trap 'quit_test_app; rm -rf "$WORK"' EXIT

# Made-up keys: this Mac (test app) and one phone, paired.
read -r MAC_SECRET MAC_ID < <("$EX/keys")
read -r PHONE_SECRET PHONE_ID < <("$EX/keys")
printf '%s' "$PHONE_SECRET" > "$WORK/phone_key.txt"

quit_test_app
mkdir -p "$DATA"
jq '.settings.onboarding_completed = true
  | .settings.dictation_cleanup_enabled = true
  | .settings.start_hidden = true
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.phone_link_enabled = true' \
  "$REAL/settings_store.json" > "$DATA/settings_store.json"
jq -n --arg key "$MAC_SECRET" --arg phone "$PHONE_ID" \
  '{code: "TEST-CODE-ABCD", key: $key,
    phones: [{id: $phone, name: "Test phone", paired_at: "2026-12-03T00:00:00Z"}]}' \
  > "$DATA/phone_link.json"
for f in gemma-4-E4B-it-Q4_K_M.gguf mtp-gemma-4-E4B-it.gguf; do
  [[ -f "$REAL/meeting-models/llm/$f" ]] || { echo "Sokki has no cleanup model ($f)" >&2; exit 1; }
  mkdir -p "$DATA/meeting-models/llm"
  [[ -f "$DATA/meeting-models/llm/$f" ]] || ln "$REAL/meeting-models/llm/$f" "$DATA/meeting-models/llm/"
done

# A made-up dictation, spoken by `say` into a file (silent).
say -v Anna -o "$WORK/say.aiff" "Hallo, das ist ein Test. Ich diktiere vom Handy aus, und der Mac räumt den Text auf."
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/say.aiff" "$WORK/say.wav"

FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
since() { tail -c +"$FROM" "$LOG" 2>/dev/null || true; }
# grep on a copy: `since | grep -q` ends the pipe early, and pipefail calls that a failure.
has() { grep -qE "$1" <<<"$(since)"; }
open -g --env SOKKI_TEST_MIC="$WORK/say.wav" --env SOKKI_TEST_AUTO=1 -a "$TESTAPP"
for _ in $(seq 1 60); do
  has "Phone link: reachable as $MAC_ID" && break
  sleep 0.5
done
has "Phone link: reachable as $MAC_ID" || { echo "FAIL: the test app's phone link did not start" >&2; exit 1; }

FAIL=0
echo "== 1. The keyboard opens (Ping), then 20 s of nothing"
SOKKI_KEY_FILE="$WORK/phone_key.txt" "$EX/ping" "$MAC_ID"
sleep 20
if has "Loaded transcribe-cpp model"; then
  echo "ok: the speech model loads"
else
  echo "FAIL: the speech model did not load on the ping"; FAIL=1
fi
if has "Dictation cleanup: starting the model|Built-in model gemma"; then
  echo "FAIL: the ping loaded the cleanup model:"; since | grep -E "Dictation cleanup: starting|Built-in model gemma"; FAIL=1
else
  echo "ok: the cleanup model did not load"
fi

echo "== 2. A phone dictation"
"$EX/dictate" "$PHONE_SECRET" "$MAC_ID" "$WORK/say.wav" --now | tail -3
for _ in $(seq 1 60); do
  has "Phone dictation clean" && break
  sleep 0.5
done
since | grep -E "Dictation cleanup: starting the model|Built-in model gemma|Phone dictation clean|Phone link: dictation" | cut -c1-200
has "Dictation cleanup: starting the model: a phone dictation started" \
  || { echo "FAIL: the dictation did not start the cleanup model"; FAIL=1; }
has "Phone dictation cleaned up" \
  || { echo "FAIL: the phone dictation was not cleaned up"; FAIL=1; }

quit_test_app
sleep 2
if pgrep -f "^$TESTAPP/Contents/Resources/resources/llm/llama-server" >/dev/null; then
  echo "FAIL: a language model server outlived the app"; FAIL=1
fi
[[ $FAIL == 0 ]] && echo "PASS" || { echo "FAILED"; exit 1; }
