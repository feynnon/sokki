# TinyASR: is it useful for Sokki? (30 Dec 2026)

**Task (Robin, 30 Dec 2026):** "let an agent check this out, useful open source model for
transcription?" about TinyASR from a LinkedIn post. Research what it is (architecture, size,
languages, German above all, licences, streaming, runtime), compare the author's benchmarks with
what Sokki uses (Parakeet Ultra Q8 for dictation and live text, Cohere Transcribe 2 on strong
machines, `machine-model-choice-2026-12.md`), say where it could help (a light live-text model
so the GPU has less to do while dictating, Intel Macs, Windows, Android) and measure it with
`scripts/asr-bench/` against today's models. Research and measurement only, no product code.

## Short version

- **What it is:** Telegram's on-device speech recognition (repo by Dmitry Karaush, weights at
  `TelegramMessenger/TinyASR`), used in Telegram for Android. Zipformer/"Zapformer" transducers,
  ~60M parameters, INT4, 30–38 MiB per language pack, 75 languages. Its own Rust runtime, **CPU
  only** (NEON/i8mm/dotprod, AVX2/AVX-512 VNNI, WebAssembly), zero dependencies, no GGUF, no
  ONNX, no GPU. Streaming with live partials plus a full-context pass after the end; punctuation,
  capitals, word times, Silero VAD, end-of-turn head, hotwords (`set_context_phrases`), language
  ID (`tinylid`). Code and weights Apache-2.0; trained mostly on YODAS v3 (CC BY 3.0).
- **German and English are separate models** (`fr-de`, `en-es-it-pt`), and a session recognises
  in **exactly one** language (`one_lang` in `src/lib.rs` refuses a list). German with English
  words in it, Robin's normal case, goes through the German model.
- **Accuracy is the weak point.** The author's own benchmark (beam 4): German FLEURS 7.67 %
  WER against Parakeet v3 5.57 %, Cohere 2 nano 4.00 %, Cohere 2 2.73 %; English FLEURS 7.77 %
  against 4.85 / 4.42 / 3.31 %; English meetings (AMI IHM) 27.7 % against 18.3 / 14.7 / 12.3 %.
  Over the author's four German sets TinyASR has 1.3× Parakeet v3's errors (geometric mean;
  on MLS TinyASR is better, 7.75 vs 9.77 %), over the six English sets 1.8×; against Cohere 2
  2.3×. Parakeet Ultra, Sokki's default, is a little better than v3 and isn't in that table.
  (Corrected 30 Dec: the first version said "1.4–2×" from FLEURS and AMI alone.)
- **Why Durov's chart shows TinyASR "same as" Parakeet v3** (section 2b): it averages over all
  of Parakeet's 25 languages, and TinyASR wins on the smaller ones; on German and English
  Parakeet v3 has 0.64× TinyASR's errors.
- **Decision (Robin, 30 Dec 2026): not interested.** "Bitte dokumentieren, aber not
  interested then!" Needing a second runtime next to transcribe-cpp alone rules it out ("das
  hat sich damit dann eh schon disqualifiziert"); for the live text he declined too ("ne
  danke"), and on mixed German and English Parakeet is "VIEL besser". Not measured on
  `asr-noise`: the night run was cancelled with the decision. The bench script stays in case a
  later version is worth a look.

## 1. What TinyASR is (sources seen 30 Dec 2026)

| | TinyASR | Parakeet Ultra (Sokki today) | Cohere Transcribe 2 |
|---|---|---|---|
| Architecture | Zipformer / Zapformer transducer (TDT recipe), streaming encoder (640 ms chunks, 128 frames left context) | FastConformer TDT | FastConformer encoder + small decoder |
| Parameters | ~60M | 600M | 2.1B |
| File | 32 MiB gz (fr-de), 37 MB unpacked, INT4 | 0.74 GB Q8_0 GGUF | 2.35 GB Q8_0 GGUF |
| RAM | ~120 MiB (author) | 0.74 GB on the GPU | 2.35 GB on the GPU |
| Languages | 75, in 38 packs of 1–7 related languages; one language per session | 25 European, auto | 14, auto |
| German + English in one go | no (two packs; one language per session) | yes | yes |
| Runtime | own Rust crate (C API, WASM), CPU SIMD only | transcribe-cpp (ggml), Metal/Vulkan/CPU | transcribe-cpp 0.6.0 |
| Streaming | yes: partials for the open sentence, re-decoded every ≥0.32 s, plus a full pass | no (Sokki re-decodes chunks for the live text) | no |
| Vocabulary | hotword phrases and context text | word list (transcribe-cpp 0.5+) | none |
| Licence | Apache-2.0 (code and weights) | CC-BY-4.0 | Apache-2.0 |

