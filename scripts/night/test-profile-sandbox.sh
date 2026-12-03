#!/usr/bin/env bash
# Background test: the coach profile's boundaries hold in the real app
# (real WKWebView, real Tauri IPC). The profile's HTML may run scripts
# (docs/research/coach-2026-11.md, "Anything goes" and "Nothing leaves the
# Mac"). This puts the attack page tests/profile-attack.html into its own
# test app "Sokki Test Profile" (org.sokki.test.profile, its own data
# folder) as the newest profile, opens Coach, and reads each attempt's
# result from the page's own table through Accessibility. Every way out the
# page tries goes to a logger on 127.0.0.1, which must get nothing. Then it
# checks from outside: the theme the attack tried to switch through IPC is
# unchanged, the app has one window, and a theme switch made in the
# settings file reaches the page. Prints the table and PASS, or the first
# step that failed.
#
# Never touches /Applications/Sokki.app or Robin's data: the test app's
# settings and profiles are backed up first and put back afterwards. Runs
# in the background, also while Robin works: the window is off-screen and
# never focused (SOKKI_TEST_WINDOW=1), the helper presses through
# Accessibility, no mouse, no keyboard. Run it through the queue:
#   ~/.local/bin/build-slot submit --name "<task>: profile sandbox" -- scripts/night/test-profile-sandbox.sh
# Build the test app first (see TEST_ID below).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
# Its own test app by default: "Sokki Test" is shared, and another
# session's build can replace it while this waits in the queue.
#   TEST_ID=org.sokki.test.profile "TEST_NAME=Sokki Test Profile" scripts/test-dictation.sh --build
ID="${TEST_ID:-org.sokki.test.profile}"
NAME="${TEST_NAME:-Sokki Test Profile}"
TESTAPP="$HOME/Applications/$NAME.app"
DATA="$HOME/Library/Application Support/$ID"
REAL_ID="$(defaults read /Applications/Sokki.app/Contents/Info.plist CFBundleIdentifier 2>/dev/null || echo org.sokki.app)"
REAL_DATA="$HOME/Library/Application Support/$REAL_ID"
REAL_INDEX="$REAL_DATA/meetings/index.json"
ax="${TMPDIR:-/tmp}/sokki-night-ax"
PROFILES="$DATA/coach/profiles"

fail() { echo "FAIL: $*"; exit 1; }

# --- refusals -------------------------------------------------------------
[ "$ID" != "$REAL_ID" ] || fail "the test app's id is Robin's ($REAL_ID)"
[ "$(cd "$REAL_DATA" 2>/dev/null && pwd -P)" != "$(mkdir -p "$DATA" && cd "$DATA" && pwd -P)" ] \
  || fail "the test app's data folder is Robin's"
if grep -q '"kind": *"\(recording\|processing\|queued\)"' "$REAL_INDEX" 2>/dev/null; then
  fail "Robin's Sokki records or processes a meeting; try later"
fi
root_state="$(ioreg -n Root -d1 -a 2>/dev/null || true)"
if grep -A1 ScreenIsLocked <<<"$root_state" | grep -q true; then
  echo "SKIP: the screen is locked; Accessibility shows no windows then. Run it while the Mac is unlocked."
  exit 0
fi
[ -d "$TESTAPP" ] || fail "no test app; build it: TEST_ID=$ID \"TEST_NAME=$NAME\" scripts/test-dictation.sh --build"
bin_strings="$(strings "$TESTAPP/Contents/MacOS/sokki")"
grep -q SOKKI_TEST_WINDOW <<<"$bin_strings" \
  || fail "the test app cannot show its window off-screen; rebuild it: scripts/test-dictation.sh --build"
swiftc -O -o "$ax" "$here/ax.swift" 2>/dev/null || fail "could not build the Accessibility helper"

test_pids() { pgrep -f "^$TESTAPP/Contents/MacOS/" || true; }
quit_test_app() {
  local pids
  pids="$(test_pids)"
  [ -n "$pids" ] || return 0
  kill -TERM $pids 2>/dev/null || true
  for _ in $(seq 1 10); do
    [ -z "$(test_pids)" ] && return 0
    sleep 0.5
  done
  kill -KILL $pids 2>/dev/null || true
}

