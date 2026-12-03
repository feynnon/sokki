#!/usr/bin/env bash
# Night test: the instant paste's edit where Sokki can't read the field
# (3.12.2026, T3 Code's composer): a made-up draft is pasted, then its end is
# selected with Shift+Left and the cleaned end pasted over it
# (sokki_autocorrect::tail::blind_tail). Runs in TextEdit and in a Chrome
# rich-text field (contenteditable, like T3 Code's composer); the field is
# read only to check the result, and Cmd+Z twice must bring the draft and
# then the empty field back. Takes the front window: run ONLY when nobody
# uses the Mac, never while a meeting records or processes.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
data="$HOME/Library/Application Support/org.sokki.app"
out="${OUT:-$HOME/sokki-evals/runs/night/blind-paste-$(date +%Y%m%d-%H%M)}"
mkdir -p "$out"
if grep -q '"kind": *"\(recording\|processing\)"' "$data/meetings/index.json" 2>/dev/null; then
  echo "FAIL: a meeting records or processes; try later"; exit 1
fi
"$root/scripts/autocorrect-lab.sh" build

# TextEdit: a new document in front.
open -a TextEdit
osascript -e 'tell application "TextEdit" to make new document' >/dev/null
sleep 1.5
pid=$(pgrep -x TextEdit | head -1)
"$root/scripts/autocorrect-lab.sh" paste-edit "$pid" com.apple.TextEdit 2000 "$out/textedit.txt" blind
osascript -e 'tell application "TextEdit" to close front document saving no' >/dev/null || true

# Chrome: a contenteditable field, focused.
page="$out/editor.html"
cat > "$page" <<'HTML'
<!doctype html><meta charset="utf-8"><title>blind paste</title>
<div id="e" contenteditable="true" style="min-height:200px;border:1px solid #888;padding:8px"></div>
<script>document.getElementById('e').focus()</script>
HTML
open -a "Google Chrome" "$page"
sleep 3
pid=$(pgrep -x "Google Chrome" | head -1)
"$root/scripts/autocorrect-lab.sh" paste-edit "$pid" com.google.Chrome 2000 "$out/chrome.txt" blind

grep -h RESULT "$out"/*.txt
if grep -h RESULT "$out"/*.txt | grep -q "exact=false\|draft=false"; then
  echo "FAIL (details in $out)"; exit 1
fi
echo "PASS (details in $out)"
