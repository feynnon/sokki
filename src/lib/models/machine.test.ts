import assert from "node:assert/strict";
import type { MachineProfile } from "@/bindings";
import { machineClass } from "./machine";
import { picksFor } from "./catalog";

const GB = 1024 ** 3;
const mac = (chip: string, memGb: number): MachineProfile => ({
  os: "macos",
  arch: "aarch64",
  apple_silicon: true,
  chip,
  logical_cores: 8,
  memory_bytes: memGb * GB,
  gpus: [{ name: chip, integrated: true, vram_mb: 0 }],
});
const pc = (
  threads: number,
  memGb: number,
  gpus: MachineProfile["gpus"] = [],
): MachineProfile => ({
  os: "windows",
  arch: "x86_64",
  apple_silicon: false,
  chip: "made-up",
  logical_cores: threads,
  // Windows reports a little less than the size on the box.
  memory_bytes: memGb * GB - 200 * 1024 ** 2,
  gpus,
});
const intelGraphics = [
  { name: "Intel(R) UHD Graphics 630", integrated: true, vram_mb: 0 },
];

// Classes.
assert.equal(machineClass(mac("Apple M1 Pro", 16)), "strong");
assert.equal(machineClass(mac("Apple M1", 16)), "strong");
assert.equal(machineClass(mac("Apple M1", 8)), "standard");
assert.equal(machineClass(mac("Apple M1 Pro", 16), true), "standard");
assert.equal(machineClass(pc(6, 16, intelGraphics)), "standard"); // office i5-8500
assert.equal(machineClass(pc(2, 7)), "light"); // GitHub's Windows runner
assert.equal(machineClass(pc(4, 8, intelGraphics)), "light");
assert.equal(
  machineClass(
    pc(16, 32, [
      { name: "NVIDIA GeForce RTX 3060", integrated: false, vram_mb: 12288 },
    ]),
  ),
  "strong",
);
assert.equal(
  machineClass(
    pc(8, 16, [
      { name: "NVIDIA GeForce GTX 1650", integrated: false, vram_mb: 4096 },
    ]),
  ),
  "standard",
);
assert.equal(
  machineClass(
    pc(12, 8, [
      { name: "NVIDIA GeForce RTX 3060", integrated: false, vram_mb: 12288 },
    ]),
  ),
  "standard",
);
assert.equal(
  machineClass({
    ...pc(8, 16),
    os: "macos",
    chip: "Intel(R) Core(TM) i7-9750H",
  }),
  "standard",
);

// Picks: Recommended and its alternative.
const all = () => true;
const roles = (langs: string[], cls: Parameters<typeof picksFor>[2]) =>
  picksFor(langs, all, cls).map((p) => `${p.role}:${p.model.id}`);
const first = (langs: string[], cls: Parameters<typeof picksFor>[2]) =>
  picksFor(langs, all, cls)[0];

assert.equal(first(["de", "en"], "strong").model.id, "cohere-transcribe-2.0");
assert.ok(roles(["de", "en"], "strong").includes("faster:parakeet-ultra"));
assert.equal(first(["de", "en"], "standard").model.id, "parakeet-ultra");
assert.ok(
  roles(["de", "en"], "standard").includes("accurate:cohere-transcribe-2.0"),
);
assert.equal(first(["de"], "light").model.id, "parakeet-ultra");
assert.equal(first(["en"], "light").model.id, "parakeet-unified-en-0.6b");
assert.equal(first(["en"], "strong").model.id, "cohere-transcribe-2.0");
assert.ok(roles(["en"], "strong").includes("faster:parakeet-unified-en-0.6b"));
// Every role once, Recommended first.
for (const cls of ["strong", "standard", "light"] as const) {
  const r = picksFor(["de", "en"], all, cls).map((p) => p.role);
  assert.equal(r[0], "pick");
  assert.equal(new Set(r).size, r.length);
}
// Not offered: the next in the class's list.
const noCohere = (m: { id: string }) => m.id !== "cohere-transcribe-2.0";
assert.equal(
  picksFor(["de"], noCohere, "strong")[0].model.id,
  "parakeet-ultra",
);
// Unknown class: the catalog's own picks.
assert.deepEqual(
  roles(["de", "en"], null),
  picksFor(["de", "en"], all).map((p) => `${p.role}:${p.model.id}`),
);

for (const cls of ["strong", "standard", "light"] as const)
  console.log(
    cls.padEnd(9),
    "de+en:",
    roles(["de", "en"], cls).join("  "),
    "| en:",
    roles(["en"], cls).join("  "),
  );
console.log("machine: all assertions passed");
