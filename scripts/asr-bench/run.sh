#!/usr/bin/env bash
# Measure speech models against the `asr-noise` set: WER, speed, memory.
#
#   scripts/asr-bench/run.sh MODEL.gguf [MODEL.gguf ...]      # all conditions
#   CONDS="clean cafe-5" scripts/asr-bench/run.sh MODEL.gguf   # some
#   scripts/asr-bench/score.py                                  # the table
#
# A model is a path or a file name in $SOKKI_EVALS/models/asr. Output goes to
# $SOKKI_EVALS/runs/asr-bench/<model>/<condition>.jsonl; a finished condition
# is skipped, so a stopped run picks up where it left. Runs one model at a
# time through build-slot (heavy job), and waits while Sokki records or
# processes a meeting. `ASR_BENCH_LANG=1` gives each clip's language as a
# hint; `ASR_BENCH_VOCAB=file` a vocabulary (models that take one).
# How to try a new model in an hour: docs/research/transcription-quality-2026-12.md.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
EVALS="${SOKKI_EVALS:-$HOME/sokki-evals}"
DATA="$EVALS/asr-noise/data"
CONDS="${CONDS:-clean cafe-10 cafe-5 cafe-0 restaurant-5 street-5}"
TAG="${ASR_BENCH_TAG:-}"
BIN="$ROOT/crates/meeting-e2e/target/release/examples/asr_bench"
INDEX="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"

[ -d "$DATA" ] || { echo "no set at $DATA: run scripts/asr-bench/make_set.py" >&2; exit 1; }
if [ ! -x "$BIN" ]; then
  export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
  (cd "$ROOT/crates/meeting-e2e" && cargo build --release --example asr_bench)
fi

meeting_busy() {
  [ -f "$INDEX" ] && python3 -I -c '
import json, sys
d = json.load(open(sys.argv[1]))
busy = [m for m in d if (m.get("status") or {}).get("kind") in ("recording", "processing")]
sys.exit(0 if busy else 1)' "$INDEX"
}

# One build-slot turn per model (all its conditions), so other heavy jobs
# don't interleave and the model loads once per condition only.
if [ "${1:-}" = "--inner" ]; then
  shift; model="$1"; out="$2"
  for c in $CONDS; do
    [ -s "$out/$c.jsonl" ] && grep -q '"summary"' "$out/$c.jsonl" && continue
    if meeting_busy; then echo "meeting started: stopping, rerun to continue" >&2; exit 3; fi
    echo "== $(basename "$out") / $c"
    ASR_BENCH_VOCAB="${ASR_BENCH_VOCAB:-}" "$BIN" "$model" "$DATA/manifest-$c.jsonl" "$out/$c.jsonl.part" 2> "$out/$c.log" \
      && mv "$out/$c.jsonl.part" "$out/$c.jsonl" || echo "failed: $out/$c.log" >&2
  done
  exit 0
fi

for m in "$@"; do
  model="$m"; [ -f "$model" ] || model="$EVALS/models/asr/$m"
  [ -f "$model" ] || { echo "missing model: $m" >&2; exit 1; }
  name="$(basename "$model" .gguf)$TAG"
  out="$EVALS/runs/asr-bench/$name"; mkdir -p "$out"
  while meeting_busy; do echo "meeting busy, waiting"; sleep 60; done
  "$HOME/.local/bin/build-slot" run --priority normal --name "asr-bench $name" -- \
    env CONDS="$CONDS" "$0" --inner "$model" "$out"
done
