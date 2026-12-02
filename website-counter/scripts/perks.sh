#!/usr/bin/env bash
# The supporter perks people entered on sokki.org/sponsor/ (src/supporter.js):
# GitHub names for the supporters' repo and names for the credits, one JSON
# line each. Uses wrangler's login.
set -euo pipefail
cd "$(dirname "$0")/.."
NS=$(grep -A2 'binding = "SALTS"' wrangler.toml | sed -n 's/^id = "\(.*\)"/\1/p')
for key in $(npx wrangler kv key list --namespace-id "$NS" --prefix perk: --remote |
  python3 -c 'import json,sys; [print(k["name"]) for k in json.load(sys.stdin)]'); do
  echo "$key $(npx wrangler kv key get "$key" --namespace-id "$NS" --remote)"
done
