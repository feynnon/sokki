#!/bin/bash
# ablate.sh MEETINGS.tsv N : Sokki's llama-server with Gemma, then ablate.py per meeting (needs run.sh's captures).
# Heavy: start through build-slot.
set -u
B=$(cd "$(dirname "$0")" && pwd); R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/summary-quality"
SRV=/Applications/Sokki.app/Contents/Resources/resources/llm/llama-server
LLM="$HOME/Library/Application Support/org.sokki.app/meeting-models/llm"
MF="$B/../summary-citations/meetfree.sh"; PORT=18151; export PORT
"$MF" 3600 || { echo "meeting busy"; exit 3; }
"$SRV" --model "$LLM/gemma-4-E4B-it-Q4_K_M.gguf" --host 127.0.0.1 --port $PORT --ctx-size 16384 --parallel 1 --jinja --reasoning off \
  --temp 1.0 --top-p 0.95 --top-k 64 --min-p 0 --repeat-penalty 1.0 --cache-ram 0 --no-ui \
  --spec-type draft-mtp --model-draft "$LLM/mtp-gemma-4-E4B-it.gguf" </dev/null >"$R/logs/server-ablate.log" 2>&1 &
SP=$!
trap 'kill $SP $GP 2>/dev/null' EXIT
( while kill -0 $SP 2>/dev/null; do "$MF" >/dev/null || { echo "MEETING STARTED $(date +%T)" >> "$R/logs/guard"; kill -9 $SP; exit; }; r=$(ps -o rss= -p $SP | tr -d ' '); [ -n "$r" ] && [ "$r" -gt 6710886 ] && { echo "OVER 6.4 GB" >> "$R/logs/guard"; kill -9 $SP; }; sleep 5; done ) & GP=$!
for i in $(seq 1 180); do curl -s -m 2 http://127.0.0.1:$PORT/health | grep -q ok && break; sleep 1; done
while IFS=$'\t' read -r id _; do kill -0 $SP 2>/dev/null || exit 4; python3 "$B/ablate.py" "$id" "$2"; done < "$1"
