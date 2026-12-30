#!/usr/bin/env bash
# Measure TinyASR (github.com/dkaraush/tinyasr) on the `asr-noise` set, next to the GGUF
# models of run.sh. Writes $SOKKI_EVALS/runs/asr-bench/tinyasr-<variant>/<condition>.jsonl;
# score with `uv run scripts/asr-bench/score.py`.
#
#   scripts/asr-bench/run-tinyasr.sh                 # variants file, stream, file-lid
#   VARIANTS="file" CONDS="clean" scripts/asr-bench/run-tinyasr.sh
#
# Needs the checkout in $SOKKI_EVALS/models/asr/tinyasr with the models unpacked into
# unpacked/ (fr-de.tzf, en-es-it-pt.tzf, silero_vad.onnx, tinylid.bin):
#   git clone https://github.com/dkaraush/tinyasr $SOKKI_EVALS/models/asr/tinyasr
#   for f in fr-de en-es-it-pt; do gunzip -c models/$f.tzf.gz > unpacked/$f.tzf; done; ...
# Loads models: one build-slot turn, never while Sokki records or processes a meeting, and
# on Robin's Mac only from 23:30 (no model runs by day).
# docs/research/tinyasr-2026-12.md
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
EVALS="${SOKKI_EVALS:-$HOME/sokki-evals}"
SRC="$EVALS/models/asr/tinyasr"
DATA="$EVALS/asr-noise/data"
CONDS="${CONDS:-clean cafe-10 cafe-5 cafe-0 restaurant-5 street-5}"
VARIANTS="${VARIANTS:-file stream file-lid}"
CRATE="$HERE/tinyasr"
BIN="$CRATE/target/release/tinyasr-bench"
INDEX="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"

[ -d "$SRC/unpacked" ] || { echo "no models at $SRC/unpacked (see the header)" >&2; exit 1; }
[ -d "$DATA" ] || { echo "no set at $DATA: run scripts/asr-bench/make_set.py" >&2; exit 1; }

meeting_busy() {
  [ -f "$INDEX" ] && python3 -I -c '
import json, sys
d = json.load(open(sys.argv[1]))
busy = [m for m in d if (m.get("status") or {}).get("kind") in ("recording", "processing")]
sys.exit(0 if busy else 1)' "$INDEX"
}

if [ "${1:-}" = "--inner" ]; then
  for v in $VARIANTS; do
    out="$EVALS/runs/asr-bench/tinyasr-$v"; mkdir -p "$out"
    case "$v" in
      file) envs=(TINYASR_MODE=file) ;;
      file-1t) envs=(TINYASR_MODE=file TINYASR_THREADS=1) ;;
      file-greedy) envs=(TINYASR_MODE=file TINYASR_BEAM=1) ;;
      stream) envs=(TINYASR_MODE=stream) ;;
      file-lid) envs=(TINYASR_MODE=file TINYASR_LID=1) ;;
      *) echo "unknown variant $v" >&2; exit 2 ;;
    esac
    for c in $CONDS; do
      [ -s "$out/$c.jsonl" ] && grep -q '"summary"' "$out/$c.jsonl" && continue
      if meeting_busy; then echo "meeting started: stopping, rerun to continue" >&2; exit 3; fi
      echo "== tinyasr-$v / $c"
      env "${envs[@]}" "$BIN" "$SRC/unpacked" "$DATA/manifest-$c.jsonl" "$out/$c.jsonl.part" 2> "$out/$c.log" \
        && mv "$out/$c.jsonl.part" "$out/$c.jsonl" || echo "failed: $out/$c.log" >&2
    done
  done
  exit 0
fi

ln -sfn "$SRC" "$CRATE/vendor/tinyasr" 2>/dev/null || { mkdir -p "$CRATE/vendor"; ln -sfn "$SRC" "$CRATE/vendor/tinyasr"; }
if [ ! -x "$BIN" ]; then
  export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
  (cd "$CRATE" && RUSTFLAGS="-C target-cpu=native" cargo build --release)
fi
while meeting_busy; do echo "meeting busy, waiting"; sleep 60; done
"$HOME/.local/bin/build-slot" run --priority normal --name "asr-bench tinyasr" -- \
  env CONDS="$CONDS" VARIANTS="$VARIANTS" "$0" --inner
