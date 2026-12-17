#!/usr/bin/env bash
# Stage test: Sokki's notice goes into a Google Meet chat (crate meeting-chat),
# in the cases that broke on 17 Dec 2026 (Robin: "Posting to chat in google
# meets just now didn't work"). Runs while the person works, on backstage's
# hidden display (~/PycharmProjects/backstage); their screen, browser and
# calls stay untouched.
#
# - A Meet call of its own on the stage Chrome (signed-in stage profile), with
#   fake camera and microphone and muted sound: no real device, nothing heard,
#   no call for the person's Sokki to notice.
# - The post goes through `cargo run --example chat` with MEETING_CHAT_PID set
#   to the stage Chrome (debug builds only), never the person's Chrome.
# - Keys go to the stage Chrome's process only. Sokki brings the call app to
#   the front while it types (as in a real call), so backstage's focus guard
#   is paused for each post, and the post waits until the Mac has been idle
#   for IDLE seconds (default 8): a key the person types in those ~3 s would
#   land in the stage Chrome. Sokki gives the front back after each post.
#
# Cases (each posts a made-up line and checks the page shows it):
#   closed     chat panel closed, captions on: Sokki opens the chat and posts
#   workspace  chat open, field named "Verlauf ist aktiviert" as with a
#              Workspace account's continuous chat, captions on: before the
#              fix Sokki closed the chat and failed ("not sent")
#   unnamed    chat open, field with no name beside the captions language box
#
# Pass: every case posted and the chat is still open afterwards.
# Usage: [KEEP_CALL=1] scripts/stage/test-chat-post.sh [case…]  (KEEP_CALL: stay in the call)
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
BACKSTAGE=${BACKSTAGE:-$HOME/PycharmProjects/backstage}
RUN="$HOME/.backstage/run"
CARGO=${CARGO:-$(command -v cargo || echo "$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo")}
cases=("$@")
[ ${#cases[@]} -gt 0 ] || cases=(closed workspace unnamed)

w() { bun "$BACKSTAGE/src/web.ts" "$@"; }
started_stage=
guard_paused=
cleanup() {
  set +e
  [ -n "$guard_paused" ] && "$BACKSTAGE/backstage" keep "$(cat "$RUN/chrome.pid")" >/dev/null
  [ -n "${KEEP_CALL:-}" ] || w click "css=[aria-label='Anruf verlassen'],[aria-label='Leave call']" >/dev/null 2>&1
  [ -n "$started_stage" ] && "$BACKSTAGE/backstage" down >/dev/null
}
trap cleanup EXIT

# The example, built once (a debug build of one small crate). CHAT_BIN: an
# older build, to see a case fail before a fix.
if [ -n "${CHAT_BIN:-}" ]; then
  chat=$CHAT_BIN
else
  (cd "$repo/crates/meeting-chat" && "$CARGO" build -q --example chat)
  chat="$repo/crates/meeting-chat/target/debug/examples/chat"
fi

# The stage, and a Chrome on it with fake devices and no sound.
if ! { [ -f "$RUN/chrome.pid" ] && kill -0 "$(cat "$RUN/chrome.pid")" 2>/dev/null; }; then
  started_stage=1
  "$BACKSTAGE/backstage" up > "$RUN/test-chat-up.out" 2>&1 &
  for _ in $(seq 1 50); do grep -q '^stage:' "$RUN/test-chat-up.out" 2>/dev/null && break; sleep 0.2; done
  read -r _ X Y W H <<< "$(tail -1 "$RUN/vdisplay.out")"
  open -g -n -a "Google Chrome" --args --user-data-dir="$HOME/.backstage/chrome" \
    --remote-debugging-port=9333 --no-first-run --no-default-browser-check \
    --use-fake-device-for-media-stream --use-fake-ui-for-media-stream --mute-audio --lang=de \
    --window-position="$X,$Y" --window-size="$W,$H" about:blank
  for _ in $(seq 1 50); do
    P=$(pgrep -f "Google Chrome --user-data-dir=$HOME/.backstage/chrome" | head -1 || true)
    [ -n "$P" ] && break; sleep 0.1
  done
  [ -n "$P" ] || { echo "FAIL: stage Chrome didn't start"; exit 1; }
  echo "$P" > "$RUN/chrome.pid"
  "$BACKSTAGE/backstage" keep "$P" >/dev/null
  sleep 2
fi
pid=$(cat "$RUN/chrome.pid")
grep -q -- "--use-fake-device-for-media-stream" <(ps -o command= -p "$pid") \
  || { echo "FAIL: the stage Chrome runs with real devices; run 'backstage down' first"; exit 1; }

# A fresh call, camera and microphone off.
if ! w eval "!!document.querySelector('[aria-label=\"Anruf verlassen\"]')" | grep -q true; then
  w open "https://meet.google.com/new" >/dev/null
  w wait "Jetzt teilnehmen" 30 >/dev/null
  w click "css=[aria-label^='Mikrofon deaktivieren']" >/dev/null || true
  w click "css=[aria-label^='Kamera deaktivieren']" >/dev/null || true
  w click "Jetzt teilnehmen" >/dev/null
  w wait "Anruf verlassen" 30 >/dev/null
  w click "css=[aria-label='Schließen']" >/dev/null 2>&1 || true
fi
echo "call: $(w url | tr -d '"')"

expanded() { w eval "document.querySelector('[aria-label=\"Mit allen chatten\"]').getAttribute('aria-expanded')" | tr -d '"'; }
set_chat() { # open|closed
  local want=false; [ "$1" = open ] && want=true
  [ "$(expanded)" = "$want" ] || w click "css=[aria-label='Mit allen chatten']" >/dev/null
  sleep 1
}
captions_on() {
  w eval "document.body.innerText.includes('Untertitel deaktivieren') || !!document.querySelector('[role=combobox]')" | grep -q true && return
  w click "css=[aria-label='Untertitel und Übersetzung']" >/dev/null
  sleep 1
  w click "Untertitel aktivieren" >/dev/null || true
  sleep 1
}
js() { python3 -c 'import json,sys; print(json.dumps(sys.argv[1]))' "$1"; }
name_field() { # label ("" removes the name)
  local l; l=$(js "$1")
  w eval "(()=>{const t=document.querySelector('textarea'); if(!t) return false; const l=$l; for (const a of ['aria-label','placeholder']) { if (l) t.setAttribute(a,l); else t.removeAttribute(a) } return true})()" >/dev/null
  sleep 0.5
}

IDLE=${IDLE:-8}
idle_s() { ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1000000000); exit}'; }
wait_idle() {
  local t=0
  until [ "$(idle_s)" -ge "$IDLE" ]; do sleep 1; t=$((t+1)); [ $t -lt 1800 ] || { echo "FAIL: the Mac was never idle"; exit 1; }; done
}
guard_off() { guard_paused=1; [ -f "$RUN/focusguard.pid" ] && kill "$(cat "$RUN/focusguard.pid")" 2>/dev/null || true; }
guard_on() { "$BACKSTAGE/backstage" keep "$pid" >/dev/null; guard_paused=; }

failed=0
for c in "${cases[@]}"; do
  line="Sokki Testzeile $c $(date +%H%M%S)"
  captions_on
  case "$c" in
    closed) set_chat closed ;;
    workspace) set_chat open; name_field "Verlauf ist aktiviert" ;;
    unnamed) set_chat open; name_field "" ;;
    *) echo "unknown case $c"; exit 2 ;;
  esac
  wait_idle; guard_off
  out=$(MEETING_CHAT_PID=$pid "$chat" post chrome "$line" 2>&1 || true)
  guard_on
  sleep 1
  shown=$(w eval "document.body.innerText.includes($(js "$line"))")
  open_after=$(expanded)
  if echo "$out" | grep -qx posted && [ "$shown" = true ] && [ "$open_after" = true ]; then
    echo "PASS $c"
  else
    echo "FAIL $c (shown in the chat: $shown, chat open after: $open_after)"
    echo "$out" | sed 's/^/    /'
    failed=1
  fi
done
exit $failed
