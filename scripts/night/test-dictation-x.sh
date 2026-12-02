#!/usr/bin/env bash
# Night test: the X after a dictation's stop pastes the transcript into a
# real text field (2.12.2026: the X once threw away a two-minute dictation).
# Installed Sokki (0.2.99 or later), dictation cleanup on. TextEdit gets a
# new document in front; a made-up German text is played through the
# speakers with `say` while Sokki dictates (local API), then the dictation is
# stopped and, 0.3 s later, cancelled the way the pill's X does. Passes when
# the text lands in TextEdit and the log says the processing was skipped.
# Takes the front window and the speakers: run ONLY when nobody uses the
# Mac, never while a meeting records or processes. Needs Accessibility for
# the caller (ax.swift).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
data="$HOME/Library/Application Support/org.sokki.app"
log="$HOME/Library/Logs/org.sokki.app/sokki.log"
sock="$data/sokki.sock"

if grep -q '"kind": *"\(recording\|processing\)"' "$data/meetings/index.json" 2>/dev/null; then
  echo "FAIL: a meeting records or processes; try later"
  exit 1
fi
send() {
  python3 -c 'import socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((sys.argv[2]+"\n").encode()); print(s.makefile().readline().strip())' "$sock" "$1"
}
ax="${TMPDIR:-/tmp}/sokki-ax"
[ -x "$ax" ] || swiftc -O "$here/ax.swift" -o "$ax"

open -a TextEdit
osascript -e 'tell application "TextEdit" to make new document' >/dev/null
sleep 1
from=$(($(stat -f %z "$log") + 1))

send '{"cmd":"dictation_toggle"}' >/dev/null
sleep 1
say -v Anna "Also ich wollte kurz was zum Gartenprojekt sagen. Die Tomaten stehen jetzt auf der Südseite, \
und die Kräuter stehen eher im Halbschatten. Wir sollten noch ein zweites Regenfass kaufen, \
weil das erste schon nach drei Tagen leer war. Am Wochenende muss noch jemand gießen."
sleep 0.5
send '{"cmd":"dictation_toggle"}' >/dev/null
sleep 0.3
send '{"cmd":"dictation_cancel"}' >/dev/null

for _ in $(seq 1 40); do
  tail -c +"$from" "$log" | grep -q "Text pasted successfully\|Instant paste:" && break
  sleep 0.5
done
sleep 1
field=$("$ax" focused | cut -f2)
skipped=$(tail -c +"$from" "$log" | grep -c "X after the stop" || true)
words=$(printf '%s' "$field" | wc -w | tr -d ' ')
echo "words in TextEdit: $words, X after the stop logged: $skipped"
osascript -e 'tell application "TextEdit" to close front document saving no' >/dev/null || true
if [ "$skipped" -ge 1 ] && [ "$words" -ge 20 ]; then
  echo "PASS"
else
  echo "FAIL"
  exit 1
fi
