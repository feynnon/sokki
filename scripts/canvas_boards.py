#!/usr/bin/env python3
"""Turns Playwright screenshots into boards for the design canvas "Sokki app".

The page "Sokki heute" shows the app as it ships. Instead of drawing it,
take the pictures from the fake-app tests (`bunx playwright test`) and let
this script write one board per entry in docs/canvas-boards.json:

    scripts/canvas-shots.sh            # runs the tests, then this script

or by hand:

    python3 scripts/canvas_boards.py --results test-results \
        --canvas <copy of project/canvas.json> --out <dir> \
        --stand "Stand 30.11.2026: Sokki 0.2.64 (meetings 6e9ebbb7)"

It writes <out>/project/<Board>.dc.html and <out>/project/shots/*.png,
updates the canvas index in place (board size, caption, the "about" note's
first line) and prints what still needs an eye: boards that no test
photographs, missing pictures, and boards that now overlap. Publish <out>
to the canvas with the Artifact tool (see docs/design-canvas.md).
"""

import argparse
import html
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

FONT = "-apple-system,BlinkMacSystemFont,'SF Pro Text',system-ui,sans-serif"
ROUNDED = "ui-rounded,'SF Pro Rounded',-apple-system,system-ui,sans-serif"


def png_size(path: Path) -> tuple[int, int]:
    with open(path, "rb") as f:
        head = f.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"not a PNG: {path}")
    return struct.unpack(">II", head[16:24])


def page(title: str, w: int, h: int, body: str) -> str:
    return f"""<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<title>{html.escape(title)}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<style>
body{{margin:0}}
</style>
</helmet>
{body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":{w},"height":{h}}}}}'>
class Component extends DCLogic {{
  renderVals() {{ return {{}}; }}
}}
</script>
</body>
</html>
"""


def single(title: str, src: str, w: int, h: int) -> tuple[str, int, int]:
    alt = html.escape(f"{title}, Bildschirmfoto aus Sokki mit erfundenen Beispieldaten")
    body = (
        f'<div style="width:{w}px;height:{h}px;overflow:hidden;border-radius:12px;background:#17181b">\n'
        f'<img src="{src}" alt="{alt}" style="display:block;width:{w}px;height:{h}px">\n</div>'
    )
    return page(title, w, h, body), w, h


