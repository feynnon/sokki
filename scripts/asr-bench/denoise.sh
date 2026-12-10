#!/usr/bin/env bash
# Denoised copies of `asr-noise` conditions, to measure a denoiser before
# speech recognition. Each variant becomes a condition "<cond>+<variant>" with
# its own manifest; run.sh measures it like any other (CONDS=...).
#
#   scripts/asr-bench/denoise.sh [COND ...]     # default: clean cafe-5 cafe-0 restaurant-5
#
# Variants (all at 48 kHz, as the app's microphone delivers, then back to 16 kHz):
#   norm     no denoiser, only the same peak normalisation (the fair baseline)
#   rnnoise  RNNoise (ffmpeg arnndn, GregorR "sh" model; nnnoiseless in Rust)
#   dfn      DeepFilterNet 3 (deep-filter 0.5.6), full suppression
#   dfn12    DeepFilterNet 3, at most 12 dB less noise (keeps some, fewer artifacts)
#   apple    macOS Sound Isolation audio unit (sound_isolation.swift)
# Tools go to $SOKKI_EVALS/asr-noise/tools (README there has the URLs).
# Prints each variant's speed (seconds of audio per second of work).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EVALS="${SOKKI_EVALS:-$HOME/sokki-evals}"
DATA="$EVALS/asr-noise/data"
TOOLS="$EVALS/asr-noise/tools/dl"
if [ $# -gt 0 ]; then CONDS=("$@"); else CONDS=(clean cafe-5 cafe-0 restaurant-5); fi
VARIANTS="${VARIANTS:-norm rnnoise dfn dfn12 apple}"
ISO="$TOOLS/sound_isolation"
[ -x "$ISO" ] || swiftc -O "$ROOT/scripts/asr-bench/sound_isolation.swift" -o "$ISO"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT

for c in "${CONDS[@]}"; do
  for v in $VARIANTS; do
    dst="$DATA/$c+$v"; man="$DATA/manifest-$c+$v.jsonl"
    [ -s "$man" ] && continue
    mkdir -p "$dst" "$TMP/in" "$TMP/out"; rm -f "$TMP"/in/* "$TMP"/out/*
    # Peak-normalise to -1 dBFS first: some FLEURS recordings peak at -46 dB,
    # far below a real microphone, and DeepFilterNet then removes all of it.
    for f in "$DATA/$c"/*.wav; do
      peak=$(ffmpeg -hide_banner -i "$f" -af volumedetect -f null - 2>&1 | sed -n 's/.*max_volume: \(-*[0-9.]*\) dB/\1/p')
      gain=$(python3 -c "print(-1 - float('${peak:-0}'))")
      ffmpeg -v error -y -i "$f" -af "volume=${gain}dB" -ar 48000 "$TMP/in/$(basename "$f")"
    done
    start=$(date +%s.%N)
    case $v in
      norm) cp "$TMP"/in/*.wav "$TMP/out/" ;;  # the level change alone, as baseline
      rnnoise)
        for f in "$TMP"/in/*.wav; do
          ffmpeg -v error -y -i "$f" -af "arnndn=m=$TOOLS/sh.rnnn" "$TMP/out/$(basename "$f")"
        done ;;
      dfn)   "$TOOLS/deep-filter" -D -o "$TMP/out" "$TMP"/in/*.wav >/dev/null 2>&1 ;;
      dfn12) "$TOOLS/deep-filter" -D -a 12 -o "$TMP/out" "$TMP"/in/*.wav >/dev/null 2>&1 ;;
      apple)
        args=(); for f in "$TMP"/in/*.wav; do args+=("$f" "$TMP/out/$(basename "$f")"); done
        "$ISO" "${args[@]}" ;;
    esac
    end=$(date +%s.%N)
    for f in "$TMP"/out/*.wav; do
      ffmpeg -v error -y -i "$f" -ac 1 -ar 16000 -sample_fmt s16 "$dst/$(basename "$f")"
    done
    python3 -I - "$DATA/manifest-$c.jsonl" "$dst" "$man" "$start" "$end" <<'PY'
import json, sys, wave, os
src, dst, man, start, end = sys.argv[1:]
lines, secs = [], 0.0
for l in open(src):
    o = json.loads(l)
    o["wav"] = os.path.join(dst, os.path.basename(o["wav"]))
    with wave.open(o["wav"]) as w:
        secs += w.getnframes() / w.getframerate()
    lines.append(json.dumps(o))
open(man, "w").write("\n".join(lines) + "\n")
print(f"{os.path.basename(dst)}: {secs:.0f} s audio, x{secs / (float(end) - float(start)):.0f} real time")
PY
  done
done
