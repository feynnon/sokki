#!/usr/bin/env bash
# Deploy the Worker, then set the routes again: `wrangler deploy` rewrites the
# sokki.org/* route with "fail open" off (checked 30.11.2026), so a deploy on
# its own would let the site go down past the free plan's daily limit.
set -euo pipefail
cd "$(dirname "$0")/.."
node --test test/*.test.mjs
npx wrangler deploy
./scripts/routes.sh