Sources: README and `src/lib.rs`, `src/session.rs`, `src/file.rs` at commit `c2e03f26` (29 Dec
2026) of https://github.com/dkaraush/tinyasr; model card and `checkpoints/float32/fr-de/config.json`
at https://huggingface.co/TelegramMessenger/TinyASR (created 17 Dec, updated 29 Dec 2026);
benchmark https://dkaraush.github.io/tinyasr/benchmark.html; demo
https://dkaraush.github.io/tinyasr/web/. Repo created 9 Nov 2026, ~9,500 stars on 30 Dec.

The fr-de pack's runtime weights are "dequantized": its float32 checkpoint was recovered from
the INT4 file, not the training master (`checkpoints/manifest.json`), so a German finetune would
start from a lossy copy.

## 2. The author's benchmark against Sokki's models

WER %, the author's runs (beam 4; others with their own runtimes). Parakeet Ultra is not in it.

| | TinyASR | Apple Speech | Parakeet v3 | Cohere 2 nano | Cohere 2 | Whisper v3 turbo |
|---|---:|---:|---:|---:|---:|---:|
| de FLEURS | 7.67 | 6.76 | 5.57 | 4.00 | 2.73 | 4.65 |
| de Common Voice 17 | 9.41 | 7.52 | 5.32 | 4.39 | 3.16 | 7.29 |
| de MLS | 7.75 | 7.81 | 9.77 | 4.64 | 3.49 | 6.02 |
| de VoxPopuli | 12.80 | 11.70 | 8.74 | 9.18 | 8.41 | 19.03 |
| en FLEURS | 7.77 | 7.43 | 4.85 | 4.42 | 3.31 | 4.69 |
| en AMI (IHM, meetings) | 27.70 | 20.57 | 18.26 | 14.73 | 12.30 | 23.32 |
| Speed, macOS (M5 Pro) | 120× (CPU, 4 threads) | 66× | 67× | 174× | 72× | 40× |

On Sokki's own FLEURS sample (40 de + 20 en sentences, `transcription-quality-2026-12.md`)
Parakeet Ultra had 3.3 % (de) and 6.0 % (en), Cohere 2 2.0 / 4.8 %.

## 2b. Durov's chart: "same as tinyasr" (checked 30 Dec 2026)

Pavel Durov posted on 29 Dec 2026 (https://x.com/durov/status/2137949554876313742, read via
api.fxtwitter.com) "the best on-device speech-to-text model in 75 languages" with a chart: download
size against errors relative to TinyASR. Parakeet v3 sits on the "Same as tinyasr" line, Cohere 2
near "Half the errors". The chart is `benchmark.svg` in the repo; the page doesn't say how it is
computed. Recomputed from the benchmark table: the geometric mean of WER(model) / WER(tinyasr)
over the benchmarks both have gives exactly the chart's places (Parakeet v3 1.01 over 82 benchmarks,
Cohere 2 0.52 over 60, Cohere 2 nano 0.73, Apple Speech 0.87).

Parakeet v3 against TinyASR, by language (geometric mean of the ratio; below 1: Parakeet better):
English 0.56, Spanish 0.59, Russian 0.65, Italian 0.66, French 0.66, Polish 0.73, Ukrainian 0.73,
Dutch 0.74, Portuguese 0.75, **German 0.77**; about even: Hungarian 1.01, Finnish 1.11, Romanian 1.13;
TinyASR better: Croatian 1.22, Czech 1.26, Danish 1.34, Swedish 1.47, Estonian 1.67, Bulgarian 1.71,
Lithuanian 1.82, Slovak 2.01, Greek 2.44, Slovenian 3.61, Latvian 4.66. German and English
together (10 benchmarks): 0.64, Parakeet better on 9 of 10.

