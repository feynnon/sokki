#!/usr/bin/env bash
# Night test: the dictionary pill's "Bearbeiten …" (⌃⌥E) in the installed Sokki (0.2.48 or
# later; src-tauri/src/dictionary.rs). A made-up word typed twice into a Chrome text field
# brings up the pill; ⌃⌥E must open Sokki's Wörterbuch with the word selected in its field;
# a corrected spelling and Enter must put it in the Wörterbuch; hiding Sokki must give the
# keyboard back to Chrome. Robin, 29.11.2026: "can we make it such, that I can correct it
# before adding?"
# Types into the front window: run ONLY when nobody uses the Mac (03:00), never during a
# meeting, never on a locked screen. Needs Accessibility for the caller.
# Leaves nothing behind: the test word leaves the Wörterbuch again (Sokki then takes it back
# from the Mac's spell checker), and the lines it added to Sokki's local lists go.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
data="$HOME/Library/Application Support/org.sokki.app"
settings="$data/settings_store.json"
log="$HOME/Library/Logs/org.sokki.app/sokki.log"
index="$data/meetings/index.json"
out=${OUT_DIR:-$HOME/sokki-night/word-edit-$(date +%Y%m%d-%H%M)}
ax="${TMPDIR:-/tmp}/sokki-night-ax"
# made up, new each run (Sokki offers a word once per run): "quvex" + two letters + "lor"
WORD="quvex$(date +%d%H | tr 0-9 a-j | cut -c1-2)lor"
FIXED="$(tr '[:lower:]' '[:upper:]' <<<"${WORD:0:1}")${WORD:1}"
mkdir -p "$out"
exec > >(tee "$out/result.txt") 2>&1

skip() { echo "SKIP: $*"; exit 0; }
fail() { echo "FAIL: $*"; exit 1; }

grep -q '"kind": *"\(recording\|processing\)"' "$index" 2>/dev/null && skip "a meeting records or processes"
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
[ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ] && skip "the Mac was used ${idle}s ago"
ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes' && skip "the screen is locked"
pgrep -f "/Applications/Sokki.app/Contents/MacOS/" >/dev/null || skip "Sokki is not running"
[ "$(jq -r '.settings.autocorrect_enabled and .settings.autocorrect_add_words' "$settings")" = true ] \
  || skip "autocorrect or the dictionary pill is off in Sokki"
jq -e --arg w "$WORD" '.settings.meetings.glossary | map(ascii_downcase) | index($w)' "$settings" >/dev/null \
  && fail "the test word is in the Wörterbuch already"
swiftc -O -o "$ax" "$root/scripts/night/ax.swift"

# What the test may add to, to put back afterwards
lines() { [ -f "$1" ] && wc -l < "$1" | tr -d ' ' || echo 0; }
offers_n=$(lines "$data/dictionary_offers.jsonl")
fixes_n=$(lines "$data/autocorrect_fixes.jsonl")
cp "$data/dictionary_seen_words.txt" "$out/seen.bak" 2>/dev/null || : > "$out/seen.bak"
cleanup() {
  # the test word out of the Wörterbuch and the never-learn list (applied within a second)
  if jq -e --arg w "$WORD" '[.settings.meetings.glossary[], .settings.vocabulary_rejected[]]
      | map(ascii_downcase) | index($w)' "$settings" >/dev/null; then
    jq --arg w "$WORD" '.settings.meetings.glossary |= map(select(ascii_downcase != $w))
      | .settings.vocabulary_rejected |= map(select(ascii_downcase != $w))' "$settings" > "$settings.night" \
      && mv "$settings.night" "$settings"
  fi
  for f in dictionary_offers.jsonl:$offers_n autocorrect_fixes.jsonl:$fixes_n; do
    p="$data/${f%%:*}"; n="${f##*:}"
    [ -f "$p" ] && { head -n "$n" "$p" > "$p.night"; mv "$p.night" "$p"; }
  done
  cp "$out/seen.bak" "$data/dictionary_seen_words.txt"
  osascript -e 'tell application "System Events" to set visible of process "Sokki" to false' >/dev/null 2>&1 || true
}
trap cleanup EXIT

# 1. Chrome in front with an empty text field
open -a "Google Chrome" "file://$root/crates/sokki-autocorrect/examples/lab/paste-edit.html"
sleep 4
osascript -e 'tell application "Google Chrome" to activate' >/dev/null
sleep 1
"$ax" key selectall; "$ax" key escape
from=$(($(stat -f %z "$log") + 1))
"$ax" type "Wir testen $WORD heute. Und $WORD nochmal "
offered=""
for _ in $(seq 1 20); do
  tail -c +"$from" "$log" | grep -q "dictionary: offered a word" && { offered=1; break; }
  sleep 0.5
done
[ -n "$offered" ] || fail "no pill after typing the word twice"
echo "ok   the pill offered the word typed twice"

# 2. ⌃⌥E: the Wörterbuch with the word selected in its field
"$ax" key ctrl-opt-e
got=""
for _ in $(seq 1 20); do
  got=$("$ax" focused)
  [ "$(cut -f1 <<<"$got")" = org.sokki.app ] && [ "$(cut -f3 <<<"$got")" = "$WORD" ] && break
  sleep 0.5
done
[ "$(cut -f1 <<<"$got")" = org.sokki.app ] || fail "⌃⌥E: Sokki did not come forward (front: $(cut -f1 <<<"$got"))"
[ "$(cut -f2 <<<"$got")" = "$WORD" ] || fail "⌃⌥E: the field holds \"$(cut -f2 <<<"$got")\""
[ "$(cut -f3 <<<"$got")" = "$WORD" ] || fail "⌃⌥E: the word is not selected"
echo "ok   ⌃⌥E opened the Wörterbuch with the word selected"

# 3. The right spelling, Enter: in the Wörterbuch
"$ax" type "$FIXED"
"$ax" key return
in=""
for _ in $(seq 1 10); do
  jq -e --arg w "$FIXED" '.settings.meetings.glossary | index($w)' "$settings" >/dev/null && { in=1; break; }
  sleep 0.5
done
[ -n "$in" ] || fail "the corrected word is not in the Wörterbuch"
echo "ok   the corrected spelling is in the Wörterbuch"

# 4. Sokki hidden: the keys go to Chrome again
"$ax" key cmd-h
sleep 1.5
"$ax" type "ok"
sleep 0.5
got=$("$ax" focused)
[ "$(cut -f1 <<<"$got")" = com.google.Chrome ] || fail "after hiding Sokki the front app is $(cut -f1 <<<"$got")"
[[ "$(cut -f2 <<<"$got")" == *"nochmal ok" ]] || fail "the keys after hiding Sokki did not reach Chrome"
echo "ok   the keyboard went back to Chrome"
echo "PASS"
