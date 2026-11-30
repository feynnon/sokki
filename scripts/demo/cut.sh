#!/usr/bin/env bash
# Joins the demo shots into the 30–45 s video for sokki.org and the README.
#   scripts/demo/cut.sh <shot1> <shot2> … [-o website]
# Writes demo.mp4 (H.264, 1440 px wide, no audio, faststart), demo.webm (VP9)
# and demo.jpg (poster, first frame of shot 2). See docs/demo-video.md.
set -euo pipefail
out=website
shots=()
while [ $# -gt 0 ]; do
  case $1 in -o) out=$2; shift 2;; *) shots+=("$1"); shift;; esac
done
[ ${#shots[@]} -gt 0 ] || { echo "usage: $0 <shot>… [-o dir]" >&2; exit 1; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
i=0
for s in "${shots[@]}"; do
  # Same size, frame rate and pixel format for every shot, so concat works.
  ffmpeg -loglevel error -y -i "$s" -an \
    -vf "scale=1440:-2:flags=lanczos,fps=30,format=yuv420p" \
    -c:v libx264 -crf 18 -preset slow "$tmp/$i.mp4"
  echo "file '$tmp/$i.mp4'" >> "$tmp/list.txt"
  i=$((i+1))
done
ffmpeg -loglevel error -y -f concat -safe 0 -i "$tmp/list.txt" -c copy "$tmp/all.mp4"
ffmpeg -loglevel error -y -i "$tmp/all.mp4" -c:v libx264 -crf 23 -preset slow \
  -movflags +faststart -an "$out/demo.mp4"
ffmpeg -loglevel error -y -i "$tmp/all.mp4" -c:v libvpx-vp9 -b:v 0 -crf 36 -an "$out/demo.webm"
ffmpeg -loglevel error -y -ss 4 -i "$tmp/all.mp4" -frames:v 1 -q:v 3 "$out/demo.jpg"
ls -la "$out"/demo.*