So both are right: on average over Parakeet's 25 languages they are even, because TinyASR is much
better on the small EU languages; for Sokki's languages Parakeet v3 makes about a third fewer
errors (German a quarter fewer, English almost half), Parakeet Ultra a little fewer still. The chart
also doesn't show that one TinyASR pack covers 1–7 languages and a session only one of them.

## 3. Measurement (prepared, not run)

Set `asr-noise`, fixed sample `asr-noise-v1` (`docs/evals.md`): FLEURS 40 de + 20 en, six
passages of a real German/English call (hand reference), 34 of the maintainer's dictations
(no reference: noisy output against the same model's clean output), each clean and with café
(10/5/0 dB), restaurant (5 dB) and street (5 dB) noise. Same normalising as `score.py`.

How: `scripts/asr-bench/run-tinyasr.sh` (variants `file`: full-context pass, beam 4, 4 threads;
`stream`: the live session fed 100 ms at a time, 1 thread, text = its final commits; `file-lid`:
German or English picked per clip by tinylid instead of the manifest). The bench program is
`scripts/asr-bench/tinyasr/` (only the tinyasr crate, checkout in
`$SOKKI_EVALS/models/asr/tinyasr`, commit `c2e03f26`). The GGUF models' numbers are the runs of
10 Dec. The program builds (30 Dec); it was never run, because Robin dropped TinyASR before
the night slot. To run it: the header of `run-tinyasr.sh` (from 23:30 on Robin's Mac).

## 4. Where it could help

- **Live text while dictating (GPU load, KNOWN_ISSUES C20).** TinyASR runs on the CPU, so a
  live preview on it would leave the GPU alone. But the live text would then come from a model
  with about twice the errors and German-only (an English phrase in a German dictation comes out
  German-sounding), so the text would jump more at the stop when Parakeet's final text replaces
  it. The branch `claude-r/live-preview-load` (30 Dec, not merged) already brings the preview's
  GPU share from ~26 % to ~11 % by decoding only the last seconds and pacing the previews
  (`docs/research/live-preview-load-2026-12.md` there). Robin: "ne danke".
- **Intel Macs and Windows office PCs without a GPU.** Parakeet runs there on the CPU at an
  estimated 5–13× (`intel-mac-2026-12.md`, `machine-model-choice-2026-12.md`). TinyASR's
  x86 kernels (AVX2, AVX-VNNI) may be much faster there; not measured (no x86 machine; Rosetta
  is no proxy). It would be a second runtime next to transcribe-cpp.
- **Android.** The author measures 39–48× on a Galaxy Z Fold7; Telegram ships it. Sokki's phone
  dictation uses Parakeet in pieces (2.4 s after the stop, KNOWN_ISSUES K14) or Nemotron
  Streaming (751 MB). A 37 MB streaming model is attractive there, at the accuracy cost above.

## Sources

1. https://github.com/dkaraush/tinyasr (README, `src/`, `Cargo.toml`), commit `c2e03f26`, 29 Dec 2026.
2. https://huggingface.co/TelegramMessenger/TinyASR (model card, `checkpoints/manifest.json`,
   `checkpoints/float32/fr-de/config.json`).
3. https://dkaraush.github.io/tinyasr/benchmark.html (read 30 Dec 2026; rows de/en).
4. `docs/research/transcription-quality-2026-12.md`, `machine-model-choice-2026-12.md`,
   `intel-mac-2026-12.md`, KNOWN_ISSUES C20, K14.
5. YODAS v3: https://huggingface.co/datasets/espnet/yodas3.
6. Pavel Durov on X, 29 Dec 2026: https://x.com/durov/status/2137949554876313742 (text and chart
   via https://api.fxtwitter.com/durov/status/2137949554876313742).
