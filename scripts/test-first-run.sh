#!/usr/bin/env bash
# A new user's first ten minutes, measured without a person: a fresh install
# of the test app "Sokki Test First" (org.sokki.test.first: its own data
# folder, its own browser storage, its own Hugging Face cache) goes through
# setup in its real window, off-screen, pressed through Accessibility (no
# mouse, no keyboard, no focus). macOS's permissions are simulated in test
# mode (SOKKI_TEST_FIRST_RUN: asking allows at once, no system window), and
# the first dictation plays a WAV once setup shows "Try it" and the speech
# model is on disk. Prints how long each screen and the downloads took, and
# the time from "app opened" to "first dictation pasted".
#
#   scripts/test-first-run.sh                # fresh: every model downloads
#   CACHED=1 scripts/test-first-run.sh       # the models from the last run stay
#   NOTES=gemma scripts/test-first-run.sh    # pick Gemma for the notes, also where a
#                                            # signed-in Claude Code or Codex is preselected
#   (NOTES=later is gone: setup lost "Set up notes later" on 3.12.2026)
#   PARALLEL=1 …                             # both models download at once (before 3.12.2026)
#   WAIT_SUMMARY=1 …                         # also wait until the first note has its summary
#   NO_MEETING=1 …                           # stop after setup (no sample meeting)
#   THINK=8 scripts/test-first-run.sh        # 8 s of reading per screen
#   KEEP=1 …                                 # leave the test app running at the end
#
# Exit 3: the run says HARNESS (Accessibility lost the off-screen window
# while Sokki sat idle); run it again. A DEAD END is a real one.
# Build the test app first:
#   TEST_ID=org.sokki.test.first TEST_NAME="Sokki Test First" scripts/test-dictation.sh --build
# Runs in the background, also while Robin works; it refuses while Robin's
# Sokki records or processes a meeting. Never touches /Applications/Sokki.app
# or Robin's data. A fresh run downloads about 6 GB into the test app's own
# folder; it is deleted at the start of the next fresh run (or by hand:
# rm -rf ~/Library/Application\ Support/org.sokki.test.first).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
ID=org.sokki.test.first
NAME="Sokki Test First"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
LOG="$HOME/Library/Logs/$ID/sokki.log"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_INDEX="$HOME/Library/Application Support/$REAL_ID/meetings/index.json"
THINK="${THINK:-0}"
ax="${TMPDIR:-/tmp}/sokki-night-ax"

fail() { echo "FAIL: $*"; exit 1; }
[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
[ "${NOTES:-}" != later ] \
  || fail "NOTES=later: setup has no \"Set up notes later\" since 3.12.2026; run without NOTES, or NOTES=gemma"
if ioreg -n Root -d1 -a 2>/dev/null | grep -A1 ScreenIsLocked | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it (see the top of this script)"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q /usr/bin/tccutil <<<"$bin_strings" && fail "the test app contains tccutil; rebuild it"
grep -q SOKKI_TEST_NOTES_DIR <<<"$bin_strings" || fail "the test app is older than this test; rebuild it"
# Without the bundled CLI setup skips "Ask your AI" (a fresh worktree has no
# src-tauri/resources/bin/sokki until scripts/build-sokki-cli.sh ran).
[ -x "$TESTAPP/Contents/Resources/resources/bin/sokki" ] \
  || fail "the test app has no sokki CLI; run scripts/build-sokki-cli.sh, then rebuild it"
swiftc -O -o "$ax" "$here/night/ax.swift" 2>/dev/null || fail "could not build the Accessibility helper"

test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/" || true; }
quit_test_app() {
  local pids; pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 10); do [ -z "$(test_pids)" ] && return 0; sleep 0.5; done
  kill -KILL $pids 2>/dev/null || true
}
[ -n "${KEEP:-}" ] || trap quit_test_app EXIT
quit_test_app

# --- a fresh install ------------------------------------------------------
HF="$DATA-hf"   # outside the data folder, so CACHED keeps it
if [ -z "${CACHED:-}" ]; then
  rm -rf "$DATA" "$HF"
else
  # Keep the downloaded models, forget everything else.
  keep="$(mktemp -d)"
  [ -d "$DATA/meeting-models" ] && mv "$DATA/meeting-models" "$keep/"
  rm -rf "$DATA"; mkdir -p "$DATA"
  [ -d "$keep/meeting-models" ] && mv "$keep/meeting-models" "$DATA/"
  rm -rf "$keep"
fi
rm -rf "$HOME/Library/WebKit/$ID" "$HOME/Library/Caches/$ID" "$HOME/Library/HTTPStorages/$ID"
mkdir -p "$HF"

work="$(mktemp -d)"
say -v Samantha -o "$work/say.aiff" "Hi, this is my first dictation. Let's see how fast it shows up."
afconvert -f WAVE -d LEI16@16000 -c 1 "$work/say.aiff" "$work/say.wav"