def multi(title: str, intro: str, items: list[tuple[str, int, int]], scale: float):
    """Pictures in rows, wrapped at a fixed width; returns (html, w, h)."""
    pad_x, pad_y, gap_x, gap_y = 48, 40, 32, 24
    sizes = [(round(w * scale), round(h * scale)) for _, w, h in items]
    inner = max(1024, max(w for w, _ in sizes))
    rows, row, used = [], [], 0
    for s in sizes:
        if row and used + gap_x + s[0] > inner:
            rows.append(row)
            row, used = [], 0
        used += (gap_x if row else 0) + s[0]
        row.append(s)
    rows.append(row)
    head = 24 + 6 + 21 * (1 + len(intro) // 110)
    h = pad_y * 2 + head + 22 + sum(max(r_h for _, r_h in r) for r in rows) + gap_y * (len(rows) - 1)
    w = inner + pad_x * 2
    cells = "".join(
        f'<img src="{src}" alt="{html.escape(title)}" style="display:block;width:{sw}px;height:{sh}px;border-radius:10px">'
        for (src, _, _), (sw, sh) in zip(items, sizes)
    )
    body = (
        f'<div style="width:{w}px;height:{h}px;box-sizing:border-box;padding:{pad_y}px {pad_x}px;background:#17181b;'
        f'color:#ecedef;font-family:{FONT};display:flex;flex-direction:column;gap:22px;border-radius:12px;overflow:hidden">'
        f'<div style="display:flex;flex-direction:column;gap:6px">'
        f'<h2 style="margin:0;font-family:{ROUNDED};font-size:24px;line-height:24px;font-weight:650;letter-spacing:-.015em">{html.escape(title)}</h2>'
        f'<p style="margin:0;color:#8f949c;font-size:14px;line-height:21px">{html.escape(intro)}</p></div>'
        f'<div style="display:flex;flex-wrap:wrap;gap:{gap_y}px {gap_x}px;align-items:flex-start">{cells}</div></div>'
    )
    return page(title, w, h, body), w, h


def overlaps(boards: dict, page_id) -> list[tuple[str, str]]:
    on = [(k, b) for k, b in boards.items() if b.get("page") == page_id]
    hits = []
    for i, (a, ba) in enumerate(on):
        for c, bc in on[i + 1 :]:
            if (
                ba["x"] < bc["x"] + bc["w"]
                and bc["x"] < ba["x"] + ba["w"]
                and ba["y"] < bc["y"] + bc["h"]
                and bc["y"] < ba["y"] + ba["h"]
            ):
                hits.append((a, c))
    return hits


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--results", type=Path, default=repo / "test-results")
    ap.add_argument("--map", type=Path, default=repo / "docs/canvas-boards.json")
    ap.add_argument("--canvas", type=Path, help="local copy of project/canvas.json, updated in place")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--stand", help="new first line of the 'about' note, e.g. the version shown")
    a = ap.parse_args()

    mapping = json.loads(a.map.read_text())["boards"]
    proj = a.out / "project"
    (proj / "shots").mkdir(parents=True, exist_ok=True)
    made, missing = {}, []
    for board, spec in mapping.items():
        stem = board.removesuffix(".dc.html")
        items = []
        for i, rel in enumerate(spec["shots"]):
            src = a.results / rel
            if not src.exists():
                missing.append(f"{board}: {rel}")
                continue
            name = f"{stem}.png" if len(spec["shots"]) == 1 else f"{stem}-{i + 1}.png"
            dst = proj / "shots" / name
            shutil.copyfile(src, dst)
            if "crop" in spec:
                # [x, y, w, h]: macOS sips, so no image library is needed.
                x, y, cw, ch = spec["crop"]
                # sips reads an offset of 0 0 as "centre"; start one pixel in.
                if x == 0 and y == 0:
                    x = 1
                subprocess.run(
                    ["sips", "-c", str(ch), str(cw), "--cropOffset", str(y), str(x), str(dst)],
                    check=True,
                    capture_output=True,
                )
            w, h = png_size(dst)
            items.append((f"./shots/{name}", w, h))
        if len(items) != len(spec["shots"]):
            continue
        if len(items) == 1 and "intro" not in spec:
            text, w, h = single(spec["title"], *items[0])
        else:
            text, w, h = multi(spec["title"], spec.get("intro", ""), items, spec.get("scale", 1.0))
        (proj / board).write_text(text)
        made[board] = (w, h, spec.get("caption"))

    print(f"{len(made)} boards written to {proj}")
    for m in missing:
        print(f"MISSING picture  {m}")

    if a.canvas:
        c = json.loads(a.canvas.read_text())
        boards = c["boards"]
        for board, (w, h, caption) in made.items():
            if board not in boards:
                print(f"NOT ON CANVAS    {board} (add it to the index by hand)")
                continue
            boards[board]["w"], boards[board]["h"] = w, h
            if caption:
                boards[board]["title"] = caption
        if a.stand and "about" in c.get("notes", {}):
            note = c["notes"]["about"]
            rest = note["text"].split("\n", 1)
            note["text"] = a.stand + ("\n" + rest[1] if len(rest) > 1 else "")
        a.canvas.write_text(json.dumps(c, ensure_ascii=False, indent=1))
        for k, b in sorted(boards.items(), key=lambda kv: (kv[1]["y"], kv[1]["x"])):
            if not b.get("page") and k not in mapping:
                print(f"BY HAND, CHECK   {k} | {b.get('title', '')}")
        for x, y in overlaps(boards, None):
            print(f"OVERLAP          {x} and {y}")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
