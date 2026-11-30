#!/usr/bin/env bash
# Turns the demo video into the files sokki.org serves (docs/demo-video.md).
#   scripts/demo/cut.sh <shot>… [-m music.mp3] [-o website]
# Joins the shots (usually one: video/out/demo-master.mp4), lays the music
# under them (cut to length, faded, -16 LUFS) and writes demo.mp4 (H.264 +
# AAC, 1440 px, faststart), demo.webm (VP9 + Opus) and demo.jpg (poster).
# The music file itself never goes into the repo: its licence allows it in a
# video, not on its own.
set -euo pipefail
out=website
music=
shots=()
while [ $# -gt 0 ]; do
  case $1 in
    -o) out=$2; shift 2;;
    -m) music=$2; shift 2;;
    *) shots+=("$1"); shift;;
  esac
done
[ ${#shots[@]} -gt 0 ] || { echo "usage: $0 <shot>… [-m music] [-o dir]" >&2; exit 1; }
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
len=$(ffprobe -v error -show_entries format=duration -of csv=p=0 "$tmp/all.mp4")
audio=(-an)
if [ -n "$music" ]; then
  fade=$(awk -v l="$len" 'BEGIN { printf "%.2f", l - 3 }')
  ffmpeg -loglevel error -y -i "$music" \
    -af "atrim=0:$len,asetpts=PTS-STARTPTS,afade=t=in:d=0.3,afade=t=out:st=$fade:d=3,loudnorm=I=-16:TP=-1.5" \
    -ar 48000 "$tmp/music.wav"
  audio=(-i "$tmp/music.wav" -map 0:v -map 1:a -shortest)
fi
ffmpeg -loglevel error -y -i "$tmp/all.mp4" "${audio[@]}" -c:v libx264 -crf 24 -preset slow \
  -c:a aac -b:a 160k -movflags +faststart "$out/demo.mp4"
ffmpeg -loglevel error -y -i "$tmp/all.mp4" "${audio[@]}" -c:v libvpx-vp9 -b:v 0 -crf 38 -row-mt 1 \
  -c:a libopus -b:a 128k "$out/demo.webm"
ffmpeg -loglevel error -y -ss 10.5 -i "$tmp/all.mp4" -frames:v 1 -q:v 3 "$out/demo.jpg"
ls -la "$out"/demo.*