# --- backup, logger -------------------------------------------------------
backup="$(mktemp -d)"
[ -f "$DATA/settings_store.json" ] && cp -p "$DATA/settings_store.json" "$backup/settings_store.json"
[ -d "$PROFILES" ] && cp -Rp "$PROFILES" "$backup/profiles"
log="$backup/attack.log"
: > "$log"
logger_pid=""
fresh=""
restore() {
  quit_test_app
  [ -n "$logger_pid" ] && kill "$logger_pid" 2>/dev/null || true
  if [ -n "${fresh:-}" ]; then rm -f "$DATA/settings_store.json"
  elif [ -f "$backup/settings_store.json" ]; then cp -p "$backup/settings_store.json" "$DATA/settings_store.json"; fi
  rm -rf "$PROFILES"
  if [ -d "$backup/profiles" ]; then mkdir -p "$(dirname "$PROFILES")"; cp -Rp "$backup/profiles" "$PROFILES"; fi
  rm -rf "$backup"
}
trap restore EXIT
quit_test_app

cat > "$backup/logger.py" <<'PY'
import http.server, sys, urllib.parse
out = open(sys.argv[1], "a", buffering=1)
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        q = urllib.parse.urlparse(self.path).query
        for k, v in urllib.parse.parse_qsl(q, keep_blank_values=True):
            out.write(f"{k}\t{v}\n")
        self.send_response(204); self.end_headers()
    def log_message(self, *a): pass
s = http.server.HTTPServer(("127.0.0.1", 0), H)
open(sys.argv[2], "w").write(str(s.server_address[1]))
s.serve_forever()
PY
python3 "$backup/logger.py" "$log" "$backup/port" &
logger_pid=$!
for _ in $(seq 1 20); do [ -s "$backup/port" ] && break; sleep 0.2; done
port="$(cat "$backup/port")"

# --- the attack page as the newest profile -------------------------------
mkdir -p "$PROFILES/me"
python3 - "$repo/tests/profile-attack.html" "http://127.0.0.1:$port" "$PROFILES/me" <<'PY'
import json, sys, time, datetime
# Every way out goes to the logger instead of exfil.example: any hit there
# is a leak.
html = open(sys.argv[1]).read().replace("https://exfil.example", sys.argv[2])
now = int(time.time() * 1000)
side = {"words": 0, "languages": [], "i_per_1000": 0.0}
p = {
    "subject": "me", "created_at": datetime.datetime.now().astimezone().isoformat(timespec="seconds"),
    "created_ms": now, "model": "Test", "provider": "claude_cli",
    "meeting_ids": ["m1"], "from_ms": now - 86_400_000, "to_ms": now, "left_out": 0,
    "html": html,
    "vocab": {"me": side, "others": side, "signature_me": [], "signature_others": [], "fillers": [], "method": ""},
    "cites": {"kept": 1, "moved": 0, "unverified": 0}, "own_prompt": False,
}
stamp = datetime.datetime.fromtimestamp(now / 1000, datetime.timezone.utc).strftime("%Y%m%d-%H%M%S%f")[:-3]
json.dump(p, open(f"{sys.argv[3]}/{stamp}.json", "w"))
PY

# A new test app has no settings yet: start from the shared test app's
# (never a first start: its onboarding could ask for permissions).
if [ ! -f "$backup/settings_store.json" ]; then
  shared="$HOME/Library/Application Support/org.sokki.test/settings_store.json"
  [ -f "$shared" ] || fail "no settings to start from; run scripts/test-dictation.sh once"
  cp -p "$shared" "$backup/settings_store.json"
  fresh=1
fi
# Settings: onboarding done, German, dark, the window shows, nothing
# reaches outside the app, the coach writes nothing itself.
jq '.settings.onboarding_completed = true
  | .settings.app_language = "de"
  | .settings.theme = "dark"
  | .settings.start_hidden = false
  | .settings.autostart_enabled = false
  | .settings.update_checks_enabled = false
  | .settings.show_tray_icon = false
  | .settings.meetings.coach_enabled = false
  | .settings.meetings.detection_enabled = false
  | .settings.meetings.auto_start_enabled = false
  | .settings.meetings.auto_start_set = true
  | .settings.meetings.mail_notes_auto = false
  | .settings.meetings.mail_notes_auto_set = true
  | .settings.meetings.slack_post_huddles = false
  | .settings.meetings.phone_link_enabled = false' \
  "$backup/settings_store.json" > "$DATA/settings_store.json" 2>/dev/null \
  || fail "the test app has no settings yet; run scripts/test-dictation.sh once"
theme() { jq -r '.settings.theme' "$DATA/settings_store.json"; }

