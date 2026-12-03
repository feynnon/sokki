#!/bin/bash
# Weekly autocorrect review data (Robin, 3 Dec 2026: "regelmäßig (wochentakt) draufschauen, ob
# wir unser autocorrect irgendwie ergänzen können"). Adds the week's typing to the typing-truth
# set, has Claude write the truth of the new paragraphs, and runs the analysis and the rule probe.
# Outputs (private): $SOKKI_EVALS/runs/typing-truth/weekly-<date>/. Counts only on stdout.
# The weekly T3 task reads them and proposes rules (docs/research/typing-truth-2026-12.md).
#
#   scripts/typing-truth/weekly.sh <sokki-typos binary>
set -euo pipefail
cd "$(dirname "$0")/../.."
BIN="${1:?usage: weekly.sh <sokki-typos binary (cargo build --release --features cli -p sokki-typos)>}"
EVALS="${SOKKI_EVALS:-$HOME/sokki-evals}"
OUT="$EVALS/runs/typing-truth/weekly-$(date +%F)"
mkdir -p "$OUT"
INDEX="$HOME/Library/Application Support/org.sokki.app/meetings/index.json"
if grep -q '"kind": *"\(recording\|processing\)"' "$INDEX" 2>/dev/null; then
  echo "A meeting records or is processed; try later"; exit 3
fi
python3 scripts/typing-truth/build.py | tee "$OUT/build.txt"
WORKERS=4 python3 scripts/typing-truth/truth.py claude:opus | tail -2 | tee "$OUT/truth.txt"
SINCE=$(date -v-7d +%F)
python3 scripts/typing-truth/analyse.py --since "$SINCE" --model "$BIN" > "$OUT/week.tsv"
python3 scripts/typing-truth/analyse.py --model "$BIN" > "$OUT/all.tsv"
python3 scripts/typing-truth/rules_probe.py "$BIN" > "$OUT/probe.tsv"
cp "$(ls -t "$EVALS"/runs/typing-truth/*-pairs.tsv | head -1)" "$OUT/pairs.tsv"
cp "$(ls -t "$EVALS"/runs/typing-truth/*-probe.tsv | head -1)" "$OUT/probe-examples.tsv"
head -1 "$OUT/week.tsv"
echo "outputs: $OUT"
