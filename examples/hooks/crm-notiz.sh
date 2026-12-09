#!/bin/sh
# Sokki hook: a CRM note before every calendar meeting (HOOKS.md).
# on = "calendar.upcoming", before = "15m".
#
# - 15 minutes before a meeting in the calendar, writes one Markdown file
#   to $CRM_DIR (default ~/Documents/CRM): when, the link, who joins, and
#   for each person the last three meetings Sokki has with them.
# - The same meeting gets one file; a second run replaces it.
# - Nothing leaves the Mac. In `sokki hooks test` it only prints the note.
set -eu

payload=$(cat)
field() { printf '%s' "$payload" | sed -n "s/.*\"$1\":\"\([^\"]*\)\".*/\1/p" | head -n 1; }

title=$(field title)
start=$(field start)
link=$(field link)
# "participants":["Ich","Anna Beispiel"] -> one name per line
people=$(printf '%s' "$payload" |
  sed -n 's/.*"participants":\[\([^]]*\)\].*/\1/p' |
  tr ',' '\n' | sed 's/^"//; s/"$//')

note() {
  echo "# ${title:-Meeting}"
  echo
  echo "- Beginn: ${start}"
  [ -z "$link" ] || echo "- Link: ${link}"
  echo
  echo "## Wer dabei ist"
  printf '%s\n' "$people" | while IFS= read -r p; do
    [ -n "$p" ] || continue
    echo
    echo "### $p"
    if [ -n "${SOKKI_BIN:-}" ] && [ "${SOKKI_HOOK_TEST:-}" != 1 ]; then
      "$SOKKI_BIN" meetings --person "$p" -n 3 2>/dev/null || echo "(keine Meetings)"
    else
      echo "(die letzten drei Meetings mit $p)"
    fi
  done
}

if [ "${SOKKI_HOOK_TEST:-}" = 1 ]; then
  echo "would write to ${CRM_DIR:-$HOME/Documents/CRM}:"
  note
  exit 0
fi

dir=${CRM_DIR:-$HOME/Documents/CRM}
mkdir -p "$dir"
day=$(printf '%s' "$start" | cut -c1-10)
safe=$(printf '%s' "${title:-Meeting}" | tr '/:' '--')
file="$dir/$day $safe.md"
note >"$file"
echo "wrote $file"
