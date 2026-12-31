#!/usr/bin/env bash
# Night test: a real dictation into a Chromium page (the engine of T3 Code and
# every Electron app) whose focus moves off the message field while it runs
# (29 Dec 2026: the paste into T3 Code went nowhere). The test app starts the
# dictation with the composer focused, the page moves the focus to a button,
# the dictation stops, Sokki gives the field the focus back
# (instant_paste::PasteField::refocus) and pastes with a real Cmd+V.
# Per case it records:
#   in_field   the composer holds the dictated text
#   ms         stop of the dictation → text in the composer (page clock)
#   refocus    Sokki's "Paste field: …" log lines
# Cases: the focus moved to a button (must land in the composer), the focus
# stayed (lands there too), another field chosen (lands in that field).
#
# The page runs in "Google Chrome for Testing" (Playwright's, its own
# profile), never Robin's Chrome. Uses only the test app "Sokki Test Terminal"
# (org.sokki.test.speakers, which has Accessibility), never
# /Applications/Sokki.app. Build it from this branch first:
#   TEST_ID=org.sokki.test.speakers TEST_NAME="Sokki Test Terminal" \
#     scripts/test-dictation.sh --build
#
# Takes the front window and pastes into it: run ONLY at night (from 23:30,
# .claude/rules/testing.md). Guards: screen unlocked, idle ≥ 600 s, no
# meeting recording/processing, no other test app of this id running
# (they share its data and log; FORCE=1 skips the guards).
#   NOT_BEFORE=23:30 scripts/night/test-refocus-paste.sh
set -uo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
ID=org.sokki.test.speakers
TESTAPP="${TESTAPP:-$HOME/Applications/Sokki Test Terminal.app}"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL="$HOME/Library/Application Support/org.sokki.app"
out="${OUT:-${SOKKI_EVALS:-$HOME/sokki-evals}/runs/night/refocus-paste-$(date +%Y%m%d-%H%M)}"
mkdir -p "$out"
exec > >(tee -a "$out/run.log") 2>&1
web="$HOME/PycharmProjects/backstage/src/web.ts"
port=9334
export BACKSTAGE_CDP="http://127.0.0.1:$port"
cft=$(ls -d "$HOME"/Library/Caches/ms-playwright/chromium-*/chrome-mac-arm64/"Google Chrome for Testing.app" 2>/dev/null | tail -1)

# ---- guards -----------------------------------------------------------------
if [ -n "${NOT_BEFORE:-}" ]; then
  while [ "$(date +%H)" -ge 12 ] && [ "$(date +%H%M)" -lt "${NOT_BEFORE/:/}" ]; do sleep 60; done
fi
locked_bin="${TMPDIR:-/tmp}/sokki-screen-locked"
[ -x "$locked_bin" ] || swiftc -O "$root/scripts/night/screen_locked.swift" -o "$locked_bin"
if [ -z "${FORCE:-}" ]; then
  [ "$("$locked_bin")" = 1 ] && { echo "SKIP: screen locked"; exit 3; }
  idle=$(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1e9); exit}')
  [ "${idle:-0}" -ge 600 ] || { echo "SKIP: idle ${idle}s < 600s"; exit 3; }
  if grep -q '"kind": *"\(recording\|processing\)"' "$REAL/meetings/index.json" 2>/dev/null; then
    echo "SKIP: a meeting records or processes"; exit 3
  fi
fi
[ -d "$TESTAPP" ] || { echo "FAIL: no $TESTAPP; build it (see the header)"; exit 1; }
# Our own copy (same id and signature, so the same Accessibility grant): other sessions use
# the shared test app, and this script quits only the copy it started.
mkdir -p "$out/app"
ditto "$TESTAPP" "$out/app/$(basename "$TESTAPP")"
TESTAPP="$out/app/$(basename "$TESTAPP")"
[ -n "$cft" ] || { echo "FAIL: no Chrome for Testing in the Playwright cache"; exit 1; }
if [ -z "${FORCE:-}" ] && pgrep -f "Sokki Test Terminal.app/Contents/MacOS/" >/dev/null; then
  echo "SKIP: another session runs Sokki Test Terminal"; exit 3
fi

# ---- the dictation ----------------------------------------------------------
say -v Anna -o "$out/say.aiff" "Kurze Notiz für das Team. Der Bericht kommt morgen früh."
afconvert -f WAVE -d LEI16@16000 -c 1 "$out/say.aiff" "$out/say.wav"
len=$(afinfo "$out/say.wav" | awk '/estimated duration/ {print $3}')
# room for the start, Sokki keeping the field (up to 2.5 s) and the focus move before the stop
hold=$(echo "$len + 5" | bc)
mkdir -p "$DATA"
jq '.settings.onboarding_completed = true
  | .settings.dictation_cleanup_enabled = true
  | .settings.dictation_cleanup_cli = false
  | .settings.start_hidden = true | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false | .settings.show_tray_icon = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.phone_link_enabled = false' \
  "$REAL/settings_store.json" > "$DATA/settings_store.json"
