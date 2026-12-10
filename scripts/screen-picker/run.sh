#!/bin/bash
# Real capture check for "Meeting with screen" with macOS's picker
# (docs/research/screen-picker-2026-12.md): builds Sokki's capture code with
# a small main, records the frontmost normal window of APP (default Google Chrome)
# for SECONDS through the same path a window chosen in the picker takes, and
# prints frames, size and codec. The video is deleted unseen. Needs a shell
# that may record the screen; nothing comes to the front.
#
#   scripts/screen-picker/run.sh [APP] [SECONDS]
set -euo pipefail
cd "$(dirname "$0")/../.."
APP=${1:-Google Chrome}
SECONDS_REC=${2:-4}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
swiftc -O -parse-as-library -import-objc-header src-tauri/swift/video_capture.h \
  src-tauri/swift/video_capture.swift -o "$WORK/lib.o" -c -module-name vc 2>/dev/null
swiftc -O -import-objc-header src-tauri/swift/video_capture.h scripts/screen-picker/main.swift \
  "$WORK/lib.o" -o "$WORK/picker-check" 2>/dev/null
WID=$(swift -e 'import CoreGraphics
let app = CommandLine.arguments[1]
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
if let w = list.first(where: { ($0[kCGWindowOwnerName as String] as? String) == app && ($0[kCGWindowLayer as String] as? Int) == 0 }) { print(w[kCGWindowNumber as String] as! Int) }' "$APP")
[[ -n "$WID" ]] || { echo "no window of $APP on screen"; exit 1; }
"$WORK/picker-check" "$WID" "$WORK/screen.mov" "$SECONDS_REC"
ffprobe -v error -count_packets -select_streams v -show_entries stream=codec_name,width,height,nb_read_packets \
  -of csv=p=0 "$WORK/screen.mov" | sed 's/^/video: /'
