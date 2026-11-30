/**
 * Design-norm lint: the rules in docs/design/ that code can check.
 *
 *   bun run check:design            # counts + first hits per rule
 *   bun run check:design --all      # every hit
 *   bun run check:design --strict   # exit 1 on any hit (not used yet)
 *
 * The rules below are warnings: they report and never fail the build. The
 * counts on meetings HEAD are in docs/research/ui-self-check-2026-12.md; a
 * hit that is allowed on purpose carries `design-ok: <reason>` on its line
 * or the line above.
 *
 * One rule is an error: text contrast below 4.5:1 (docs/design/contrast.md,
 * scripts/design-contrast.ts) exits 1, so `bun run lint` fails on it.
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { contrastErrors, MIN } from "./design-contrast";

const root = join(import.meta.dir, "..");
const all = process.argv.includes("--all");
const strict = process.argv.includes("--strict");

type Hit = { file: string; line: number; text: string };
type Rule = {
  id: string;
  source: string;
  why: string;
  files: (rel: string) => boolean;
  /** Returns the 0-based line numbers that break the rule. */
  check: (lines: string[], rel: string) => number[];
};

const walk = (dir: string): string[] =>
  readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? walk(p) : [p];
  });

/** Code without comments: a line that is only a comment counts as empty. */
const isComment = (l: string) => /^\s*(\/\/|\/\*|\*|\{\/\*)/.test(l);
const code = (l: string) => (isComment(l) ? "" : l.replace(/\/\/.*$/, ""));
const lineHits = (re: RegExp) => (lines: string[]) =>
  lines.flatMap((l, i) => (re.test(code(l)) ? [i] : []));

const tsx = (rel: string) =>
  rel.startsWith("src/") && /\.(tsx?)$/.test(rel) && !/\.test\.tsx?$/.test(rel);

const TAILWIND_HUES =
  "slate|gray|zinc|neutral|stone|red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose";

const rules: Rule[] = [
  {
    id: "kbd-by-hand",
    source: "shortcuts.md rule 3",
    why: "a shortcut is shown with the shared Kbd chip (src/components/ui/Kbd.tsx), not a hand-made <kbd>",
    files: (r) => tsx(r) && r !== "src/components/ui/Kbd.tsx",
    check: lineHits(/<kbd[\s>]/),
  },
  {
    id: "shortcut-glyphs-typed",
    source: "shortcuts.md rule 4",
    why: 'modifier glyphs typed into code ("⌘K") show Mac glyphs on Linux; build them with keycapLabels / useKeyNames',
    files: (r) =>
      tsx(r) &&
      r !== "src/components/ui/Kbd.tsx" &&
      r !== "src/lib/utils/keyboard.ts",
    // A line that branches to the Linux spelling ("Ctrl+Z") is fine.
    check: (lines) =>
      lineHits(/["'`][^"'`]*[⌘⌥⌃⇧][^"'`]*["'`]|>[^<{]*[⌘⌥⌃⇧][^<{]*</)(
        lines,
      ).filter((i) => !/\b(Ctrl|Super|Alt|Shift)\+/.test(lines[i])),
  },
  {
    id: "color-literal",
    source: 'src/styles/theme.css ("every color the app uses comes from here")',
    why: "a hex/rgb() color in a component bypasses the theme tokens (ink-2, line-strong, logo-primary …) and drifts from light/dark",
    files: (r) => tsx(r) && !r.startsWith("src/styles/"),
    check: lineHits(
      /#[0-9a-fA-F]{8}\b|#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b(?![-\w])|\brgba?\(\s*\d/,
    ),
  },
  {
    id: "tailwind-palette",
    source:
      "src/styles/theme.css (calm greys, one blue accent, moss/warning/error)",
    why: "Tailwind's built-in palette (bg-gray-500, text-blue-600 …) instead of a theme token",
    files: tsx,
    check: lineHits(
      new RegExp(
        `\\b(bg|text|border|ring|fill|stroke|from|to|via|outline|divide|decoration|placeholder|shadow|accent|caret)-(${TAILWIND_HUES})-\\d{2,3}\\b`,
      ),
    ),
  },
  {
    id: "hide-timer-by-hand",
    source:
      'disappearing.md ("don\'t write another setTimeout that hides something")',
    why: "a surface that goes away on a timer uses hover_timer.rs / hoverTimer.ts, so the pointer freezes it",
    files: (r) => tsx(r) && !r.endsWith("lib/hoverTimer.ts"),
    check: (lines) =>
      lines.flatMap((l, i) => {
        if (!/\bsetTimeout\s*\(/.test(code(l))) return [];
        const body = lines
          .slice(i, i + 4)
          .map(code)
          .join(" ");
        // A button's own label flipping back ("Copied") is no surface going
        // away (disappearing.md, "Not covered"); nor is a hover-out delay
        // under a second.
        if (/Copied|Saved/.test(body)) return [];
        const ms = body.match(/\},?\s*(\d+)\s*\)|,\s*(\d+)\s*\)\s*;/);
        if (ms && Number(ms[1] ?? ms[2]) < 1000) return [];
        return /\bset\w*(Show|Visible|Open|Shown|Toast|Hint)\w*\(\s*(false|null)\s*\)|\.hide\(\)/.test(
          body,
        )
          ? [i]
          : [];
      }),
  },
];

const files = walk(join(root, "src")).map((p) => relative(root, p));
let total = 0;
const out: string[] = [];
for (const rule of rules) {
  const hits: Hit[] = [];
  for (const rel of files.filter(rule.files)) {
    const lines = readFileSync(join(root, rel), "utf8").split("\n");
    for (const i of rule.check(lines, rel)) {
      const ok =
        /design-ok:/.test(lines[i]) || /design-ok:/.test(lines[i - 1] ?? "");
      if (!ok) hits.push({ file: rel, line: i + 1, text: lines[i].trim() });
    }
  }
  total += hits.length;
  out.push(
    `${hits.length ? "warn" : "ok  "} ${rule.id.padEnd(22)} ${String(hits.length).padStart(4)}  ${rule.source}`,
  );
  if (hits.length) {
    out.push(`       ${rule.why}`);
    for (const h of all ? hits : hits.slice(0, 5))
      out.push(`       ${h.file}:${h.line}  ${h.text.slice(0, 100)}`);
    if (!all && hits.length > 5)
      out.push(`       … ${hits.length - 5} more (--all)`);
  }
}
// Contrast: an error, not a warning (Robin, 2026-12-01).
const low = contrastErrors(files);
out.push(
  `${low.length ? "ERR " : "ok  "} ${"text-contrast".padEnd(22)} ${String(low.length).padStart(4)}  contrast.md (text ≥ ${MIN}:1, dark and light)`,
);
if (low.length) {
  out.push(
    "       text below 4.5:1 on its background; fix the token (src/styles/theme.css), not the component. White goes on background-ui, blue text is accent-ink",
  );
  for (const h of low)
    out.push(
      `       ${h.file}${h.line ? `:${h.line}` : ""}  ${h.theme}  ${h.ratio.toFixed(2)}:1  ${h.what}`,
    );
}

console.log(out.join("\n"));
console.log(
  `\n${total} design-norm warnings in ${rules.length} rules (docs/design/). Warnings only; fix what your change touches.`,
);
if (low.length)
  console.log(
    `${low.length} text-contrast errors: text needs ${MIN}:1 (docs/design/contrast.md).`,
  );
process.exit(low.length || (strict && total) ? 1 : 0);
