#!/usr/bin/env bash
# Night test: the call row top right and the recording pill in the installed
# Sokki (0.2.79 or later), with a real mouse and real keys
# (docs/design/meeting-events.md, D3, D4, D5; Robin's picks 2026-11-30).
#
# 1. `sokki meeting ask Zoom` brings up "Call in Zoom". The mouse rests on the
#    row for 6 s: the log must say the mouse held it about that long (D3).
# 2. A real Option+M answers the row with "record" and a meeting starts (D4).
# 3. The meeting is stopped after 4 s of silence in a quiet room: the pill
#    must say "nothing saved" (D5; skipped when the room wasn't silent).
#
# Moves the mouse and posts keys into the front window: run ONLY when nobody
# uses the Mac (03:00), never during a meeting, never on a locked screen. The
# caller needs Accessibility to post events. Leaves nothing behind: a silent
# meeting goes to the Trash by itself; a meeting that heard something is
# deleted with `sokki meeting delete`.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
data="$HOME/Library/Application Support/org.sokki.app"
log="$HOME/Library/Logs/org.sokki.app/sokki.log"
index="$data/meetings/index.json"
sock="$data/sokki.sock"
out=${OUT_DIR:-$HOME/sokki-night/meeting-row-$(date +%Y%m%d-%H%M)}
mouse="${TMPDIR:-/tmp}/sokki-post-mouse"
keys="${TMPDIR:-/tmp}/sokki-post-keys"
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

skip() { echo "SKIP: $*"; exit 0; }
fail() { echo "FAIL: $*"; sokki meeting dismiss >/dev/null 2>&1 || true; exit 1; }

grep -q '"kind": *"\(recording\|processing\)"' "$index" 2>/dev/null && skip "a meeting records or processes"
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
[ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ] && skip "the Mac was used ${idle}s ago"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
pgrep -f "/Applications/Sokki.app/Contents/MacOS/" >/dev/null || skip "Sokki is not running"
swiftc -O -o "$mouse" "$here/post_mouse.swift"
swiftc -O -o "$keys" "$here/post_keys.swift"

# The request straight to the socket, so an older `sokki` binary can't stop it.
ask() {
  python3 -c 'import json,socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((json.dumps({"cmd":"meeting_ask","app":"Zoom"})+"\n").encode())
print(s.makefile().readline().strip())' "$sock"
}
lines() { grep -c "$1" "$log" || true; }

# 1. The row, and the mouse on it for 6 s.
reply=$(ask)
echo "$reply" | grep -q '"ok": *true' || fail "meeting_ask: $reply (Sokki older than 0.2.79?)"
for _ in $(seq 1 20); do "$mouse" row >/dev/null 2>&1 && break; sleep 0.25; done
read -r rx ry rw _ < <("$mouse" row) || fail "no call row on screen"
echo "ok: call row at $rx,$ry (${rw} wide)"
screencapture -x -R"$rx,$ry,$rw,108" "$out/row.png" 2>/dev/null || true
"$mouse" move $((rx + 120)) $((ry + 40))
sleep 0.5
screencapture -x -R"$((rx - 4)),$((ry - 4)),$((rw + 8)),112" "$out/row-hover.png" 2>/dev/null || true
sleep 5.5
"$mouse" move $((rx - 300)) $((ry + 300))
sleep 0.5

# 2. Option+M answers it. A blank TextEdit document is in front, so a key
# that gets through lands there and nowhere else (as test-meeting-shortcut.sh).
osascript -e 'tell application "TextEdit" to make new document' -e 'tell application "TextEdit" to activate' >/dev/null
sleep 1
starts=$(lines "Meeting start")
"$keys" deliberate
sleep 2
grep -q "Meeting prompt answered with the meeting key: record" <(tail -200 "$log") \
  || fail "Option+M didn't answer the row"
held=$(grep -o "the mouse held it [0-9.]* s" "$log" | tail -1 | grep -o "[0-9.]*" || echo 0)
awk -v h="$held" 'BEGIN { exit !(h >= 5 && h <= 8) }' || fail "the mouse held it ${held} s, not about 6"
echo "ok: the mouse held the row ${held} s"
[ "$(lines "Meeting start")" -gt "$starts" ] || fail "no meeting started after Option+M"
echo "ok: Option+M answered the row and a meeting started"

# 3. Stop after 4 s; a silent room gives "nothing saved" on the pill.
sleep 4
sokki meeting stop >/dev/null
for _ in $(seq 1 60); do
  grep -q '"kind": *"processing"' "$index" 2>/dev/null || break
  sleep 1
done
sleep 1
if tail -400 "$log" | grep -q "Recording pill: no speech, nothing saved"; then
  read -r px py pw ph < <("$mouse" pill) && screencapture -x -R"$px,$py,$pw,$ph" "$out/pill-no-speech.png" 2>/dev/null || true
  echo "ok: the pill said nothing was saved"
elif tail -400 "$log" | grep -q "no speech in"; then
  fail "no speech, but the pill didn't say so"
else
  id=$(sokki notes --json 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin)[0]["id"])' 2>/dev/null || true)
  [ -n "$id" ] && sokki meeting delete "$id" >/dev/null 2>&1 || true
  echo "skip: the room wasn't silent, so the meeting had speech (deleted it)"
fi
osascript -e 'tell application "TextEdit" to close front document saving no' >/dev/null 2>&1 || true
echo "PASS"
