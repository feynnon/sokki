// Collects the licenses of everything built into the iPhone app and its
// keyboard, for the page "Licenses" (src/LicensesView.tsx):
//   bun mobile/scripts/licenses.ts <Rust target>
// Writes public/licenses.json. ios/scripts/build-rust.sh runs it in every
// build, so the page always fits what is really inside.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import type { Licenses } from "../src/LicensesView";

const MOBILE = resolve(import.meta.dir, "..");
const REPO = dirname(MOBILE);
const target = process.argv[2];
if (!target) throw new Error("usage: licenses.ts <Rust target>");

const read = (path: string) =>
  readFileSync(path, "utf8").replace(/\r\n/g, "\n").trimEnd();
const GPL = read(join(MOBILE, "LICENSE"));
const APACHE = read(join(REPO, "crates/sokki-cpal/LICENSE"));

/** License text → what it covers. */
const texts = new Map<string, Set<string>>();
const cover = (text: string, name: string) =>
  texts.set(text, (texts.get(text) ?? new Set()).add(name));
/** Packages that name a license but bring no text of it. */
const unlicensed = [
  "Rust standard library: MIT OR Apache-2.0, by The Rust Project Developers, https://github.com/rust-lang/rust",
];

const LICENSE_FILE = /^(licen[cs]e|copying|copyright|unlicense|notice)/i;
/** The license files in a folder. Of "MIT OR Apache-2.0" MIT is enough. */
function filesIn(dir: string, spdx: string) {
  const all = readdirSync(dir, { withFileTypes: true })
    .filter((f) => f.isFile() && LICENSE_FILE.test(f.name))
    .map((f) => f.name);
  const choice = !/\bAND\b/.test(spdx) && /\bOR\b|\//.test(spdx);
  const mit = all.filter((f) => /mit/i.test(f));
  const picked =
    choice && mit.length
      ? all.filter((f) => mit.includes(f) || /^(notice|copyright)/i.test(f))
      : all;
  return picked.map((f) => join(dir, f));
}

interface Package {
  id: string;
  name: string;
  version: string;
  license: string | null;
  license_file: string | null;
  authors: string[];
  repository: string | null;
  source: string | null;
  manifest_path: string;
  targets: { kind: string[] }[];
}

function crates(dir: string, features: string[]) {
  const run = Bun.spawnSync(
    [
      ...["cargo", "metadata", "--format-version", "1", "--locked"],
      ...["--filter-platform", target, ...features],
    ],
    { cwd: dir, stderr: "inherit" },
  );
  if (!run.success) throw new Error(`cargo metadata failed in ${dir}`);
  const meta = JSON.parse(run.stdout.toString()) as {
    packages: Package[];
    resolve: {
      root: string;
      nodes: {
        id: string;
        deps: { pkg: string; dep_kinds: { kind: string | null }[] }[];
      }[];
    };
  };
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const seen = new Set<string>();
  const todo = [meta.resolve.root];
  for (let id = todo.pop(); id; id = todo.pop()) {
    const p = packages.get(id)!;
    // A macro runs while building; nothing of it is in the app.
    if (seen.has(id) || p.targets.some((t) => t.kind.includes("proc-macro")))
      continue;
    seen.add(id);
    for (const d of nodes.get(id)!.deps)
      if (d.dep_kinds.some((k) => k.kind === null)) todo.push(d.pkg);
  }
  for (const id of seen) crate(packages.get(id)!);
}

function crate(p: Package) {
  const name = `${p.name} ${p.version}`;
  const dir = dirname(p.manifest_path);
  const spdx = p.license ?? "";
  let files = filesIn(dir, spdx);
  if (p.license_file) files.push(resolve(dir, p.license_file));
  if (!files.length && !p.source) {
    // Sokki's own: GPL-3.0 where it says so, else the repository's license.
    if (/GPL/.test(spdx) || dir.startsWith(MOBILE)) return cover(GPL, p.name);
    files = [join(REPO, "LICENSE")];
  }
  if (files.length) {
    for (const f of new Set(files)) cover(read(f), p.source ? name : p.name);
    return;
  }
  // The package names its license without the text.
  const by = p.authors.map((a) => a.replace(/\s*<.*>/, "")).join(", ");
  const where = p.repository ? `, ${p.repository}` : "";
  unlicensed.push(`${name}: ${spdx || "?"}${by && `, by ${by}`}${where}`);
}

function npm() {
  const seen = new Set<string>();
  const visit = (name: string) => {
    if (seen.has(name)) return;
    seen.add(name);
    const dir = join(MOBILE, "node_modules", name);
    const p = JSON.parse(read(join(dir, "package.json"))) as {
      version: string;
      license?: string;
      dependencies?: Record<string, string>;
    };
    const files = filesIn(dir, p.license ?? "");
    for (const f of files) cover(read(f), `${name} ${p.version}`);
    if (!files.length) unlicensed.push(`${name} ${p.version}: ${p.license}`);
    Object.keys(p.dependencies ?? {}).forEach(visit);
  };
  const root = JSON.parse(read(join(MOBILE, "package.json"))) as {
    dependencies: Record<string, string>;
  };
  Object.keys(root.dependencies).forEach(visit);
}

crates(join(MOBILE, "src-tauri"), ["--features", "tauri/custom-protocol"]);
crates(join(MOBILE, "ios/keyboard-core"), []);
npm();
cover(APACHE, "FluidAudio");
texts.delete(GPL); // shown first, as Sokki's own

const out: Licenses = {
  sokki: GPL,
  thirdParty: read(join(MOBILE, "ios/THIRD_PARTY.md")),
  libraries: [...texts]
    .map(([text, names]) => ({ names: [...names].sort(), text }))
    .sort((a, b) => a.names[0].localeCompare(b.names[0])),
  withoutText: [...new Set(unlicensed)].sort(),
};
const file = join(MOBILE, "public/licenses.json");
writeFileSync(file, JSON.stringify(out));
console.log(
  `licenses.json: ${out.libraries.length} texts, ${out.withoutText.length} packages without one`,
);
