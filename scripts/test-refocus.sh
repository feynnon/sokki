#!/usr/bin/env bash
# Background test: the dictation's field gets the focus back at the stop
# (instant_paste::refocus, mac::FocusAtStart). 29 Dec 2026: a dictation into
# T3 Code stopped with the app's focus on another element, and the paste went
# nowhere. A made-up chat page in the backstage Chrome (hidden display, never
# in front) plays the app; the lab (scripts/autocorrect-lab.sh) keeps the
# focused field, the page moves the focus, the lab restores it.
#   scripts/test-refocus.sh              # build the lab into a scratch dir, run 7 cases
#   REFOCUS=off scripts/test-refocus.sh  # as before the fix: the first two fail
# Each run starts its own Chrome, so the first case is a first dictation into it: no
# wake beforehand, exactly as Sokki meets Chrome or Electron the first time.
# Exit 0 when every case ends with the expected element focused.
set -uo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
bs="${BACKSTAGE:-$HOME/PycharmProjects/backstage}"
tmp="$(mktemp -d)"
export LAB_DIR="$tmp/lab"
"$root/scripts/autocorrect-lab.sh" build >/dev/null || exit 1
lab="$LAB_DIR/Sokki Autocorrect Lab.app"
cleanup() { (cd "$bs" && ./backstage down >/dev/null 2>&1); rm -rf "$tmp"; }
trap cleanup EXIT
(cd "$bs" && ./backstage up >"$tmp/up.log" 2>&1 &)
for _ in $(seq 50); do grep -q stage: "$tmp/up.log" && break; sleep 0.2; done
# A copy outside the checkout: the stage Chrome showed an error page for the worktree path.
cp "$root/crates/sokki-autocorrect/examples/lab/refocus.html" "$tmp/refocus.html"
page="file://$tmp/refocus.html"
web() { (cd "$bs" && ./backstage web "$@") | tail -1; }
# Opened with the page, so the page has the keyboard focus, not the address bar. Now and then
# the stage Chrome starts without a focused window (document.hasFocus() false); then it shows
# Accessibility no focused element at all, unlike any app a person dictates into. Started
# again, up to 5 times, until its window has the focus; else SKIP (exit 3).
pid=""
focused=""
for try in 1 2 3 4 5; do
  (cd "$bs" && ./backstage chrome "$page" >"$tmp/chrome.log" 2>&1 &)
  for _ in $(seq 50); do grep -q keeping "$tmp/chrome.log" && break; sleep 0.2; done
  pid=$(grep -o 'keeping: [0-9]*' "$tmp/chrome.log" | grep -o '[0-9]*')
  for _ in $(seq 20); do
    [ "$(web eval "!!document.getElementById('composer')" 2>/dev/null)" = true ] && break
    sleep 1
  done
  for _ in $(seq 10); do
    [ "$(web eval "document.hasFocus()" 2>/dev/null)" = true ] && { focused=1; break 2; }
    sleep 0.5
  done
  echo "(stage Chrome without a focused window, try $try; starting it again)"
  (cd "$bs" && ./backstage down >/dev/null 2>&1)
  (cd "$bs" && ./backstage up >"$tmp/up.log" 2>&1 &)
  for _ in $(seq 50); do grep -q stage: "$tmp/up.log" && break; sleep 0.2; done
done
[ -n "$focused" ] || { echo "SKIP: the stage Chrome never got a focused window"; exit 3; }
web eval "const i=document.createElement('input');i.id='search';document.body.appendChild(i);1" >/dev/null
fail=0
case_() { # <name> <js that moves the focus> <element focused at the end> <result, a regex>
  web eval "document.getElementById('composer').focus();1" >/dev/null
  rm -f "$tmp/sig" "$tmp/out"
  open -g -n "$lab" --args refocus "$pid" "$tmp/sig" "$tmp/out" ${REFOCUS:-}
  for _ in $(seq 80); do [ -s "$tmp/out" ] && break; sleep 0.1; done
  web eval "$2;1" >/dev/null
  sleep 0.3
  touch "$tmp/sig"
  for _ in $(seq 80); do grep -q -e after: -e "no text field" "$tmp/out" 2>/dev/null && break; sleep 0.1; done
  sleep 0.2
  got=$(web eval "document.activeElement.id||document.activeElement.tagName" | tr -d '"')
  if [ "$got" = "$3" ] && grep -qE "restore: ($4)" "$tmp/out"; then
    echo "ok   $1: $(grep -e start: "$tmp/out" | head -1); $(grep restore: "$tmp/out")"
  else
    echo "FAIL $1: $got, $(tr '\n' ' ' <"$tmp/out")"; fail=1
  fi
}
# First: Chrome freshly started, never asked for its fields before (as the first dictation
# into T3 Code or Chrome since Sokki started).
case_ "first dictation, focus on a button" "document.getElementById('approve').focus()" composer 'Restored\("AXButton"\)'
case_ "focus off, text selected" "document.activeElement.blur();const r=document.createRange();r.selectNodeContents(document.getElementById('msg'));getSelection().removeAllRanges();getSelection().addRange(r)" composer 'Restored'
case_ "another field chosen" "document.getElementById('search').focus()" search 'OtherField|Kept'
case_ "a rich editor chosen (contenteditable)" "document.getElementById('editor').focus()" editor 'OtherField|Kept'
case_ "focus stays" "void 0" composer 'Kept'
case_ "another page (a frame, like another tab)" "document.getElementById('frame').contentDocument.getElementById('other').focus()" frame 'OtherPlace|Kept'
case_ "the page is busy for 1.5 s" "setTimeout(()=>{const e=Date.now()+1500;while(Date.now()<e){}},0)" composer 'NoAnswer|Kept'
exit $fail
