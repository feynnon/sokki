/**
 * Compares the boards' fresh screenshots with what the design canvas shows.
 * Part of `scripts/ui-check.sh` (docs/design-canvas.md, "Check before
 * handover"); run that, not this.
 *
 *   bun scripts/ui-diff.ts --map docs/canvas-boards.json \
 *       --current <dir>/project/shots --baseline <dir>/project/shots --out <dir>
 *
 * Per board it prints one line: unchanged, CHANGED (share of pixels that
 * differ, and a diff PNG), MISSING (no fresh screenshot) or NEW (not on the
 * canvas yet). Decoding and comparing run in headless Chromium, so it needs
 * no image library; nothing opens on screen. Exit code is always 0: it
 * reports, it never blocks.
 */
import { chromium } from "@playwright/test";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const arg = (name: string, fallback?: string): string => {
  const i = process.argv.indexOf(`--${name}`);
  if (i >= 0 && process.argv[i + 1]) return process.argv[i + 1];
  if (fallback !== undefined) return fallback;
  throw new Error(`missing --${name}`);
};

const mapPath = arg("map", "docs/canvas-boards.json");
const currentDir = arg("current");
const baselineDir = arg("baseline");
const outDir = arg("out");
// A pixel counts as changed when a channel moves by more than this (0–255):
// keeps antialiasing noise out. A board counts as changed above `minShare`.
const tolerance = Number(arg("tolerance", "24"));
const minShare = Number(arg("min-share", "0.0005"));

/** `volatile`: the board changes on every run (a clock, an animation), so
 * only a change above `volatileShare` counts; the line says why. */
type Spec = { title: string; shots: string[]; volatile?: string };
const volatileShare = Number(arg("volatile-share", "0.05"));
const boards: Record<string, Spec> = JSON.parse(
  readFileSync(mapPath, "utf8"),
).boards;

/** Picture names exactly as scripts/canvas_boards.py writes them. */
const shotNames = (board: string, spec: Spec): string[] => {
  const stem = board.replace(/\.dc\.html$/, "");
  return spec.shots.length === 1
    ? [`${stem}.png`]
    : spec.shots.map((_, i) => `${stem}-${i + 1}.png`);
};

const dataUrl = (p: string) =>
  `data:image/png;base64,${readFileSync(p).toString("base64")}`;

mkdirSync(join(outDir, "diff"), { recursive: true });
const browser = await chromium.launch({ headless: true });
const page = await browser.newPage();
await page.setContent("<!doctype html><title>ui-diff</title>");

type Result = {
  board: string;
  title: string;
  state: "unchanged" | "changed" | "missing" | "new";
  share?: number;
  note?: string;
  diffs: string[];
};
const results: Result[] = [];

