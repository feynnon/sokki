#!/usr/bin/env bash
# Night test: on a busy Mac a dictation must never paste the old clipboard
# (10.12.2026, a user's report; docs/research/dictation-under-load-2026-12.md).
# The installed Sokki dictates a made-up German text played through the
# speakers with `say` into a new TextEdit document, with every core kept busy
# (`yes`, 3 per core, killed by PID). Before each round the clipboard holds a
# marker; the round fails if the marker lands in TextEdit or nothing does.
# Prints per round what arrived and how late TextEdit read the clipboard
# ("[reliable-paste] clipboard read N ms after chord", releases with the fix).
# Takes the front window, the speakers and the clipboard: run ONLY when nobody
# uses the Mac, never while a meeting records or processes. Needs
# Accessibility for the caller (ax.swift).
#   ROUNDS=5 scripts/night/test-paste-under-load.sh
set -uo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
data="$HOME/Library/Application Support/org.sokki.app"
log="$HOME/Library/Logs/org.sokki.app/sokki.log"
sock="$data/sokki.sock"
rounds="${ROUNDS:-5}"
out="${OUT:-$HOME/sokki-evals/runs/night/paste-under-load-$(date +%Y%m%d-%H%M)}"
mkdir -p "$out"

if grep -q '"kind": *"\(recording\|processing\)"' "$data/meetings/index.json" 2>/dev/null; then
  echo "FAIL: a meeting records or processes; try later"
  exit 1
fi
idle=$(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {print int($NF/1000000000); exit}')
if (( idle < ${IDLE_S:-600} )); then
  echo "SKIP: the Mac was used ${idle} s ago"
  exit 2
fi
send() {
  python3 -c 'import socket,sys
s=socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
s.sendall((sys.argv[2]+"\n").encode()); print(s.makefile().readline().strip())' "$sock" "$1"
}
ax="${TMPDIR:-/tmp}/sokki-ax"
[ -x "$ax" ] || swiftc -O "$here/ax.swift" -o "$ax"

saved="$out/clipboard-before.txt"
pbpaste > "$saved" 2>/dev/null || true
load=()
cleanup() {
  for p in "${load[@]+"${load[@]}"}"; do kill "$p" 2>/dev/null; done
  pbcopy < "$saved"
}
trap cleanup EXIT
for _ in $(seq 1 $(( $(sysctl -n hw.ncpu) * 3 ))); do yes > /dev/null & load+=($!); done
sleep 3
echo "Sokki $(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleShortVersionString), load $(sysctl -n vm.loadavg)" | tee "$out/result.txt"

fails=0
for r in $(seq 1 "$rounds"); do
  marker="OLD-CLIPBOARD-$RANDOM"
  printf %s "$marker" | pbcopy
  open -a TextEdit
  osascript -e 'tell application "TextEdit" to make new document' >/dev/null
  sleep 1
  from=$(($(stat -f %z "$log") + 1))
  send '{"cmd":"dictation_toggle"}' >/dev/null
  sleep 1
  say -v Anna "Das ist Runde $r. Wir testen, ob Sokki auch dann den richtigen Text einfügt, \
wenn der Rechner stark ausgelastet ist. Am Ende soll hier dieser Satz stehen und nichts anderes."
  sleep 0.5
  send '{"cmd":"dictation_toggle"}' >/dev/null
  for _ in $(seq 1 60); do
    tail -c +"$from" "$log" | grep -qE "Text pasted successfully|Instant paste:|Paste: no app read|Failed to paste" && break
    sleep 0.5
  done
  sleep 2
  field=$("$ax" focused | cut -f2)
  read_ms=$(tail -c +"$from" "$log" | grep -o "clipboard read [0-9]*ms after chord" | head -1 | grep -o "[0-9]*")
  if [[ "$field" == *"$marker"* ]]; then verdict="FAIL old clipboard"; fails=$((fails+1))
  elif [[ -z "${field// }" ]]; then verdict="FAIL nothing"; fails=$((fails+1))
  else verdict="ok dictation ($(printf '%s' "$field" | wc -w | tr -d ' ') words)"; fi
  echo "round $r: $verdict, read ${read_ms:-?} ms after ⌘V" | tee -a "$out/result.txt"
  osascript -e 'tell application "TextEdit" to close front document saving no' >/dev/null || true
done
if (( fails == 0 )); then echo "PASS" | tee -a "$out/result.txt"; else echo "FAIL: $fails of $rounds" | tee -a "$out/result.txt"; exit 1; fi
