/**
 * The contrast rule of `bun run check:design` (docs/design/contrast.md):
 * "Text has at least 4.5:1 contrast to its background, checked
 * automatically" (Robin, 2026-12-01). Works on the theme tokens, in dark and
 * light, so a color change shows up before any screen is drawn:
 *
 * 1. Every text token on every surface it can sit on (the matrix below).
 * 2. Every class string in src/ that sets both a text color and a fill
 *    (`text-white bg-background-ui hover:bg-background-ui-hover`), also on
 *    hover. This is the pair that broke the word pill: `text-white` on
 *    logo-primary, 2.1:1 in dark mode.
 * 3. Every CSS rule in src/ that sets both `color` and an opaque
 *    `background` (a see-through one depends on what's behind it).
 *
 * Errors, not warnings: a pair below 4.5:1 fails the lint. A pair that is
 * fine on purpose (large text at 3:1, a drawn illustration) carries
 * `contrast-ok: <reason>` on its line or the line above. The browser-side
 * check of what is actually drawn is tests/contrast.spec.ts.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";

type RGBA = [number, number, number, number];
type Theme = "dark" | "light";
export type ContrastHit = {
  file: string;
  line: number;
  theme: Theme;
  ratio: number;
  what: string;
};

export const MIN = 4.5;

const root = join(import.meta.dir, "..");
const read = (rel: string) => readFileSync(join(root, rel), "utf8");

/** Custom properties of a CSS file, by scope: plain `:root`, or a theme. */
function tokens(css: string) {
  const out = {
    root: new Map<string, string>(),
    dark: new Map<string, string>(),
    light: new Map<string, string>(),
  };
  const noComments = css.replace(/\/\*[\s\S]*?\*\//g, "");
  for (const m of noComments.matchAll(
    /(:root(?:\[data-theme="(dark|light)"\])?)\s*\{([^}]*)\}/g,
  )) {
    const scope = (m[2] as Theme | undefined) ?? "root";
    for (const d of m[3].matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g))
      out[scope].set(d[1], d[2].replace(/\s+/g, " ").trim());
  }
  return out;
}

const THEME_FILES = ["src/styles/theme.css", "src/App.css"];

/** A resolver for one theme: CSS value → RGBA (0..1), or null when it isn't
 * one flat color (a gradient, an image, `inherit`). */
export function palette(theme: Theme, extra: string[] = []) {
  const vars = new Map<string, string>();
  const files = [...THEME_FILES, ...extra];
  for (const f of files)
    for (const [k, v] of tokens(read(f)).root) vars.set(k, v);
  for (const f of files)
    for (const [k, v] of tokens(read(f))[theme]) vars.set(k, v);

  const split = (s: string) => {
    const parts: string[] = [];
    let depth = 0,
      cur = "";
    for (const ch of s) {
      if (ch === "(") depth++;
      if (ch === ")") depth--;
      if (ch === "," && depth === 0) {
        parts.push(cur.trim());
        cur = "";
      } else cur += ch;
    }
    parts.push(cur.trim());
    return parts;
  };

  const color = (v: string, seen = 0): RGBA | null => {
    v = v.trim();
    if (seen > 20) return null;
    const named: Record<string, RGBA> = {
      white: [1, 1, 1, 1],
      black: [0, 0, 0, 1],
      transparent: [0, 0, 0, 0],
    };
    if (named[v]) return named[v];
    let m = v.match(/^var\((--[\w-]+)\s*(?:,\s*(.+))?\)$/);
    if (m) {
      const def = vars.get(m[1]);
      return def !== undefined
        ? color(def, seen + 1)
        : m[2]
          ? color(m[2], seen + 1)
          : null;
    }
    m = v.match(/^#([0-9a-f]{3,8})$/i);
    if (m) {
      let h = m[1];
      if (h.length <= 4) h = [...h].map((c) => c + c).join("");
      const n = (i: number) => parseInt(h.slice(i, i + 2), 16) / 255;
      return [n(0), n(2), n(4), h.length === 8 ? n(6) : 1];
    }
    m = v.match(/^rgba?\(([^)]*)\)$/);
    if (m) {
      const p = m[1]
        .split(/[\s,/]+/)
        .filter(Boolean)
        .map(Number);
      return [p[0] / 255, p[1] / 255, p[2] / 255, p[3] ?? 1];
    }
    m = v.match(/^color-mix\(\s*in srgb\s*,(.*)\)$/s);
    if (m) {
      const [a, b] = split(m[1]);
      const part = (s: string) => {
        const pm = s.match(
          /^(.*?)\s+(\d+(?:\.\d+)?)%$|^(\d+(?:\.\d+)?)%\s+(.*)$/,
        );
        return pm
          ? { c: pm[1] ?? pm[4], p: Number(pm[2] ?? pm[3]) / 100 }
          : { c: s, p: NaN };
      };
      const A = part(a),
        B = part(b);
      let pa = A.p,
        pb = B.p;
      if (isNaN(pa) && isNaN(pb)) pa = pb = 0.5;
      else if (isNaN(pa)) pa = 1 - pb;
      else if (isNaN(pb)) pb = 1 - pa;
      const ca = color(A.c, seen + 1),
        cb = color(B.c, seen + 1);
      if (!ca || !cb) return null;
      // CSS color-mix: premultiplied alpha.
      const alpha = ca[3] * pa + cb[3] * pb;
      if (alpha === 0) return [0, 0, 0, 0];
      const ch = (i: number) =>
        (ca[i] * ca[3] * pa + cb[i] * cb[3] * pb) / alpha;
      return [ch(0), ch(1), ch(2), alpha];
    }
    return null;
  };
  return { color, vars };
}