for (const [board, spec] of Object.entries(boards)) {
  const names = shotNames(board, spec);
  const res: Result = {
    board,
    title: spec.title,
    state: "unchanged",
    diffs: [],
  };
  const missing = names.filter((n) => !existsSync(join(currentDir, n)));
  if (missing.length) {
    res.state = "missing";
    res.note = `no screenshot: ${missing.join(", ")}`;
    results.push(res);
    continue;
  }
  const noBase = names.filter((n) => !existsSync(join(baselineDir, n)));
  if (noBase.length === names.length) {
    res.state = "new";
    res.note = "not in the baseline (new board, or baseline not filled)";
    results.push(res);
    continue;
  }
  let changed = 0;
  let total = 0;
  const notes: string[] = [];
  for (const n of names) {
    const cur = join(currentDir, n);
    const base = join(baselineDir, n);
    if (!existsSync(base)) {
      notes.push(`${n} new`);
      changed += 1;
      total += 1;
      continue;
    }
    const r = await page.evaluate(
      async ([a, b, tol]) => {
        const load = (src: string) =>
          new Promise<HTMLImageElement>((ok, fail) => {
            const img = new Image();
            img.onload = () => ok(img);
            img.onerror = () => fail(new Error("decode"));
            img.src = src;
          });
        const [ia, ib] = await Promise.all([
          load(a as string),
          load(b as string),
        ]);
        const w = Math.max(ia.width, ib.width);
        const h = Math.max(ia.height, ib.height);
        const px = (img: HTMLImageElement) => {
          const c = document.createElement("canvas");
          c.width = w;
          c.height = h;
          const g = c.getContext("2d")!;
          g.drawImage(img, 0, 0);
          return g.getImageData(0, 0, w, h).data;
        };
        const pa = px(ia);
        const pb = px(ib);
        const out = document.createElement("canvas");
        out.width = w;
        out.height = h;
        const og = out.getContext("2d")!;
        const od = og.createImageData(w, h);
        let diff = 0;
        for (let i = 0; i < pa.length; i += 4) {
          const d = Math.max(
            Math.abs(pa[i] - pb[i]),
            Math.abs(pa[i + 1] - pb[i + 1]),
            Math.abs(pa[i + 2] - pb[i + 2]),
            Math.abs(pa[i + 3] - pb[i + 3]),
          );
          // The new picture, faded to grey; what changed in solid red.
          const grey = (pa[i] * 0.3 + pa[i + 1] * 0.59 + pa[i + 2] * 0.11) | 0;
          if (d > (tol as number)) {
            diff++;
            od.data.set([235, 40, 60, 255], i);
          } else {
            const v = (255 - (255 - grey) * 0.35) | 0;
            od.data.set([v, v, v, 255], i);
          }
        }
        og.putImageData(od, 0, 0);
        return {
          diff,
          total: w * h,
          sizeA: `${ia.width}×${ia.height}`,
          sizeB: `${ib.width}×${ib.height}`,
          png: diff ? out.toDataURL("image/png") : "",
        };
      },
      [dataUrl(cur), dataUrl(base), tolerance] as const,
    );
    const share = r.diff / r.total;
    if (r.sizeA !== r.sizeB) notes.push(`${n} size ${r.sizeB} → ${r.sizeA}`);
    if (share > minShare) {
      const file = join(outDir, "diff", n);
      writeFileSync(file, Buffer.from(r.png.split(",")[1], "base64"));
      res.diffs.push(file);
    }
    changed += r.diff;
    total += r.total;
  }
  res.share = total ? changed / total : 0;
  const limit = spec.volatile ? volatileShare : minShare;
  if (res.share > limit || notes.length) res.state = "changed";
  else if (spec.volatile && res.share > minShare) {
    res.note = `volatile, ${(res.share * 100).toFixed(2)} % moved (${spec.volatile})`;
    res.diffs = [];
  }
  if (notes.length) res.note = notes.join("; ");
  results.push(res);
}
await browser.close();

const pct = (s?: number) => `${((s ?? 0) * 100).toFixed(2)} %`;
const order = { changed: 0, missing: 1, new: 2, unchanged: 3 } as const;
results.sort((a, b) => order[a.state] - order[b.state]);
for (const r of results) {
  const label = {
    changed: "CHANGED  ",
    missing: "MISSING  ",
    new: "NEW      ",
    unchanged: "unchanged",
  }[r.state];
  const extra =
    r.state === "changed"
      ? ` ${pct(r.share).padStart(8)}${r.note ? `  (${r.note})` : ""}${r.diffs.length ? `  ${r.diffs.join(" ")}` : ""}`
      : r.note
        ? `  ${r.note}`
        : "";
  console.log(`${label} ${r.board}${extra}`);
}
const count = (s: Result["state"]) =>
  results.filter((r) => r.state === s).length;
console.log(
  `\n${results.length} boards: ${count("unchanged")} unchanged, ${count("changed")} changed, ${count("missing")} missing, ${count("new")} new`,
);
if (count("changed") + count("new"))
  console.log(
    "Republish the CHANGED and NEW boards to the canvas (docs/design-canvas.md, step 3).",
  );
writeFileSync(join(outDir, "ui-diff.json"), JSON.stringify(results, null, 1));
