#!/bin/bash
# cli.sh MEETINGS.tsv RUNS KIND MODEL PROMPT : summaries through the person's Claude Code or Codex (Sokki's CLI
# providers), 3 at a time. KIND claude|codex; PROMPT today|p2. Outputs (private): $R/out/<id>.<kind>-<model>-<prompt>.<run>.json
set -u
B=$(cd "$(dirname "$0")" && pwd); R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/summary-quality"; mkdir -p "$R/out"
SET="$HOME/Library/Application Support/org.sokki.app/settings_store.json"
BIN="$R/../r16-summaries/sumbench-target/debug/sumbench"
TSV=$1; RUNS=$2; KIND=$3; MODEL=$4; P=$5
pf=(); [ "$P" != today ] && pf=(env PROMPT_FILE="$B/prompt-$P.txt")
var="$KIND-${MODEL:-default}${TAG:-}-$P"
for run in $(seq "${RUN_FROM:-1}" "$RUNS"); do while IFS=$'\t' read -r id note _; do
  out="$R/out/$id.$var.$run.json"; [ -s "$out" ] && continue
  ( line=$(${pf[@]+"${pf[@]}"} timeout 900 "$BIN" "$note" "cli:$KIND:$MODEL" "$out" "$SET" 2>>"$R/logs/cli.err") \
      && echo "{\"id\":\"$id\",\"variant\":\"$var\",\"run\":$run,\"stats\":$line}" >> "$R/stats.jsonl" \
      || echo "FAIL $id $var $run" >> "$R/logs/cli.err" ) &
  while [ "$(jobs -rp | wc -l)" -ge 3 ]; do sleep 1; done
done < "$TSV"; done
wait