quit_test_app() {
  pkill -TERM -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || return 0
  for _ in $(seq 1 10); do pgrep -f "^$TESTAPP/Contents/MacOS/" >/dev/null || return 0; sleep 0.5; done
  pkill -KILL -f "^$TESTAPP/Contents/MacOS/" 2>/dev/null || true
}

# ---- the page ---------------------------------------------------------------
cp "$root/crates/sokki-autocorrect/examples/lab/refocus.html" "$out/page.html"
"$cft/Contents/MacOS/Google Chrome for Testing" --user-data-dir="$out/profile" \
  --remote-debugging-port=$port --no-first-run --no-default-browser-check \
  "file://$out/page.html" >/dev/null 2>&1 &
chrome=$!
trap 'quit_test_app; kill $chrome 2>/dev/null' EXIT
js() { bun "$web" eval "$1" 2>/dev/null | tail -1; }
for _ in $(seq 30); do [ "$(js "!!document.getElementById('composer')")" = true ] && break; sleep 1; done
js "const i=document.createElement('input');i.id='search';document.body.appendChild(i);
  window.__t=null;
  for (const id of ['composer','search']) document.getElementById(id).addEventListener('input',
    ()=>{ if(!window.__t) window.__t={id, at: Date.now()} });1" >/dev/null

fail=0
case_() { # <name> <js that moves the focus during the dictation> <field the text must land in> <tag> [refocus line it must log]
  quit_test_app; sleep 1
  osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $chrome) to true" >/dev/null 2>&1
  js "for (const id of ['composer','search']) document.getElementById(id).value='';
    window.__t=null; document.getElementById('composer').focus();1" >/dev/null
  from=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
  open -g --env SOKKI_TEST_MIC="$out/say.wav" --env SOKKI_TEST_HOLD_S="$hold" \
    --env SOKKI_TEST_REAL_PASTE=1 -a "$TESTAPP"
  # Move the focus only once Sokki has looked at the field. The test app starts the dictation
  # 3-4 s after launch; the night run of 31 Dec 2026 moved it after a fixed 2 s, so the button
  # already had the focus at the start and there was no field to keep.
  seen=""
  for _ in $(seq 1 60); do
    seen=$(tail -c +"$from" "$LOG" 2>/dev/null | grep -oE 'Paste field: (kept|none kept|found).*' | head -1)
    [ -n "$seen" ] && break
    # never wait past the dictation: moving the focus after the paste proves nothing
    tail -c +"$from" "$LOG" 2>/dev/null | grep -q "paste outcome" && { seen="stopped before any Paste field line"; break; }
    sleep 0.25
  done
  echo "START $4 ${seen:-no Paste field line within 15 s}"
  js "$2;1" >/dev/null
  for _ in $(seq 1 240); do
    tail -c +"$from" "$LOG" 2>/dev/null | grep -q "Test mode, paste outcome" && break
    sleep 0.5
  done
  sleep 1
  tail -c +"$from" "$LOG" > "$out/log-$4.txt"
  stop=$(grep -o 'stop at [0-9]* ms' "$out/log-$4.txt" | head -1 | grep -o '[0-9]*')
  got=$(js "JSON.stringify({id: window.__t && window.__t.id, at: window.__t && window.__t.at,
    len: document.getElementById('$3').value.length})")
  id=$(echo "$got" | jq -r 'fromjson.id'); at=$(echo "$got" | jq -r 'fromjson.at')
  len=$(echo "$got" | jq -r 'fromjson.len')
  ms=$([ -n "$stop" ] && [ "$at" != null ] && echo $((at - stop)) || echo "?")
  refocus=$(grep -o 'Paste field: .*' "$out/log-$4.txt" | tr '\n' ' ')
  if [ "$id" = "$3" ] && [ "${len:-0}" -gt 10 ] && echo "$seen" | grep -q "kept the" \
    && { [ -z "${5:-}" ] || echo "$refocus" | grep -q "${5:-}"; }; then
    echo "RESULT $4 in_field=true ms=$ms refocus=[$refocus]"
  else
    echo "RESULT $4 in_field=false got=$got refocus=[$refocus]"; fail=1
  fi
}
case_ "focus moved to a button" "document.getElementById('approve').focus()" composer button "back on the"
case_ "focus stayed" "void 0" composer stayed
case_ "another field chosen" "document.getElementById('search').focus()" search other "another field"
[ $fail = 0 ] && echo "PASS (details in $out)" || echo "FAIL (details in $out)"
exit $fail
