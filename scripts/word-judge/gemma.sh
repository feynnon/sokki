#!/bin/bash
# The word judge on the built-in Gemma 4 E4B, as Sokki runs it (llama-server from the
# installed app, the model's own sampling, reasoning off, draft model). Heavy job (~5 GB):
#   ~/.local/bin/build-slot submit --name "word judge: gemma" -- scripts/word-judge/gemma.sh [JUDGE [LIMIT [OFFSET]]]
# JUDGE: gemma (default) or gemma:hints; REASONING=on turns the model's thinking on.
# Waits while a meeting records or is processed.
set -euo pipefail
cd "$(dirname "$0")"
DATA="$HOME/Library/Application Support/org.sokki.app"
BIN="${LLAMA_SERVER:-/Applications/Sokki.app/Contents/Resources/resources/llm/llama-server}"
M="$DATA/meeting-models/llm"

busy() {
  python3 - "$DATA/meetings/index.json" <<'PY'
import json, sys
try:
    d = json.load(open(sys.argv[1]))
except Exception:
    sys.exit(1)
items = d if isinstance(d, list) else d.get("meetings", d)
items = items if isinstance(items, list) else list(items.values())
sys.exit(0 if any((m.get("status") or {}).get("kind") in ("recording", "processing") for m in items) else 1)
PY
}
while busy; do echo "A meeting records or is processed; waiting…"; sleep 30; done

export GEMMA_KEY="$(openssl rand -hex 16)"
PORT=8765
export GEMMA_URL="http://127.0.0.1:$PORT/v1/chat/completions"
"$BIN" --model "$M/gemma-4-E4B-it-Q4_K_M.gguf" --host 127.0.0.1 --port $PORT --api-key "$GEMMA_KEY" \
  --ctx-size 8192 --parallel 1 --jinja --reasoning "${REASONING:-off}" --temp 1.0 --top-p 0.95 --top-k 64 \
  --cache-ram 0 --no-ui --spec-type draft-mtp --model-draft "$M/mtp-gemma-4-E4B-it.gguf" \
  >/dev/null 2>"${TMPDIR:-/tmp}/word-judge-llama.log" &
SERVER=$!
trap 'kill $SERVER 2>/dev/null; wait $SERVER 2>/dev/null || true' EXIT
for _ in $(seq 1 120); do
  curl -sf -H "Authorization: Bearer $GEMMA_KEY" "http://127.0.0.1:$PORT/health" >/dev/null && break
  sleep 1
done
echo "llama-server up (pid $SERVER)"
python3 judge.py "${1:-gemma}" ${2:-} ${3:-}
ps -o rss= -p $SERVER | awk '{printf "llama-server RSS at the end: %.1f GB\n", $1/1048576}'
