# Which computer gets which speech model (10 Dec 2026)

**Task (Robin, 10 Dec 2026):** "Welche Specs einer Maschine führen dazu, dass
man Parakeet bekommt, das kleinere schnellere Modell, welche Specs führen
dazu, dass man Cohere 2 bekommt, das neuere, etwas bessere, aber größere und
langsamere Modell? Bitte Heuristiken zusammenstellen, und auch bei Mac so
machen … aber wahrscheinlich sollte beides beim Setup zur Auswahl stehen, es
ändert vor allem was by default ausgewählt und recommended für die Maschine
at hand ist." Robin then approved this design through the transcription
session: "Super, wie du empfiehlst!" He also asked to show the other model
as the second choice, with its pros and cons.

**Code:** `src-tauri/src/machine_profile.rs` (`machine_profile`: chip, memory,
threads, GPUs with their own memory) and `src/lib/models/machine.ts`
(`machineClass`, `PICK_BY_CLASS`). Setup and the Models page show two cards:
the picked model as Recommended, and the other one as Faster or More accurate.

## The rule

| Class | Which computers | Default | Second card |
|---|---|---|---|
| **strong** | Apple Silicon (M1 or newer) with 16 GB or more; a Windows/Linux PC with its own graphics card of 6 GB or more **and** 16 GB of RAM | **Cohere Transcribe 2** | Parakeet Ultra, "Faster" |
| **standard** | Apple Silicon with 8 GB; Intel Mac; a PC with 6 or more threads and 8 GB or more | **Parakeet Ultra** (Parakeet Unified if English only) | Cohere Transcribe 2, "More accurate" |
| **light** | fewer than 6 threads or less than 8 GB (e.g. the 2-vCPU GitHub runner) | **Parakeet** | Cohere Transcribe 2, "More accurate" |

- "Transcribe on the processor" in Settings › Models counts as no GPU: never
  strong.
- Cohere 2 is never the default on a processor alone, however fast.
- light picks the same as standard today. It names the machines where a
  live preview or cleanup may have to go off. That is switched off until a
  real machine shows it is needed ("As few rules as possible"). The runner's
  live text kept up (first words after 0.4 s).
- Limits in code are a little lower than the marketing sizes, because
  machines report less than they are sold with: 15 GiB for "16 GB",
  5.5 GiB for a "6 GB" card, 7.5 GiB for "8 GB".

## For every language (11 Dec 2026)

Robin, 11 Dec 2026: he speaks English and German half and half and wants
the multilingual model. Until 0.2.149 setup took the package catalog's
picks (German: Cohere 2; English: Parakeet English; English and German:
Cohere 2 nano). Since the machine rule, a strong computer gets Cohere
Transcribe 2 for any language, English only too; Parakeet (English, or
Ultra for other languages) is the second card. Brought to `meetings` on
its own, without the Windows port (`claude-r/model-by-machine`). Tested:
`bun run test:machine`, `tests/setup.spec.ts` ("speech model by machine":
16 GB Mac with en, en+de and de+en; 8 GB Mac; Windows office PC), and the
test app's real setup with `SOKKI_TEST_MEMORY_GB` and
`SOKKI_TEST_LANGUAGES` (test mode only, `test_mic.rs`).

## Why these limits

Speed in real time (how many seconds of speech per second of work):

| | Cohere Transcribe 2 (2.1B) | Parakeet Ultra | Source |
|---|---|---|---|
| M1 Pro, Metal | 31× | 60–68× | [1] |
| Ryzen 4750U, Vulkan iGPU | 9.4× | 23× | [2] |
| Ryzen 4750U, CPU only | 5.1× | 13.3× | [2] |
| GitHub runner, 2 vCPU, CPU | not run | 2.6–2.8× | [3] |
| Memory while transcribing | 2.35 GB | 0.74 GB | [1] |

The catalog sets the limit [2]: a 30 s dictation should be ready within 5 s
(`dictationSeconds` 30, `overallMaxWaitSeconds` 5).