export const over = (top: RGBA, under: RGBA): RGBA => [
  top[0] * top[3] + under[0] * (1 - top[3]),
  top[1] * top[3] + under[1] * (1 - top[3]),
  top[2] * top[3] + under[2] * (1 - top[3]),
  1,
];
const lum = (c: RGBA) => {
  const [r, g, b] = c
    .slice(0, 3)
    .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
export const ratio = (fg: RGBA, bg: RGBA) => {
  const solid = over(fg, bg);
  const a = lum(solid),
    b = lum(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
};

/** Text tokens: every color Sokki writes text in. */
const TEXT = [
  "--color-text",
  "--color-ink-2",
  "--color-ink-3",
  "--color-accent-ink",
  "--color-error",
  "--color-warning",
  "--color-moss",
  "--vb-rec",
];
/** Where text sits: the page, its cards, the sidebar, the list; the hover
 * and selected fills on each; a status color's own wash. */
const SURFACES = [
  "--color-background",
  "--vb-card",
  "--vb-sidebar",
  "--vb-list",
];
const FILLS = ["--color-wash", "--color-line"];
/** Filled buttons and chips: white text on them. */
const ON_FILL: [string, string][] = [
  ["#ffffff", "--color-background-ui"],
  ["#ffffff", "--color-background-ui-hover"],
  // the Kbd chip on a filled button (Kbd.tsx onFill: bg-black/20)
  ["#ffffff", "color-mix(in srgb, black 20%, var(--color-background-ui))"],
  [
    "#ffffff",
    "color-mix(in srgb, black 20%, var(--color-background-ui-hover))",
  ],
];

function matrix(theme: Theme, out: ContrastHit[]) {
  const { color } = palette(theme);
  const page = color("var(--color-background)")!;
  for (const s of SURFACES) {
    const base = over(color(`var(${s})`)!, page);
    const grounds: [string, RGBA][] = [[s, base]];
    for (const f of FILLS)
      grounds.push([`${f} on ${s}`, over(color(`var(${f})`)!, base)]);
    for (const t of TEXT) {
      const fg = color(`var(${t})`);
      if (!fg) continue;
      for (const [name, bg] of grounds) {
        const r = ratio(fg, bg);
        if (r < MIN)
          out.push({
            file: "src/styles/theme.css",
            line: 0,
            theme,
            ratio: r,
            what: `${t} on ${name}`,
          });
      }
      // a status color on its own wash (error on error-wash …)
      const wash = t.replace(
        /^--color-(error|warning|moss)$/,
        "--color-$1-wash",
      );
      if (wash !== t) {
        const r = ratio(fg, over(color(`var(${wash})`)!, base));
        if (r < MIN)
          out.push({
            file: "src/styles/theme.css",
            line: 0,
            theme,
            ratio: r,
            what: `${t} on ${wash} on ${s}`,
          });
      }
    }
  }
  for (const [t, b] of ON_FILL) {
    const v = (x: string) => (x.startsWith("--") ? `var(${x})` : x);
    const fg = color(v(t));
    const bg = color(v(b));
    if (!fg || !bg) {
      out.push({
        file: "src/styles/theme.css",
        line: 0,
        theme,
        ratio: 0,
        what: `${b}: no such color token`,
      });
      continue;
    }
    const r = ratio(fg, bg);
    if (r < MIN)
      out.push({
        file: "src/styles/theme.css",
        line: 0,
        theme,
        ratio: r,
        what: `${t} on ${b}`,
      });
  }
}

/** Tailwind utilities that are a theme color (App.css @theme inline). */
const TW_COLORS = () => {
  const names = new Set(["white", "black"]);
  for (const m of read("src/App.css").matchAll(
    /--color-([\w-]+):\s*var\(--color-/g,
  ))
    names.add(m[1]);
  return names;
};

const twColor = (name: string): string | null => {
  const [c, a] = name.split("/");
  const base = c === "white" || c === "black" ? c : `var(--color-${c})`;
  return a ? `color-mix(in srgb, ${base} ${Number(a)}%, transparent)` : base;
};

/** 2. Class strings with a text color and a fill. */
function classPairs(files: string[], out: ContrastHit[]) {
  const known = TW_COLORS();
  const pals = { dark: palette("dark"), light: palette("light") };
  for (const rel of files) {
    const lines = read(rel).split("\n");
    lines.forEach((line, i) => {
      if (/contrast-ok:/.test(line) || /contrast-ok:/.test(lines[i - 1] ?? ""))
        return;
      for (const m of line.matchAll(/["'`]([^"'`]*)["'`]/g)) {
        const cls = m[1].split(/\s+/);
        const pick = (prefix: string, variant: string) =>
          cls
            .filter((c) => c.startsWith(`${variant}${prefix}-`))
            .map((c) => c.slice(variant.length + prefix.length + 1))
            .filter((c) => known.has(c.split("/")[0]));
        const text = pick("text", "");
        const bg = pick("bg", "");
        if (!text.length || !bg.length) continue;
        const hoverBg = pick("bg", "hover:");
        const hoverText = pick("text", "hover:");
        for (const theme of ["dark", "light"] as const) {
          const { color } = pals[theme];
          const page = color("var(--color-background)")!;
          const check = (t: string, b: string, state: string) => {
            const fg = color(twColor(t)!);
            const fill = color(twColor(b)!);
            if (!fg || !fill) return;
            const r = ratio(fg, over(fill, page));
            if (r < MIN)
              out.push({
                file: rel,
                line: i + 1,
                theme,
                ratio: r,
                what: `text-${t} on bg-${b}${state}`,
              });
          };
          check(text[0], bg[0], "");
          for (const h of hoverBg)
            check(hoverText[0] ?? text[0], h, " (hover)");
        }
      }
    });
  }
}

/** 3. CSS rules with both a color and a background. */
function cssPairs(files: string[], out: ContrastHit[]) {
  for (const rel of files) {
    const src = read(rel);
    const pals = {
      dark: palette("dark", [rel]),
      light: palette("light", [rel]),
    };
    for (const m of src.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
      const body = m[2];
      if (/contrast-ok:/.test(body) || /contrast-ok:/.test(m[1])) continue;
      const fgV = body.match(/(?:^|[;\s])color:\s*([^;]+);/)?.[1];
      const bgV = body.match(/background(?:-color)?:\s*([^;]+);/)?.[1];
      if (!fgV || !bgV) continue;
      const line = src.slice(0, m.index! + m[1].length).split("\n").length;
      const sel = m[1].trim().split("\n").pop()!.trim();
      if (sel.startsWith(":root") || sel.startsWith("@")) continue;
      for (const theme of ["dark", "light"] as const) {
        const { color } = pals[theme];
        const fg = color(fgV),
          bg = color(bgV);
        // A see-through fill shows whatever is behind the element, which
        // only the browser knows: tests/contrast.spec.ts measures those.
        if (!fg || !bg || bg[3] < 0.95) continue;
        const page = color("var(--color-background)")!;
        const r = ratio(fg, over(bg, page));
        if (r < MIN)
          out.push({
            file: rel,
            line,
            theme,
            ratio: r,
            what: `${sel}: ${fgV} on ${bgV}`,
          });
      }
    }
  }
}

export function contrastErrors(allFiles: string[]): ContrastHit[] {
  const out: ContrastHit[] = [];
  matrix("dark", out);
  matrix("light", out);
  classPairs(
    allFiles.filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f)),
    out,
  );
  cssPairs(
    allFiles.filter((f) => f.endsWith(".css") && !THEME_FILES.includes(f)),
    out,
  );
  return out;
}
