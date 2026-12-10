#!/bin/bash
# judge_cli.sh JUDGE_DIR [MODEL] : one blind judge (a fresh Claude Code run, no tools) per packet without a verdict,
# PAR at a time (default 2). The packet goes in on stdin; the verdict JSON lands next to it as <packet>.verdict.json.
# Packets and verdicts hold meeting text: they stay in $SOKKI_EVALS/runs/summary-quality/, never in the repo.
set -u
R="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/summary-quality"; J="$R/$1"; MODEL="${2:-opus}"
CLAUDE_BIN="${CLAUDE_BIN:-$HOME/.local/bin/claude}"
for p in "$J"/*.md; do
  v="${p%.md}.verdict.json"; [ -s "$v" ] && continue
  ( "$CLAUDE_BIN" -p --model "$MODEL" --no-session-persistence --tools "" < "$p" > "${p%.md}.raw" 2>>"$J/judge.err"
    python3 -c 'import json,sys; s=open(sys.argv[1]).read(); s=s[s.find("{"):s.rfind("}")+1]; json.dump(json.loads(s), open(sys.argv[2],"w"), ensure_ascii=False, indent=1)' "${p%.md}.raw" "$v" \
      || echo "BAD $p" >> "$J/judge.err"
  ) &
  while [ "$(jobs -rp | wc -l)" -ge "${PAR:-2}" ]; do sleep 2; done
done
wait
