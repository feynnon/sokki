#!/usr/bin/env bash
# Photographs every screen of "Sokki heute" from this checkout's fake-app
# tests and writes the canvas boards (docs/design-canvas.md).
#
#   scripts/canvas-shots.sh <out-dir> [canvas.json] ["Stand …" line]
#
# Run it on the commit a release is built from, so the canvas shows what
# ships. Headless Chromium only; nothing opens on screen.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?usage: scripts/canvas-shots.sh <out-dir> [canvas.json] [stand]}
canvas=${2:-}
stand=${3:-}

# Playwright reuses a dev server already on its port, which may be another
# checkout's code. Refuse instead of photographing the wrong app; PW_PORT=1437
# runs on another port.
port=${PW_PORT:-1420}
if lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; then
  echo "port $port is in use (another checkout's dev server?); stop it or set PW_PORT" >&2
  exit 1
fi

bun install --frozen-lockfile >/dev/null
bunx playwright test --reporter=line --workers=2 || echo "some tests failed; boards use the pictures that exist" >&2

args=(--results test-results --out "$out")
[ -n "$canvas" ] && args+=(--canvas "$canvas")
[ -n "$stand" ] && args+=(--stand "$stand")
python3 scripts/canvas_boards.py "${args[@]}" || status=$?
echo "After publishing these boards: scripts/ui-check.sh --accept $out (the baseline ui-check compares with)."
exit ${status:-0}
