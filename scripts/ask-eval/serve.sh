#!/bin/bash
# serve.sh CMD... : Sokki's llama-server with the built-in Gemma 4 E4B and Sokki's exact flags (as
# scripts/summary-citations/run.sh), then runs CMD with PORT set; stops the server after.
# A heavy job: start it through ~/.local/bin/build-slot. Stops at once if a meeting starts or the
# server goes over 6.4 GB.
set -u
B=$(cd "$(dirname "$0")" && pwd); R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/ask-eval"; mkdir -p "$R/logs"
SRV=/Applications/Sokki.app/Contents/Resources/resources/llm/llama-server
LLM="$HOME/Library/Application Support/org.sokki.app/meeting-models/llm"
export PORT=18141
"$B/../summary-citations/meetfree.sh" || { echo "meeting busy"; exit 3; }
"$SRV" --model "$LLM/gemma-4-E4B-it-Q4_K_M.gguf" --host 127.0.0.1 --port $PORT --ctx-size 16384 --parallel 1 --jinja --reasoning off \
  --temp 1.0 --top-p 0.95 --top-k 64 --min-p 0 --repeat-penalty 1.0 --cache-ram 0 --no-ui \
  --spec-type draft-mtp --model-draft "$LLM/mtp-gemma-4-E4B-it.gguf" </dev/null >"$R/logs/server.log" 2>&1 &
SP=$!
trap 'kill $SP $MP $GP 2>/dev/null' EXIT
( pk=0; while kill -0 $SP 2>/dev/null; do r=$(ps -o rss= -p $SP | tr -d ' '); [ -n "$r" ] && [ "$r" -gt "$pk" ] && pk=$r && echo $pk > "$R/logs/peak_rss_kb"; [ -n "$r" ] && [ "$r" -gt 6710886 ] && { echo "OVER 6.4 GB" >> "$R/logs/guard"; kill -9 $SP; }; sleep 1; done ) & MP=$!
( while kill -0 $SP 2>/dev/null; do "$B/../summary-citations/meetfree.sh" >/dev/null || { echo "MEETING STARTED $(date +%T)" >> "$R/logs/guard"; kill -9 $SP; exit; }; sleep 5; done ) & GP=$!
t0=$(date +%s)
for i in $(seq 1 180); do curl -s -m 2 http://127.0.0.1:$PORT/health | grep -q ok && break; sleep 1; done
echo "load_s $(( $(date +%s) - t0 ))"
"$@"
rc=$?
echo "peak_rss_kb $(cat "$R/logs/peak_rss_kb" 2>/dev/null)"
exit $rc
