#!/usr/bin/env zsh
# Night test: fast typing while autocorrect swaps a word, in Chrome (Robin, 27 Nov 2026:
# "I type, it corrects, but I've already typed the next letter, and then it goes wrong").
# The lab app (scripts/autocorrect-lab.sh) runs Sokki's keyboard hook and autocorrect, and
# types a made-up sentence with two typos as real key events at 12 and 15 keys a second,
# 10 times each, once with the hook holding keys during a swap (the fix) and once without
# (Sokki before). Every run must end with each typo fixed or as typed, nothing else.
# Types into the front window: run ONLY when nobody uses the Mac (03:00), never during a
# meeting. Needs the lab's Accessibility grant. Background:
# docs/research/autocorrect-typing-race-2026-11.md.
set -euo pipefail
root=${0:A:h:h:h}
out=${OUT_DIR:-$HOME/sokki-night/autocorrect-race-$(date +%Y%m%d-%H%M)}
index="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"
mkdir -p "$out"

if grep -q '"kind": *"\(recording\|processing\)"' "$index" 2>/dev/null; then
  echo "FAIL: a meeting records or processes; try later"; exit 1
fi
idle=$(( $(ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {v=$NF} END {print v+0}') / 1000000000 ))
if [ "$idle" -lt 600 ] && [ -z "${FORCE:-}" ]; then
  echo "FAIL: the Mac was used ${idle}s ago; this test types into the front window"; exit 1
fi

# A locked screen takes no typed keys (29 Nov 2026: every run stopped at "not in front")
if ioreg -n Root -d1 | grep -q '"CGSSessionScreenIsLocked"=Yes'; then
  echo "FAIL: the screen is locked; the test needs an unlocked, unused Mac"; exit 1
fi

zsh "$root/scripts/autocorrect-lab.sh" build >/dev/null
open -g -a "Google Chrome" "file://$root/crates/sokki-autocorrect/examples/lab/paste-edit.html"
sleep 3
pid=$(pgrep -x "Google Chrome" | head -1)
[ -n "$pid" ] || { echo "FAIL: Chrome is not running"; exit 1; }

fails=0
for mode in nohold hold; do
  for speed in 12 15; do
    f="$out/$mode-$speed.txt"
    zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" "$mode" "$speed" 10
    grep -q "trusted: true" "$f" || { echo "FAIL: the lab has no Accessibility grant"; cat "$f"; exit 1; }
    line=$(grep "^result:" "$f" || echo "result: none (see $f)")
    echo "$line"
    if [ "$mode" = hold ] && ! echo "$line" | grep -q " 0 wrong"; then fails=$((fails + 1)); fi
  done
done
# Typing above other lines (Robin, 29 Nov 2026: a fix at a line's end deleted line breaks
# below): a textarea, a rich editor (contenteditable) and TextEdit, with the fix.
lines_fails=0
lines_case() { # <name> <pid> <bundle id>
  f="$out/lines-$1.txt"
  zsh "$root/scripts/autocorrect-lab.sh" race "$2" "$3" "$f" hold 12 10 lines
  line=$(grep "^result:" "$f" || echo "result: none (see $f)")
  echo "lines $1: $line"
  echo "$line" | grep -q " 0 wrong" || lines_fails=$((lines_fails + 1))
}
lines_case chrome-textarea "$pid" com.google.Chrome
open -g -a "Google Chrome" "file://$root/crates/sokki-autocorrect/examples/lab/paste-edit.html?rich"
sleep 3
lines_case chrome-rich "$pid" com.google.Chrome
: > "$out/textedit.txt"
open -g -a TextEdit "$out/textedit.txt"
sleep 3
te=$(pgrep -x TextEdit | head -1)
[ -n "$te" ] && lines_case textedit "$te" com.apple.TextEdit || { echo "lines textedit: not running"; lines_fails=$((lines_fails + 1)); }
osascript -e 'tell application "TextEdit" to close every document saving no' >/dev/null 2>&1 || true
[ "$lines_fails" -eq 0 ] || fails=$((fails + 1))

# Abbreviations written out (Robin, 29 Nov 2026: eig -> eigentlich), in the Chrome textarea
open -g -a "Google Chrome" "file://$root/crates/sokki-autocorrect/examples/lab/paste-edit.html"
sleep 3
f="$out/abbr.txt"
zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" hold 12 10 abbr
line=$(grep "^result:" "$f" || echo "result: none (see $f)")
echo "abbreviations: $line"
echo "$line" | grep -q " 0 wrong" || fails=$((fails + 1))

# Backspace into one's own typo right after Sokki fixed it (Robin, 30 Nov 2026: "… now
# saved"): the word ends fixed, and nothing is kept
f="$out/own.txt"
zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" hold 12 10 own
line=$(grep "^result:" "$f" || echo "result: none (see $f)")
echo "own typo: $line"
echo "$line" | grep -q " 0 wrong" || fails=$((fails + 1))

# A swap web text spells so often the model took it for a word (Robin, 30 Nov 2026: "nciht"
# was never fixed): must end "nicht"
f="$out/web.txt"
zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" hold 12 10 web
line=$(grep "^result:" "$f" || echo "result: none (see $f)")
echo "web typo: $line"
echo "$line" | grep -q " 0 wrong" || fails=$((fails + 1))

# Domains (Robin, 30 Nov 2026: "peec" in "peec.ai" offered for the dictionary): a fix made at
# the dot is taken back when the address goes on; both must end as typed
f="$out/url.txt"
zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" hold 12 10 url
line=$(grep "^result:" "$f" || echo "result: none (see $f)")
echo "addresses: $line"
echo "$line" | grep -q " 0 wrong" || fails=$((fails + 1))

# A made-up word typed key by key goes to the word judge with its paragraph (Robin, 30 Nov
# 2026: "Send the whole section to an LLM"): left as typed, reported with "Ruf Quorbitzel"
f="$out/judge.txt"
zsh "$root/scripts/autocorrect-lab.sh" race "$pid" com.google.Chrome "$f" hold 12 10 judge
line=$(grep "^result:" "$f" || echo "result: none (see $f)")
echo "word judge: $line"
echo "$line" | grep -q " 0 wrong" || fails=$((fails + 1))

echo "details: $out"
[ "$fails" -eq 0 ] && echo "PASS" || { echo "FAIL: runs ended wrong with the fix"; exit 1; }