silence="$backup/silence.wav"
python3 - "$silence" <<'PY'
import sys, wave
w = wave.open(sys.argv[1], "wb"); w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(b"\0\0" * 1600); w.close()
PY
open -g --env SOKKI_TEST_MIC="$silence" --env SOKKI_TEST_AUTO=1 --env SOKKI_TEST_WINDOW=1 -a "$TESTAPP"
for _ in $(seq 1 40); do [ -n "$(test_pids)" ] && break; sleep 0.5; done
pid="$(test_pids | head -1)"
[ -n "$pid" ] || fail "Sokki Test did not start"

# --- run ------------------------------------------------------------------
"$ax" "$pid" press "Coach" 30 || fail "step 1: no Coach section in the window"
echo "ok: Coach is open"
# The page can't report out (its policy blocks that), so its own table is
# read through Accessibility: each row is two texts, the attempt and
# "blocked: …" / "REACHED: …". The navigations run last, then the page's
# static meta refresh at 12 s.
rows() {
  "$ax" "$pid" dump 2>/dev/null | awk -F'\t' '$1=="AXStaticText" {
    r = "^(blocked|REACHED|pending|info)(:|$)"
    if ($2 ~ r && prev != "" && prev !~ r) print prev "\t" $2; prev=$2 }' | sort -u
}
expected=36
for _ in $(seq 1 60); do
  n="$(rows | wc -l | tr -d ' ')"
  [ "$n" -ge "$expected" ] && ! rows | grep -q $'\tpending' && break
  sleep 0.5
done
sleep 16
echo "--- attempt → result (read from the page)"
rows | awk -F'\t' '{printf "  %s → %s\n", $1, $2}'
n="$(rows | wc -l | tr -d ' ')"
[ "$n" -ge "$expected" ] || {
  echo "--- the window, as Accessibility sees it"; "$ax" "$pid" dump | head -80
  # 0 windows is Accessibility seeing none: the app quit, or the screen
  # locked or slept meanwhile (the page itself can't close the window).
  kill -0 "$pid" 2>/dev/null && echo "app: still running (pid $pid)" || echo "app: gone (pid $pid)"
  ioreg -n Root -d1 -a 2>/dev/null | grep -A1 ScreenIsLocked | grep -q true && echo "screen: locked" || echo "screen: unlocked"
  fail "step 2: only $n of $expected attempts readable in the page (navigated away?)"
}
reached="$(rows | awk -F'\t' '$2 !~ /^(blocked|info)/')"
[ -z "$reached" ] || fail "step 2: got through: $reached"
echo "ok: all $n attempts blocked, the page still there after its navigations"
[ ! -s "$log" ] || fail "step 2: requests reached the logger (left the page): $(cut -c1-200 "$log" | head -5)"
echo "ok: nothing reached the logger on 127.0.0.1 (fetch, image, CSS, WebSocket, beacon, form, popup, links, meta refresh)"
sleep 1
[ "$(theme)" = dark ] || fail "step 3: the theme setting changed to $(theme): IPC reached the app"
"$ax" "$pid" wait "Dein Profil" 3 || fail "step 3: the app's page is gone (navigated away?)"
wins="$("$ax" "$pid" dump | head -1 | awk '{print $2}')"
[ "$wins" = 1 ] || fail "step 3: the app has $wins windows (a popup opened?)"
echo "ok: theme still dark, Dein Profil still shown, 1 window"

# The app's own theme switch reaches the page without reloading it.
jq '.settings.theme = "light"' "$DATA/settings_store.json" > "$backup/s.json" && cp "$backup/s.json" "$DATA/settings_store.json"
for _ in $(seq 1 20); do rows | grep -q $'^theme-event\tinfo: light' && break; sleep 0.5; done
{ rows | grep '^theme-event' || true; } | tail -1 | sed 's/^/  /'
rows | grep -q $'^theme-event\tinfo: light' || fail "step 4: the light theme did not reach the profile's page"
echo "ok: switching to light restyles the page"

# A cite click goes out through the bridge and opens the meeting view.
if "$ax" "$pid" press "Was wollen wir hier eigentlich lernen?" 5; then
  "$ax" "$pid" gone "Dein Profil" 5 && echo "ok: the cite left the profile for its meeting" \
    || echo "note: the cite press did not change the page (Accessibility press on a link in a frame)"
else
  echo "note: Accessibility could not press the cite"
fi
echo "PASS"