# Made-up AI programs: setup offers to connect Sokki to them. In test mode the
# app only ever writes under SOKKI_MCP_HOME, never the person's own programs.
aihome="$work/aihome"
mkdir -p "$aihome/.claude" "$aihome/.codex"
ai_has() { grep -q "$TESTAPP/Contents/Resources/resources/bin/sokki" "$1" 2>/dev/null; }

FROM=$(($(stat -f %z "$LOG" 2>/dev/null || echo 0) + 1))
t0=$(python3 -c 'import time; print(time.time())')
since() { python3 -c "import time; print(f'{time.time()-$t0:6.1f}')"; }
step() { echo "$(since)s  $*"; }

open -g --env SOKKI_TEST_MIC="$work/say.wav" --env SOKKI_TEST_WINDOW=1 \
  --env SOKKI_TEST_FIRST_RUN=1 --env HF_HOME="$HF" --env SOKKI_TEST_NOTES_DIR="$DATA/notes" \
  --env SOKKI_MCP_HOME="$aihome" \
  ${PARALLEL:+--env SOKKI_TEST_PARALLEL_DOWNLOADS=1} -a "$TESTAPP"
step "app opened"
pid=""
for _ in $(seq 1 40); do pid="$(test_pids | head -1)"; [ -n "$pid" ] && break; sleep 0.25; done
[ -n "$pid" ] || fail "the test app did not start"

# Presses the first of these labels that shows within `secs`.
press() {
  local secs="$1"; shift
  local end=$((SECONDS + secs))
  while [ $SECONDS -lt $end ]; do
    for l in "$@"; do
      if "$ax" "$pid" press "$l" 1 >/dev/null 2>&1; then
        step "pressed \"$l\""
        return 0
      fi
    done
    sleep 0.3
  done
  # Accessibility sometimes sees no window for a while right after a new
  # build's first launch (seen twice, 3 Dec, while the app logged the next
  # screen): wait for it before calling it a dead end.
  if "$ax" "$pid" dump 2>&1 | grep -q "windows: 0" && [ -z "${retried:-}" ]; then
    step "Accessibility sees no window; waiting 40 s for it"
    if [ -z "${sampled:-}" ]; then
      sampled=1
      sample "$pid" 2 -file "$work/hang.txt" >/dev/null 2>&1 || true
      cp "$work/hang.txt" "${HANG_OUT:-/dev/null}" 2>/dev/null || true
      echo "  main thread (sampled while no window shows):"
      awk '/^Call graph:/{f=1} f' "$work/hang.txt" | grep -m1 -A30 "main-thread" | sed 's/^/    /' | head -30
    fi
    retried=1
    press 40 "$@" && { retried=; return 0; }
    retried=
  fi
  # The app idle in its event loop while Accessibility lists no window is
  # this harness, not Sokki: macOS sometimes drops the transparent,
  # off-screen test window from Accessibility (2 of 8 runs, 3 Dec 2026,
  # main thread sampled idle both times). Not a dead end; run again.
  if "$ax" "$pid" dump 2>&1 | grep -q "windows: 0"; then
    sample "$pid" 1 -file "$work/idle.txt" >/dev/null 2>&1 || true
    if awk '/^Call graph:/{f=1} f' "$work/idle.txt" | grep -m1 -A60 "main-thread" | grep -q "mach_msg2_trap\|_BlockUntilNextEventMatchingListInMode"; then
      step "HARNESS: Accessibility lost the off-screen window; Sokki is idle, not stuck. Run again."
      exit 3
    fi
  fi
  step "DEAD END: none of [$*] showed in ${secs}s"
  # Where the app is stuck: its main thread's stack (macOS `sample`).
  if [ -z "${sampled:-}" ]; then
    sampled=1
    sample "$pid" 2 -file "$work/hang.txt" >/dev/null 2>&1 || true
    cp "$work/hang.txt" "${HANG_OUT:-/dev/null}" 2>/dev/null || true
    echo "  main thread:"
    awk '/^Call graph:/{f=1} f' "$work/hang.txt" | grep -m1 -A40 "Thread_.*main-thread\|DispatchQueue_1: com.apple.main-thread" | sed 's/^/    /' | head -40
  fi
  "$ax" "$pid" dump > "$work/dump.txt" 2>&1 || true
  echo "  window shows:"; sed 's/^/    /' "$work/dump.txt" | head -40
  return 1
}
think() { [ "$THINK" = 0 ] || sleep "$THINK"; }

"$ax" "$pid" wait "What will you use Sokki for?" 30 >/dev/null || "$ax" "$pid" wait "Continue" 30 >/dev/null \
  || fail "setup did not show"
