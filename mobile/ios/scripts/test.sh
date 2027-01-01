#!/bin/bash
# Builds Sokki for a simulator and runs Tests/ on it. Screenshots end up in
# build/shots. No microphone and no Mac link needed:
#   scripts/test.sh [xcodebuild's -only-testing:… flags]
# SOKKI_SIM: the simulator's name (default "iPhone 17 Pro").
# SOKKI_MODEL: a downloaded parakeet-ultra folder, so the dictation
# test doesn't fetch 630 MB again; without one it is skipped.
set -euo pipefail
cd "$(dirname "$0")/.."
SIM="${SOKKI_SIM:-iPhone 17 Pro}"
# By its id: with a name alone Xcode only looks among the newest iOS.
DEVICE="$(xcrun simctl list devices available | sed -n "s/^ *$SIM (\\([0-9A-F-]*\\)).*/\\1/p" | head -1)"
[[ -n "$DEVICE" ]] || { echo "no simulator \"$SIM\"" >&2; exit 1; }
xcodegen --quiet
xcrun simctl boot "$SIM" 2>/dev/null || true
xcrun simctl bootstatus "$SIM" >/dev/null
xcodebuild build-for-testing -quiet -project Sokki.xcodeproj -scheme Sokki \
  -destination "platform=iOS Simulator,id=$DEVICE" -derivedDataPath build
APP=build/Build/Products/Debug-iphonesimulator/Sokki.app
xcrun simctl install "$SIM" "$APP"
ID="$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$APP/Info.plist")"
xcrun simctl privacy "$SIM" grant microphone "$ID"

SHARED="$(xcrun simctl get_app_container "$SIM" "$ID" "group.$ID")"
SKIP=()
if [[ -n "${SOKKI_MODEL:-}" ]]; then
  mkdir -p "$SHARED/models"
  [[ -d "$SHARED/models/parakeet-ultra" ]] || cp -R "$SOKKI_MODEL" "$SHARED/models/parakeet-ultra"
fi
[[ -d "$SHARED/models/parakeet-ultra" ]] || SKIP=(-skip-testing:SokkiUITests/SokkiUITests/test{4_dictates,5_dictatesInAnotherApp})
# Words whose fix an earlier run undid stay as typed; test3 needs them fixed.
for p in "${SHARED%/Shared/*}"/Data/PluginKitPlugin/*/Library/Preferences/"$ID.keyboard.plist"; do
  [[ -f "$p" ]] && xcrun simctl spawn "$SIM" defaults delete "${p%.plist}" kept_words 2>/dev/null || true
done
# Text without anyone's voice or name in it; the pauses end pieces
# (pieces.rs), where text once got lost.
say -v Samantha -o "$SHARED/sokki_test.wav" --file-format=WAVE --data-format=LEI16@16000 \
  "Hello, the meeting starts at ten tomorrow, so please bring the numbers from last week. [[slnc 900]] \
The garden needs apple trees and a few berries before the end of spring. [[slnc 900]] \
The kitchen needs a new table, four chairs and a brighter lamp above the sink. [[slnc 900]] \
For the holidays everybody would like to travel to the sea for at least two weeks. [[slnc 900]] \
The car has to go to the garage on Monday for new tires and an oil change."

# The page for test3_fixesFastTypingInCodeMirror (it fetches the editor itself).
python3 -m http.server 8765 --bind 127.0.0.1 --directory Tests >/dev/null 2>&1 &
trap "kill $! 2>/dev/null || true" EXIT
rm -rf build/result.xcresult build/shots
STATUS=0
xcodebuild test-without-building -project Sokki.xcodeproj -scheme Sokki \
  -destination "platform=iOS Simulator,id=$DEVICE" -derivedDataPath build \
  -resultBundlePath build/result.xcresult ${SKIP[@]+"${SKIP[@]}"} "$@" || STATUS=$?
xcrun xcresulttool export attachments --path build/result.xcresult --output-path build/shots >/dev/null || true
exit $STATUS
