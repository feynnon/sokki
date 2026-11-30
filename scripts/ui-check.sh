#!/usr/bin/env bash
# The check every UI session runs before its handover: has the app drifted
# from the design canvas, and does the code follow docs/design/?
#
#   scripts/ui-check.sh [--no-tests] [--out DIR]
#   scripts/ui-check.sh --accept <canvas-shots out-dir>   # after publishing
#   scripts/ui-check.sh --paths                           # baseline paths
#
# 1. Screenshot diff: runs the headless fake-app tests (made-up data, on
#    PW_PORT, default 1439, never 1420), turns them into board pictures with
#    scripts/canvas_boards.py and compares each board in
#    docs/canvas-boards.json with the canvas's current picture (the local
#    baseline, below): unchanged, CHANGED (pixel share + diff PNG), MISSING
#    (no screenshot), NEW (not on the canvas). CHANGED and NEW boards are the
#    ones to republish (docs/design-canvas.md).
# 2. Design-norm lint: `bun run check:design` (scripts/check-design.ts).
#
# It reports and never blocks (exit 0). Nothing opens on screen.
#
# Baseline: $SOKKI_CANVAS_BASELINE (default ~/.cache/sokki/canvas-baseline),
# laid out like the canvas: project/shots/<Board>.png. After you publish the
# boards that scripts/canvas-shots.sh wrote, `--accept <its out-dir>` makes
# them the new baseline (canvas-shots.sh prints this). To take it from the
# canvas itself: `scripts/ui-check.sh --paths` prints the paths; read them
# with the Artifact tool (action read, url the canvas, paths [...], out_dir
# the baseline).
set -euo pipefail
cd "$(dirname "$0")/.."

baseline=${SOKKI_CANVAS_BASELINE:-$HOME/.cache/sokki/canvas-baseline}
out="${SOKKI_EVALS:-$HOME/sokki-evals}/runs/ui-check/$(date +%Y%m%d-%H%M%S)"
run_tests=1
while [ $# -gt 0 ]; do
  case $1 in
    --no-tests) run_tests=0 ;;
    --accept)
      src=${2:?usage: scripts/ui-check.sh --accept <canvas-shots out-dir>}
      mkdir -p "$baseline/project/shots"
      cp "$src"/project/shots/*.png "$baseline/project/shots/"
      echo "baseline: $(ls "$src"/project/shots/*.png | wc -l | tr -d ' ') pictures from $src → $baseline"
      exit 0 ;;
    --out) out=$2; shift ;;
    --paths)
      python3 - <<'PY'
import json
m = json.load(open("docs/canvas-boards.json"))["boards"]
paths = []
for b, s in m.items():
    st = b.removesuffix(".dc.html")
    n = len(s["shots"])
    paths += [f"project/shots/{st}.png"] if n == 1 else [f"project/shots/{st}-{i + 1}.png" for i in range(n)]
print(json.dumps(paths))
PY
      exit 0 ;;
    *) echo "usage: scripts/ui-check.sh [--no-tests] [--out DIR] | --accept DIR | --paths" >&2; exit 2 ;;
  esac
  shift
done

port=${PW_PORT:-1439}
if [ "$port" = 1420 ]; then
  echo "PW_PORT 1420 is the app's port; pick another" >&2
  exit 2
fi
mkdir -p "$out"

if [ "$run_tests" = 1 ]; then
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; then
    echo "port $port is in use; set PW_PORT to a free port" >&2
    exit 2
  fi
  bun install --frozen-lockfile >/dev/null
  echo "== screenshots (headless, port $port)"
  PW_PORT=$port bunx playwright test --reporter=dot --workers=2 >"$out/playwright.log" 2>&1 \
    || echo "some tests failed (see $out/playwright.log); their boards show as MISSING"
  tail -3 "$out/playwright.log"
fi

python3 scripts/canvas_boards.py --results test-results --out "$out/boards" >"$out/boards.log" || true
grep -E "boards written|MISSING" "$out/boards.log" || true

echo
echo "== screenshot diff against the canvas ($baseline)"
if [ ! -d "$baseline/project/shots" ]; then
  echo "no baseline yet: fill it from the canvas (see the head of this script)"
else
  bun scripts/ui-diff.ts --map docs/canvas-boards.json \
    --current "$out/boards/project/shots" --baseline "$baseline/project/shots" --out "$out" \
    | tee "$out/ui-diff.txt"
fi

echo
echo "== design norms (docs/design/)"
bun scripts/check-design.ts | tee "$out/check-design.txt"

echo
echo "Report: $out"
exit 0
