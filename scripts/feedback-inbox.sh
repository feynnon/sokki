#!/usr/bin/env bash
# Reads what people sent with "Feedback" in the app (counter POST /feedback,
# D1 table `feedback`), newest first. Private: never paste it anywhere public.
#   scripts/feedback-inbox.sh            # the last 7 days, from Cloudflare
#   scripts/feedback-inbox.sh 30         # the last 30 days
#   scripts/feedback-inbox.sh 7 --json   # raw rows, for an agent
#   LOCAL=dir scripts/feedback-inbox.sh  # a local counter (wrangler dev --persist-to dir)
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
days="${1:-7}"
since=$(( $(date +%s) - days * 86400 ))
where=(--remote)
[ -n "${LOCAL:-}" ] && where=(--local --persist-to "$LOCAL")
rows="$(cd "$REPO/counter" && npx --yes wrangler d1 execute verbatim-counter "${where[@]}" --json \
  --command "SELECT ref, kind, received, report FROM feedback WHERE received >= $since ORDER BY received DESC" 2>/dev/null)"
if [ "${2:-}" = "--json" ]; then echo "$rows"; exit 0; fi
python3 - "$rows" <<'PY'
import json, sys, datetime
rows = json.loads(sys.argv[1])[0]["results"]
print(f"{len(rows)} feedback(s)\n")
for r in rows:
    b = json.loads(r["report"])
    t = datetime.datetime.fromtimestamp(r["received"]).strftime("%Y-%m-%d %H:%M")
    sup = b.get("supporter")
    badge = f"  ♥ {sup['tier']} since {sup['since']}" if sup else ""
    print(f"== {r['ref']} · {r['kind']} · {t} · Sokki {b.get('version', '')} · {b.get('ui_language', '')}{badge}")
    print(b["text"])
    rep = b.get("report")
    if rep:
        print(f"\n  Report ({b.get('written_by', '')}): {rep['title']}\n  {rep['summary']}")
        for i, s in enumerate(rep.get("steps") or [], 1):
            print(f"   {i}. {s}")
    for k, lines in b.get("parts", {}).items():
        print(f"\n  [{k}]")
        for l in lines:
            print(f"   {l}")
    print()
PY
