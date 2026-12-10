#!/usr/bin/env bash
# Night test: Sokki's "Erlauben" really registers the app with macOS, so it
# shows up in System Settings › Screen & System Audio Recording with a
# switch (8.12.2026: on Robin's Mac it didn't; macOS filed the request
# under an old bundle id and the list had no Sokki).
#
# Copies the test app to a bundle with a fresh bundle id that has never
# asked, re-signs it ("Sokki Dev"), and runs a made-up meeting where the
# launch dialog is answered "allow" and Sokki asks macOS for real
# (SOKKI_TEST_SCREEN_REAL_ASK). Then reads macOS's permission database
# read-only: PASS when it holds a Screen Recording row for exactly that
# bundle id (the row the list shows), FAIL otherwise. Prints tccd's own
# lines for the request.
#
# NIGHT ONLY: macOS shows its own Screen Recording alert on screen for the
# fresh app. Nobody clicks it (never click permission buttons); it stays
# until someone closes it ("Deny" is fine: the row exists by then).
# Never runs tccutil, never touches /Applications/Sokki.app or Robin's data.
#   ~/.local/bin/build-slot submit --name "screen register (night)" -- scripts/night/test-screen-register.sh
# Build the test app first: scripts/test-dictation.sh --build
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
SRC="$HOME/Applications/Sokki Test.app"
[[ -d "$SRC" ]] || { echo "No test app; run: scripts/test-dictation.sh --build" >&2; exit 1; }
STAMP="$(date +%Y%m%d%H%M)"
ID="org.sokki.test.scrreg$STAMP"
WORK="$(mktemp -d)"
APP="$WORK/Sokki Test Reg.app"
trap 'rm -rf "$WORK"' EXIT
TCC="/Library/Application Support/com.apple.TCC/TCC.db"

row() {
  sqlite3 -readonly "$TCC" \
    "select client||' auth='||auth_value||' reason='||auth_reason from access where service='kTCCServiceScreenCapture' and client='$ID'" 2>&1
}

cp -R "$SRC" "$APP"
plutil -replace CFBundleIdentifier -string "$ID" "$APP/Contents/Info.plist"
plutil -replace CFBundleName -string "Sokki Test Reg" "$APP/Contents/Info.plist"
codesign --force --deep -s "Sokki Dev" "$APP" 2>/dev/null
before="$(row)"
[[ -z "$before" ]] || { echo "FAIL: $ID has a row already: $before"; exit 1; }

# Made-up audio (no real voices).
say -o "$WORK/mic.aiff" "This is a made up meeting to test the screen permission. Nothing here is real."
say -v Samantha -o "$WORK/sys.aiff" "Thanks. Let's check that Sokki shows up in the list."
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/mic.aiff" "$WORK/mic.wav"
afconvert -f WAVE -d LEI16@16000 -c 1 "$WORK/sys.aiff" "$WORK/sys.wav"

START="$(date '+%Y-%m-%d %H:%M:%S')"
TESTAPP="$APP" SCREEN_ASK=allow SCREEN_CHECK_AFTER=1 SCREEN_FAIL=denied SCREEN_REAL_ASK=1 \
  "$root/scripts/test-meeting.sh" "$WORK/mic.wav" "$WORK/sys.wav" 15 2>&1 \
  | grep -E "Screen video|Test mode: the Screen|A meeting of Robin" || true
sleep 2
echo "--- tccd"
/usr/bin/log show --info --start "$START" --predicate 'process == "tccd"' --style compact 2>/dev/null \
  | grep -E "$ID" | grep -E "Update Access Record|Handling access request to kTCCServiceScreenCapture" \
  | cut -c1-240 | head -6 || true
after="$(row)"
echo "--- TCC row: ${after:-none}"
if [[ -n "$after" ]]; then
  echo "SCREEN_REGISTER: PASS ($ID is in Screen & System Audio Recording)"
else
  echo "SCREEN_REGISTER: FAIL (no row for $ID)"
  exit 1
fi