step "setup shows"
think; press 10 "Continue"
# Permissions: one row after the other.
for _ in 1 2 3; do think; press 10 "AXButton=Allow" || break; sleep 1.2; done
press 10 "Continue"
think; press 10 "Later"                                  # Calendar
think
case "${NOTES:-}" in
  gemma) press 10 "Gemma 4 E4B*" "*Gemma 4 E4B*" || fail "setup offers no Gemma row"; sleep 0.5 ;;
esac
press 20 "AXButton=Download*" "AXButton=Continue"        # Models
# "Help make Sokki better?" (since 4.12., once per install): a new user's no.
if "$ax" "$pid" wait "Help make Sokki better?" 5 >/dev/null; then
  think; press 10 "AXButton=No thanks"
fi
"$ax" "$pid" wait "Ask your AI about your meetings" 15 >/dev/null || fail "setup did not offer the AI programs"
think; press 10 "AXButton=Connect"                       # AI programs
for _ in $(seq 1 40); do
  ai_has "$aihome/.claude.json" && ai_has "$aihome/.codex/config.toml" && break
  sleep 0.25
done
ai_has "$aihome/.claude.json" && ai_has "$aihome/.codex/config.toml" \
  || fail "setup's Connect did not write the AI programs' settings"
step "AI programs connected (Claude Code and Codex, made up)"
step "on Try it; waiting for the speech model and the dictation"
for _ in $(seq 1 1200); do
  tail -c +"$FROM" "$LOG" 2>/dev/null | grep -q "Test mode, not pasted" && break
  sleep 0.5
done
step "first dictation pasted (test mode: logged, not pasted)"
think; press 30 "Finish" "Skip" "AXButton=Continue" || true
think; press 10 "Done" "AXButton=Done" || true
# Only looked at, never pressed: Start meeting would record real system audio.
if "$ax" "$pid" wait "Start meeting*" 15 >/dev/null \
  || { "$ax" "$pid" dump 2>&1 | grep -q "windows: 0" && step "Accessibility sees no window; waiting 40 s for it" \
       && "$ax" "$pid" wait "Start meeting*" 40 >/dev/null; }; then
  step "main window shows"
else
  step "main window did not show"
fi
"$ax" "$pid" wait "No meeting today? Hear a sample." 5 >/dev/null && step "Meetings page offers the sample call" \
  || step "no sample call on screen"
# Settings > AI programs: turning Codex off takes Sokki out of its settings.
if press 10 "AXButton=Settings*" && "$ax" "$pid" wait "AI programs" 10 >/dev/null; then
  press 10 "AXCheckBox=Codex" || true
  for _ in $(seq 1 40); do ai_has "$aihome/.codex/config.toml" || break; sleep 0.25; done
  ai_has "$aihome/.codex/config.toml" && fail "the Codex switch in Settings did not disconnect"
  ai_has "$aihome/.claude.json" || fail "the Codex switch changed Claude Code too"
  step "Settings: Codex disconnected, Claude Code still connected"
  press 5 "AXButton=Meetings*" || true
else
  fail "Settings did not show the AI programs"
fi
# The first meeting: the sample call, started by the test mode once setup
# is done (silent), and its note, which needs the notes model.
if [ -z "${NO_MEETING:-}" ]; then
  step "waiting for the sample meeting's note (up to 25 min)"
  for _ in $(seq 1 3000); do
    tail -c +"$FROM" "$LOG" 2>/dev/null | grep -qE "Test mode: (first meeting over|the sample failed)" && break
    sleep 0.5
  done
  step "first meeting done"
  tail -c +"$FROM" "$LOG" | grep "sample live at" | sed 's/.*sample live at [0-9.]*s: //' > "$work/live.txt"
  python3 "$here/sample-transcript-check.py" --live "$work/live.txt" || true
  note="$(ls -t "$DATA/notes/"*.md 2>/dev/null | head -1)"
  if [ -n "$note" ]; then
    python3 "$here/sample-transcript-check.py" "$note" || true
  else
    step "no note for the sample"
  fi
  if [ -n "${WAIT_SUMMARY:-}" ]; then
    step "waiting for the summary, once the notes model is on disk (up to 30 min)"
    has_summary() { jq -e 'map(select(.sample == true)) | .[0] | .status.kind == "done" and .summary_missing == null' \
      "$DATA/meetings/index.json" >/dev/null 2>&1; }
    for _ in $(seq 1 3600); do has_summary && break; sleep 0.5; done
    has_summary && step "the first note has its summary" || step "no summary yet"
    tail -c +"$FROM" "$LOG" | grep -E "notes model|built-in model|missing summary|Summary|summary" | cut -c1-200 | tail -8
  fi
fi

echo
echo "--- the app's log"
tail -c +"$FROM" "$LOG" | grep -E "Test mode|Download|download|notes model|ERROR|WARN" | grep -v "sample live at" | grep -v "Loaded settings" | cut -c1-220 | head -60
echo
echo "--- downloads so far"
du -sh "$HF" "$DATA/meeting-models" 2>/dev/null || true
rm -rf "$work"
