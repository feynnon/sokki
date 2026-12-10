#!/bin/bash
# run.sh MEETINGS.tsv DRAFTS : Gemma 4 E4B in Sokki's llama-server with Sokki's flags. Per meeting and prompt
# (today's DEFAULT_PROMPT, prompt-p2.txt): one summary through meeting-core (sumbench, captured through the proxy),
# then drafts.py replays the captured request for more drafts and the "late" variant.
# A heavy job: start it through ~/.local/bin/build-slot. Stops itself when a meeting starts recording.
# Env: CTX (server and summarizer context, default 16384), PROMPTS (default "today p2"), NODRAFTS=1, RUN (number of the summary through meeting-core, default 1),
# MODEL_FILE + MODEL_TAG (another GGUF; the tag goes into the variant name).
set -u
B=$(cd "$(dirname "$0")" && pwd); R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/summary-quality"; mkdir -p "$R/capture" "$R/out" "$R/logs"
SRV=/Applications/Sokki.app/Contents/Resources/resources/llm/llama-server
LLM="$HOME/Library/Application Support/org.sokki.app/meeting-models/llm"
SET="$HOME/Library/Application Support/org.sokki.app/settings_store.json"
MF="$B/../summary-citations/meetfree.sh"
CTX=${CTX:-16384}; export CTX
PORT=18151; PX=18152; export PORT
"$MF" 3600 || { echo "meeting busy"; exit 3; }
"$SRV" --model "${MODEL_FILE:-$LLM/gemma-4-E4B-it-Q4_K_M.gguf}" --host 127.0.0.1 --port $PORT --ctx-size $CTX --parallel 1 --jinja --reasoning off \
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
BIN="$R/../r16-summaries/sumbench-target/debug/sumbench"
while IFS=$'\t' read -r id note _; do
  for p in ${PROMPTS:-today p2}; do
    tag=$p${MODEL_TAG:-}; [ "$CTX" != 16384 ] && tag="$tag-ctx$CTX"
    out="$R/out/$id.g-$tag.${RUN:-1}.json"; [ -s "$out" ] && continue
    kill -0 $SP 2>/dev/null || exit 4
    echo "$id.$tag" > "$R/capture/.name"
    pf=(); [ "$p" != today ] && pf=(env PROMPT_FILE="$B/prompt-$p.txt")
    line=$(${pf[@]+"${pf[@]}"} "$BIN" "$note" "http://127.0.0.1:$PX/v1" "$out" "$SET") \
      && echo "{\"id\":\"$id\",\"variant\":\"g-$tag\",\"run\":${RUN:-1},\"stats\":$line}" >> "$R/stats.jsonl" \
      || echo "FAIL $id $tag"
    echo "$id g-$tag ${RUN:-1} $line"
  done
  [ -n "${NODRAFTS:-}" ] || python3 "$B/drafts.py" "$id" "${2:-3}" || exit 5
done < "$1"
echo "peak_rss_kb $(cat "$R/logs/peak_rss_kb")"
