#!/usr/bin/env bash
# Stage test: who is in a Meet call, read from the call window (crate
# meeting-chat, `SpeakerWatch::roster`), only from Meet's own page. On 17 Dec
# 2026 a call's list jumped from 4 names to 99: the texts of another web page
# (a meeting prep page) were taken for people. Runs on backstage's hidden
# display (~/PycharmProjects/backstage) while the person works: a call of its
# own on the stage Chrome (fake camera and microphone, muted), never the
# person's Chrome or calls.
#
# Cases:
#   call   the call in front, a made-up guest admitted: the guest's name is
#          read, nothing else of note
#   prep   a "Meeting-Vorbereitung" tab (main area full of texts, a
#          "Verlassen" button) in front in the call's window: no name of it
#          may be read. Chrome's split view (two pages in one window) can't
#          be opened over CDP; that case is covered by the unit test
#          `only_meet_pages_give_names` (meeting-chat)
#
# Pass: the guest is on the roster with the call in front, and with the prep
# tab in front names are still read (the guest's window) but none of the page's. Prints counts and the made-up names only.
# Usage: [CHAT_BIN=<older build>] scripts/stage/test-meet-roster.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
BACKSTAGE=${BACKSTAGE:-$HOME/PycharmProjects/backstage}
RUN="$HOME/.backstage/run"
CARGO=${CARGO:-$(command -v cargo || echo "$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin/cargo")}
GUEST="Lena Testgast"
PREP_WORDS='Mara Lind|Tom Kessler|Ziel des Calls|Offene Fragen|Sagen / nicht sagen|Antworten werden gespeichert|Wann|Wo|Mit|Log|Heute|JOIN|Nordlicht'

w() { bun "$BACKSTAGE/src/web.ts" "$@"; }
cdp() { bun "$here/meet-cdp.ts" "$@"; }
started_stage=
joined=
prep_id=
guest_id=
cleanup() {
  set +e
  [ -n "$prep_id" ] && cdp close "$prep_id" >/dev/null 2>&1
  [ -n "$guest_id" ] && cdp close "$guest_id" >/dev/null 2>&1
  [ -n "$joined" ] && w click "css=[aria-label='Anruf verlassen'],[aria-label='Leave call']" >/dev/null 2>&1
  [ -n "$started_stage" ] && "$BACKSTAGE/backstage" down >/dev/null
}
trap cleanup EXIT

if [ -n "${CHAT_BIN:-}" ]; then
  chat=$CHAT_BIN
else
  (cd "$repo/crates/meeting-chat" && "$CARGO" build -q --example chat)
  chat="$repo/crates/meeting-chat/target/debug/examples/chat"
fi

if ! { [ -f "$RUN/chrome.pid" ] && kill -0 "$(cat "$RUN/chrome.pid")" 2>/dev/null; }; then
  started_stage=1
  "$BACKSTAGE/backstage" up > "$RUN/test-roster-up.out" 2>&1 &
  for _ in $(seq 1 50); do grep -q '^stage:' "$RUN/test-roster-up.out" 2>/dev/null && break; sleep 0.2; done
  # No stage (the display asleep, a locked screen): Chrome would open on the
  # person's own screen. Stop instead (seen 17 Dec 2026).
  grep -q '^stage:' "$RUN/test-roster-up.out" 2>/dev/null \
    || { echo "SKIP: no stage: $(tail -1 "$RUN/test-roster-up.out")"; exit 2; }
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

if ! w eval "!!document.querySelector('[aria-label=\"Anruf verlassen\"]')" | grep -q true; then
  w open "https://meet.google.com/new" >/dev/null
  w wait "Jetzt teilnehmen" 30 >/dev/null
  w click "css=[aria-label^='Mikrofon deaktivieren']" >/dev/null || true
  w click "css=[aria-label^='Kamera deaktivieren']" >/dev/null || true
  w click "Jetzt teilnehmen" >/dev/null
  joined=1
  w wait "Anruf verlassen" 30 >/dev/null
  w click "css=[aria-label='Schließen']" >/dev/null 2>&1 || true
fi
url=$(w url | tr -d '"')
echo "call: ${url%%\?*}"

guest_id=$(cdp guest "$url" "$GUEST")
admitted=$(cdp admit "$guest_id" || true)
echo "guest: $admitted"
sleep 4
cdp front "${url%%\?*}"
sleep 2

# The roster lines of one 15 s read, joined: one name a line.
roster() { MEETING_CHAT_PID=$pid "$chat" roster chrome 2>/dev/null | sed -n 's/^roster: \[\(.*\)\]$/\1/p' \
  | tr ',' '\n' | sed 's/^ *"//; s/"$//' | sort -u | grep -v '^$' || true; }

failed=0
names=$(roster)
n=$(printf '%s\n' "$names" | grep -c . || true)
if printf '%s\n' "$names" | grep -qx "$GUEST"; then echo "PASS call: the guest is read ($n name(s) in all)"
else echo "FAIL call: the guest is not on the roster ($n name(s))"; failed=1; fi

prep_id=$(cdp prep)
sleep 3
names=$(roster)
n=$(printf '%s\n' "$names" | grep -c . || true)
leaked=$(printf '%s\n' "$names" | grep -Ecx "$PREP_WORDS" || true)
# The call is still there (the guest's own window): a read that returns
# nothing at all would pass for the wrong reason.
if [ "$leaked" -eq 0 ] && [ "$n" -ge 1 ]; then echo "PASS prep: no text of the prep page read ($n name(s) from the call)"
elif [ "$n" -eq 0 ]; then echo "FAIL prep: nothing read at all"; failed=1
else echo "FAIL prep: $leaked text(s) of the prep page taken for names ($n name(s))"; failed=1; fi
exit $failed
