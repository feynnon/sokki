#!/bin/bash
# cli_runs.sh MEETINGS.tsv RUNS MODEL... : summaries through Claude Code (Sokki's claude_cli path), 3 at a time.
# Outputs (private): $SOKKI_EVALS/runs/r16-summaries/out/<id>.<variant>.<run>.json and stats.jsonl
set -u
R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/r16-summaries"; mkdir -p "$R/out"
SET="$HOME/Library/Application Support/org.sokki.app/settings_store.json"
BIN="$R/sumbench-target/debug/sumbench"
TSV=$1; RUNS=$2; shift 2
jobs_=()
for model in "$@"; do for run in $(seq 1 "$RUNS"); do while IFS=$'\t' read -r id note _; do
  out="$R/out/$id.cli-$model${SUFFIX:-}.$run.json"; [ -s "$out" ] && continue
  ( line=$(timeout 900 "$BIN" "$note" "cli:claude:$model" "$out" "$SET" 2>>"$R/cli.err") \
      && echo "{\"id\":\"$id\",\"variant\":\"cli-$model${SUFFIX:-}\",\"run\":$run,\"stats\":$line}" >> "$R/stats.jsonl" \
      || echo "FAIL $id $model $run" >> "$R/cli.err" ) &
  while [ "$(jobs -rp | wc -l)" -ge 3 ]; do sleep 1; done
done < "$TSV"; done; done
wait
