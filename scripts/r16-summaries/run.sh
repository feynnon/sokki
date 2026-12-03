#!/bin/bash
# run.sh MEETINGS.tsv RUNS VARIANTS : Sokki's llama-server with Sokki's exact flags (as the app starts the
# built-in Gemma), capture today's request per meeting through meeting-core, then bench.py.
# A heavy job: start it through ~/.local/bin/build-slot. Stops itself when a meeting starts recording.
set -u
B=$(cd "$(dirname "$0")" && pwd); R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/r16-summaries"; mkdir -p "$R/capture" "$R/out" "$R/logs"
SRV=/Applications/Sokki.app/Contents/Resources/resources/llm/llama-server
LLM="$HOME/Library/Application Support/org.sokki.app/meeting-models/llm"
SET="$HOME/Library/Application Support/org.sokki.app/settings_store.json"
MF="$B/../summary-citations/meetfree.sh"
PORT=18141; PX=18142; export PORT
"$MF" 3600 || { echo "meeting busy"; exit 3; }
"$SRV" --model "$LLM/gemma-4-E4B-it-Q4_K_M.gguf" --host 127.0.0.1 --port $PORT --ctx-size 16384 --parallel 1 --jinja --reasoning off \
  --temp 1.0 --top-p 0.95 --top-k 64 --min-p 0 --repeat-penalty 1.0 --cache-ram 0 --no-ui \
  --spec-type draft-mtp --model-draft "$LLM/mtp-gemma-4-E4B-it.gguf" </dev/null >"$R/logs/server.log" 2>&1 &
SP=$!
python3 "$B/../summary-citations/proxy.py" http://127.0.0.1:$PORT $PX "$R/capture" & PP=$!
trap 'kill $SP $PP $MP $GP 2>/dev/null' EXIT
( pk=0; while kill -0 $SP 2>/dev/null; do r=$(ps -o rss= -p $SP | tr -d ' '); [ -n "$r" ] && [ "$r" -gt "$pk" ] && pk=$r && echo $pk > "$R/logs/peak_rss_kb"; [ -n "$r" ] && [ "$r" -gt 6710886 ] && { echo "OVER 6.4 GB" >> "$R/logs/guard"; kill -9 $SP; }; sleep 1; done ) & MP=$!
( while kill -0 $SP 2>/dev/null; do "$MF" >/dev/null || { echo "MEETING STARTED $(date +%T)" >> "$R/logs/guard"; kill -9 $SP; exit; }; sleep 5; done ) & GP=$!
t0=$(date +%s)
for i in $(seq 1 180); do curl -s -m 2 http://127.0.0.1:$PORT/health | grep -q ok && break; sleep 1; done
echo "load_s $(( $(date +%s) - t0 ))"
BIN="$R/sumbench-target/debug/sumbench"
while IFS=$'\t' read -r id note _; do
  if [ ! -s "$R/capture/$id.json" ]; then
    echo "$id" > "$R/capture/.name"
    line=$("$BIN" "$note" "http://127.0.0.1:$PX/v1" "$R/capture/$id.sum.json" "$SET") || echo "capture failed $id"
    echo "{\"id\":\"$id\",\"variant\":\"capture\",\"run\":0,\"stats\":$line}" >> "$R/stats.jsonl"
  fi
  # A meeting read in parts: today's pipeline end to end, through sumbench.
  if ! python3 -c "import json,sys;sys.exit(0 if json.load(open('$R/capture/$id.json'))['request']['messages'][1]['content'].startswith('Transcript:') else 1)"; then
    for run in $(seq 1 "$2"); do
      out="$R/out/$id.A.$run.json"; [ -s "$out" ] && continue
      line=$("$BIN" "$note" "http://127.0.0.1:$PORT/v1" "$out" "$SET") && echo "{\"id\":\"$id\",\"variant\":\"A\",\"run\":$run,\"stats\":$line}" >> "$R/stats.jsonl"
    done
  fi
done < "$1"
if [ -n "${NEWVAR:-}" ]; then
  # Today's code end to end (sumbench on this checkout's meeting-core), as variant $NEWVAR.
  for run in $(seq "${RUN_FROM:-1}" "$2"); do while IFS=$'\t' read -r id note _; do
    out="$R/out/$id.$NEWVAR.$run.json"; [ -s "$out" ] && continue
    line=$("$BIN" "$note" "http://127.0.0.1:$PORT/v1" "$out" "$SET") && echo "{\"id\":\"$id\",\"variant\":\"$NEWVAR\",\"run\":$run,\"stats\":$line}" >> "$R/stats.jsonl"
    echo "$id $NEWVAR $run $line"
  done < "$1"; done
else
  python3 "$B/bench.py" "$1" "$2" "$3"
fi
echo "peak_rss_kb $(cat "$R/logs/peak_rss_kb")"
