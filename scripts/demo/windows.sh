#!/usr/bin/env bash
# The Windows cut of the demo video (docs/demo-video.md): the Mac video with
# only what differs painted over (video/src/Composition.tsx, SokkiDemoWindows),
# under the Mac video's own music track.
#   scripts/demo/windows.sh   # → website/demo-win.{mp4,webm,jpg}
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
mkdir -p video/public/shots video/out
cp website/demo.mp4 video/public/shots/mac-demo.mp4
(cd video && npx remotion render SokkiDemoWindows out/demo-windows-master.mp4 \
  --scale=0.75 --crf=14 --concurrency=4 --log=error)
m=video/out/demo-windows-master.mp4
ffmpeg -loglevel error -y -i "$m" -i website/demo.mp4 -map 0:v -map 1:a -c:v libx264 -crf 24 -preset slow \
  -pix_fmt yuv420p -c:a copy -movflags +faststart website/demo-win.mp4
ffmpeg -loglevel error -y -i "$m" -i website/demo.mp4 -map 0:v -map 1:a -c:v libvpx-vp9 -b:v 0 -crf 38 -row-mt 1 \
  -pix_fmt yuv420p -c:a libopus -b:a 128k website/demo-win.webm
ffmpeg -loglevel error -y -ss 10.5 -i "$m" -frames:v 1 -q:v 3 website/demo-win.jpg
ls -la website/demo-win.*