- **Apple Silicon:** every M chip runs both on the GPU (Metal). On the
  M1 Pro, Cohere 2 is ready 0.5 s after a 15 s dictation, against 0.3 s for
  Ultra. The live preview median is 0.6 s against 0.4 s [1]. The difference
  can't be felt; the accuracy can: on Robin's real recordings, Cohere 2 got
  it right 218 times and Ultra 119, with 31 against 81 errors that change
  the meaning [1].
  - The limit is memory, not the chip. Next to Cohere 2 (2.35 GB) run
    macOS, the apps and, for meetings, the notes model, so an 8 GB Mac stays
    on Ultra.
  - Every MacBook Air sold since 30 Oct 2024 starts at 16 GB [4][5]. So
    "M1 or newer with 16 GB" covers most Macs people buy today.
- **Windows/Linux with a graphics card:** a card with 6 GB holds Cohere 2
  with room for the desktop. On the Ryzen iGPU it is 9.4×, about 3 s for
  30 s. Dedicated cards are faster still. 16 GB of RAM for the same reason
  as on the Mac.
- **Windows/Linux without a graphics card (office PCs):** Cohere 2 on the
  processor is 5.1× on an 8-core laptop [2]. That is ~6 s for 30 s, longer
  on a 6-core i5, which is over the limit. Parakeet Ultra is 13×, ~2–3 s.
  So Parakeet, and Cohere 2 is offered as "More accurate" for those who
  accept the wait.
- **Fewer than 6 threads or less than 8 GB:** the runner (2 vCPU) did Ultra
  at 2.6–2.8×. Text came 3–9 s after the stop [3]. Cohere 2 would take two
  to three times as long.

## Pros and cons on the cards

From `docs/research/transcription-quality-2026-12.md` [1]:

- **Cohere Transcribe 2:** up to half the errors, most of all in noise
  (German, café noise: 10 → 4.3 %; clean: 3.3 → 2.0 %). 2.3 GB, about 30×
  real time on an M1 Pro. Your own word list doesn't apply; the "Heard as"
  corrections still do.
- **Parakeet Ultra:** half the compute time (about 60×), 0.7 GB, uses your
  word list. Clearly more errors in noise.

The texts (`onboarding.model.about.*`) go to Robin for his OK before the
merge.

## Not measured yet

- Cohere 2 on an 8 GB Apple Silicon Mac (memory pressure beside a meeting).
- Cohere 2 on a Windows PC with a dedicated card (Vulkan), and both models
  on a real office PC (i5-8500, Intel UHD 630). Today's numbers are the
  catalog's laptop and the runner.
- Whether the iGPU of a recent Intel/AMD laptop (Vulkan) is fast enough for
  Cohere 2. The rule doesn't count integrated GPUs on Windows; a measurement
  could move such laptops to strong.

## Setup check (10 Dec 2026)

- `bun run test:machine`: classes and picks for a strong Mac, an 8 GB Mac,
  an office PC and the runner.
- `tests/setup.spec.ts` › "speech model by machine": the setup screen for
  each case (fake app, made-up machines).
- `scripts/windows/e2e.ps1`: checks that the real runner is classed light and
  picks Parakeet.

## Sources

1. `docs/research/transcription-quality-2026-12.md` (10 Dec 2026): M1 Pro
   measurements, real recordings, noise sets.
2. `@handy-computer/models` 0.5.0, `catalog.json` (`methodology`,
   `benchmarks`): FLEURS errors and speed on a Ryzen 7 4750U (Vulkan iGPU,
   CPU).
3. `docs/research/windows-support-2026-12.md` §6 (10 Dec 2026): the app on
   the GitHub Windows runner.
4. AppleInsider, "MacBook Air doubles base memory to 16GB for same $999",
   30 Oct 2024:
   https://appleinsider.com/articles/24/10/30/macbook-air-doubles-base-memory-to-16gb-for-same-999
5. Apple Newsroom, "Apple introduces the new MacBook Air with the M4 chip",
   March 2025 (16 GB starting memory):
   https://www.apple.com/newsroom/2025/03/apple-introduces-the-new-macbook-air-with-the-m4-chip-and-a-sky-blue-color/
