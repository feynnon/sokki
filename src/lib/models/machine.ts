/**
 * The speech model a computer gets by default, from what the computer is
 * (`machine_profile`, src-tauri/src/machine.rs). Setup and the Models page
 * offer both: the bigger, more accurate model and the small, fast one; the
 * class only decides which is picked and called Recommended (Robin,
 * 10.12.2026). Why these limits: docs/research/machine-model-choice-2026-12.md.
 *
 * The transcription session (claude-r/transcription-quality) owns which
 * model each class gets: it changes PICK_BY_CLASS only.
 */
import { catalog, modelMatchesLanguage } from "@handy-computer/models";
import type { CatalogModel } from "@handy-computer/models";
import type { MachineProfile } from "@/bindings";

/** strong: Cohere Transcribe 2 keeps up (Apple Silicon, a graphics card).
 * standard: a computer that runs Parakeet well on its processor.
 * light: little memory or few cores; Parakeet, and expect waits. */
export type MachineClass = "strong" | "standard" | "light";

const GB = 1024 ** 3;
/** Cohere 2 takes ~2.4 GB beside the apps and, on a Mac, the notes model;
 * 16 GB computers report a little less than 16 GiB on Windows. */
export const STRONG_MIN_MEMORY = 15 * GB;
/** A graphics card with 6 GB holds Cohere 2 (2.35 GB) with room for the
 * desktop; cards sold as 6 GB report a little less. */
export const STRONG_MIN_VRAM_MB = 5.5 * 1024;
/** Parakeet on the processor: the benchmark's 8-thread laptop does 13×
 * real time; 6 threads still do a 30 s dictation in ~3–4 s. */
export const STANDARD_MIN_THREADS = 6;
export const STANDARD_MIN_MEMORY = 7.5 * GB;

/**
 * The class of this computer. `cpuOnly`: the person set transcription to
 * the processor (Settings › Models), so no GPU counts. Unknown memory (0)
 * counts as enough, as everywhere else in Sokki.
 */
export const machineClass = (
  p: MachineProfile,
  cpuOnly = false,
): MachineClass => {
  const memory = p.memory_bytes || Infinity;
  if (!cpuOnly) {
    // Every Apple Silicon Mac runs it on its GPU (Metal); 8 GB Macs lack
    // the room beside everything else.
    if (p.apple_silicon && memory >= STRONG_MIN_MEMORY) return "strong";
    const card = p.gpus.some(
      (g) => !g.integrated && g.vram_mb >= STRONG_MIN_VRAM_MB,
    );
    if (card && memory >= STRONG_MIN_MEMORY) return "strong";
  }
  if (p.apple_silicon) return "standard";
  if (p.logical_cores >= STANDARD_MIN_THREADS && memory >= STANDARD_MIN_MEMORY)
    return "standard";
  return "light";
};

/**
 * The default speech model per class: the first that speaks every one of
 * the person's languages and that the app offers. Parakeet Unified English
 * only speaks English, so other languages fall through to Parakeet Ultra.
 */
export const PICK_BY_CLASS: Record<MachineClass, readonly string[]> = {
  strong: ["cohere-transcribe-2.0", "parakeet-ultra"],
  standard: ["parakeet-unified-en-0.6b", "parakeet-ultra"],
  light: ["parakeet-unified-en-0.6b", "parakeet-ultra"],
};

const ASR: CatalogModel[] = catalog.curatedModels.filter(
  (m) => m.role === "asr",
);

/** The default speech model for these languages on this class of computer;
 * undefined when none in its list speaks them all (the catalog's picks
 * stand then). */
export const defaultSpeechModelId = (
  languages: string[],
  cls: MachineClass,
  offered: (model: CatalogModel) => boolean,
): string | undefined =>
  PICK_BY_CLASS[cls].find((id) => {
    const model = ASR.find((m) => m.id === id);
    return (
      !!model &&
      offered(model) &&
      languages.length > 0 &&
      languages.every((l) => modelMatchesLanguage(model, l))
    );
  });

/** The other side of the choice: on a strong computer the fast model, on
 * the others the accurate one. */
export const alternativeSpeechModelId = (
  languages: string[],
  cls: MachineClass,
  offered: (model: CatalogModel) => boolean,
): { id: string; role: "faster" | "accurate" } | undefined => {
  const other: MachineClass = cls === "strong" ? "standard" : "strong";
  const id = defaultSpeechModelId(languages, other, offered);
  return id
    ? { id, role: cls === "strong" ? "faster" : "accurate" }
    : undefined;
};

export const modelById = (id: string): CatalogModel | undefined =>
  ASR.find((m) => m.id === id);
