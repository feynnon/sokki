/**
 * Checks what sokki.org says about Sokki's defaults against the defaults
 * themselves (CONFIG.md, generated from src-tauri/src/settings.rs).
 *
 *   bun scripts/check-website-facts.ts
 *
 * Why: in the week to 2026-12-04 the website needed 13 fixes to match the
 * app again (e.g. "autocorrect is on by default"), found by hand by a daily
 * agent. Robin approved this as a check on 2026-12-04 (proposal 5 in
 * docs/research/engineering-rules-2026-12.md). It runs in
 * scripts/merge-gate.sh.
 *
 * Each claim ties one website sentence to one setting's default. It fails
 * when a default changed (fix the website) or when the sentence is gone
 * (the website was reworded: fix the claim's pattern here).
 * The version the site names is only reported, never a failure: the site
 * catches up after each release by design.
 */
import { readFileSync } from "node:fs";
import { execSync } from "node:child_process";
import { join } from "node:path";

const root = join(import.meta.dir, "..");
const read = (p: string) => readFileSync(join(root, p), "utf8");

type Claim = { key: string; want: string; file: string; says: RegExp };
const FACTS = "website/facts/index.html";
const LLMS = "website/llms-full.txt";
const claims: Claim[] = [
  { key: "autocorrect_enabled", want: "true", file: LLMS, says: /Autocorrect while typing \((macOS|Mac and Windows), on by default\)/ },
  { key: "autocorrect_enabled", want: "true", file: FACTS, says: /Autocorrect\.[\s\S]{0,300}On from the start/ },
  { key: "autocorrect_add_words", want: "true", file: LLMS, says: /Learning words and typos while typing \(on by default\)/ },
  { key: "dictation_cleanup_enabled", want: "true", file: FACTS, says: /cleaned up on your (Mac|computer)/ },
  { key: "dictation_cleanup_cli", want: "false", file: LLMS, says: /Clean up with Claude \([^)]*off by default/ },
  { key: "dictation_cleanup_cli", want: "false", file: FACTS, says: /with Claude through your Claude Code if you turn that on/ },
  { key: "meetings.auto_start_enabled", want: "true", file: LLMS, says: /Auto start:[^\n]*on by default/ },
  { key: "meetings.mail_notes_auto", want: "true", file: LLMS, says: /Notes by mail:[^\n]*On by default/ },
  { key: "meetings.mail_transcript", want: "true", file: LLMS, says: /Notes by mail:[^\n]*the transcript as an attached text file/ },
  { key: "meetings.mail_transcript", want: "true", file: FACTS, says: /mails the note, with the transcript as a file/ },
  { key: "meetings.chat_notice", want: "never", file: LLMS, says: /one-line notice in the meeting chat[^\n]*off by default/ },
  { key: "meetings.keep_video_days", want: "90", file: LLMS, says: /deleted after 90 days by default/ },
  { key: "update_checks_enabled", want: "true", file: LLMS, says: /Update check[^\n]*can be switched off/ },
];

// Defaults from CONFIG.md: | `key` | `type` | `default` | doc |
const defaults = new Map<string, string>();
for (const line of read("CONFIG.md").split("\n")) {
  const m = line.match(/^\| `([^`]+)` \| `[^`]*` \| `([^`]*)` \|/);
  if (m) defaults.set(m[1], m[2].replace(/^"|"$/g, ""));
}

const errors: string[] = [];
const text = new Map<string, string>();
for (const c of claims) {
  if (!text.has(c.file)) text.set(c.file, read(c.file).replace(/<[^>]+>/g, " ").replace(/[ \t]+/g, " "));
  const have = defaults.get(c.key);
  if (have === undefined) {
    errors.push(`${c.key}: not in CONFIG.md any more. Was it renamed? Fix this claim in scripts/check-website-facts.ts.`);
  } else if (have !== c.want) {
    errors.push(`${c.key}: the default is now ${have}, but ${c.file} still says it is ${c.want} (${c.says.source}). Update the website text, then this claim.`);
  } else if (!c.says.test(text.get(c.file)!)) {
    errors.push(`${c.file} no longer says what ${c.key}=${c.want} means (${c.says.source}). If the website was reworded, update the pattern; if it now claims something else, fix the website.`);
  }
}

// The version the site names, against the newest Sokki tag (report only).
let note = "";
try {
  const tag = execSync("git tag -l 'v0.2.*' --sort=-v:refname", { cwd: root }).toString().split("\n")[0].replace(/^v/, "");
  const site = read(FACTS).match(/As of version (\d+\.\d+\.\d+)/)?.[1];
  note = site === tag ? `site at ${site}` : `site says ${site}, newest tag ${tag}; the drift task updates it after a release`;
} catch {}

if (errors.length) {
  console.error(`website facts: ${errors.length} claim(s) don't match the app:\n- ` + errors.join("\n- "));
  process.exit(1);
}
console.log(`website facts: ${claims.length} claims match the defaults; ${note}`);
