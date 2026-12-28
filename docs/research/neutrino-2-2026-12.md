# Neutrino-2 (Fermion Research) instead of Gemma as Sokki's local model? (24 Dec 2026)

**Task (Robin, 24 Dec 2026):** an X post by Fermion (23 Dec) announces
Neutrino-2 as "open source". "Possible to use this as open source model
instead of gemma for the local model version for sokki?" Research only; no
download (downloading means accepting the licence, which is Robin's call).

## Short version

- **As the built-in default instead of Gemma: no.** Three blockers, any one
  is enough:
  1. **Not open source.** The weights are under the "Fermion Community
     License 1.1", not Apache/MIT. Free only for individuals, research and
     organisations under US$1M revenue _and_ under US$1M funding raised
     (those must register first); everyone larger needs a paid licence.
     Products using it must show "Powered by Neutrino, Fermion Research".
     Derivatives (also a format conversion) stay under that licence. Sokki
     can't ship that as its default to every user, companies included.
  2. **Own runtime, no GGUF.** The weights are a proprietary `.weights`
     format that only Fermion's `fermion-research` Python package runs
     (Fermion-KV is a compiled, closed binary today; source "later").
     Sokki's built-in model runs through llama.cpp/GGUF; extracting the
     weights into GGUF counts as a Derivative under the same licence.
  3. **Platforms.** Apple silicon on macOS 26 or later, or an NVIDIA GPU
     (Turing+, ≥8 GB) on Windows/Linux. No Intel Mac, no AMD/Intel-GPU or
     CPU-only office PC, i.e. not where Sokki's Windows/Linux users are.
- **What works today without code:** anyone who wants it runs
  `fermion serve neutrino-2` (OpenAI-compatible, `http://127.0.0.1:8000/v1`)
  and points Sokki's existing `local` provider at it
  (`meetings.llm_provider = "local"`, `meetings.llm_base_url`, CONFIG.md),
  same path as for Inkling 2 Mini (`inkling-swm-2026-12.md`).
- **Why it is still interesting:** it is the first Inkling-2-Mini-class
  model inside Sokki's 6.4 GB budget. If the claims hold, it is clearly
  stronger than Gemma 4 E4B at similar memory. Measured on 25–26 Dec
  (below): slower than Gemma on an M1 Pro, more mix-ups in summaries, worse cleanups.

## Facts from the model card [1][2][3]

|                                      |                                                                                                                          |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------ | ----- | ------- |
| Base                                 | Inkling-2-Mini (Thinking Machines, Apache 2.0), 26.4B MoE, looped                                                        |
| Size                                 | 4.84 GB (Mac file), 4.80 GB (NVIDIA file), ~1.45 bits per weight; optional 131 MB speculative-decoding head              |
| Memory                               | 6.3 GB with a full 131K context (Fermion-KV compact), 6.5 GB at 32K–65K; 9.9 GB with FP16 cache                          |
| Speed (vendor, M5 MacBook Air 16 GB) | 102 tok/s with the draft head, 44 tok/s without, 17 tok/s CPU only; no M1–M4 figures                                     |
| Quality (vendor)                     | 98.8 % of Inkling-2-Mini over nine benchmarks (avg 86.97 vs 88.01 %); weakest: GPQA-Diamond 92 %, IFEval 96.4 % retained |
| Languages                            | card lists en, zh, de, es, fr, ja, ru, sw, te, th, bn; MGSM (11 languages) 89.8 %                                        |
| Reasoning                            | effort none/low/medium/high per request; `none` answers without thinking                                                 |
| Licence                              | Fermion Community License 1.1 (see above); CLI and Collider agent Apache 2.0                                             |
| Runtime                              | `pip install fermion-research`; `fermion chat                                                                            | serve | studio` |

All numbers are Fermion's own; none independently checked yet (repo one day
old). Inherited from Inkling 2 Mini: a worse hallucination rate than
Qwen3.8-27B (`inkling-swm-2026-12.md`), the main risk for summaries.

## Measured on Robin's Mac (25–26 Dec 2026)

**Task (Robin, 25 Dec 2026):** "kannst du bei mir auf dem mac einen Test fahren gegen Gemma, was die
Performance auf sokki-relevanten tasks angeht?" Robin's request counts as his OK to accept the licence
for this personal test.

**Short version: Gemma 4 E4B stays.** On an M1 Pro (32 GB, macOS 26.7) Neutrino-2 is 4–5× slower than
Gemma on both jobs. Its summaries read better and leave out less, but they make about twice as many
mix-ups (wrong owner, plans stated as decided), Sokki's main summary fault. Its dictation cleanups are
worse than Gemma's (more meaning changes, no lists at all).

### Setup

- **Neutrino-2:** `fermion-research` 0.3.37, `fermion serve neutrino-2 --ctx 32k --effort medium`
  with the draft head and Fermion-KV (Balanced), the model's own sampling (no temperature set). Load
  9 s; the runtime reports 4.67 GB physical, 5.47 GB resident; peak RSS of the server 5.1 GB (Metal
  memory may not all show in RSS).
- **Gemma 4 E4B:** Sokki's bundled llama-server, Q4_K_M + MTP draft, Sokki's flags
  (`scripts/summary-quality/run.sh`, `scripts/ask-eval/serve.sh`); peak RSS 5.4–5.6 GB.
- Both on the same evening, one after the other through `build-slot` (low priority), never in
  parallel; same Sumbench binary (Sokki's own summary code), same prompt, same dictionary.
- **Summaries:** private set `r16-summaries`, meetings r1–r7 (21–45 min, German and English,
  2–6 speakers), today's default prompt, 16k summarizer context, one summary per meeting and model.
  Neutrino at effort `medium` (the server's default; Sokki's code sends no effort).
- **Dictation cleanup:** private set `dictation-cleanup-2026-11-24`, the fixed 15 dictations with an
  ideal (8 phone, 7 Mac, 30–484 words), prompt v4 from `cleanup.rs`, whole dictation in one call as
  `Chat::clean` sends it. Neutrino with `reasoning_effort: "none"` per request (cleanup needs speed).
- **Judges:** Claude Opus 5.5 via `claude -p`, no tools, blind. Summaries: `make_judge.py` packets
  with Gemma, Neutrino and Sonnet (Claude Code, 10 Dec outputs) as an anchor, one round. Cleanup:
  the 3 Dec rubric, Gemma vs Neutrino shuffled, a second pass in reverse order (30 calls).

### Summaries (7 meetings, one judge round)

|                                                                              | Gemma 4 E4B | Neutrino-2 | Sonnet (anchor) |
| ---------------------------------------------------------------------------- | ----------- | ---------- | --------------- |
| Score (1–5)                                                                  | 2.14        | **2.86**   | 4.57            |
| Readable (1–5)                                                               | 2.86        | **3.57**   | 4.57            |
| Mix-ups per summary (R16: moved, done-as-open, wrong owner, unclear-as-fact) | **2.14**    | 4.00       | 0.14            |
| All errors per summary                                                       | **3.86**    | 5.14       | 0.14            |
| Left out per summary                                                         | 3.43        | **1.14**   | 0.43            |
| Wrong owner (sum over 7)                                                     | 3           | 8          | 0               |
| Time per summary                                                             | **36–59 s** | 175–256 s  | –               |

- Neutrino had more mix-ups than Gemma in 5 of 7 meetings, the same in 2.
- Neutrino decodes at 11.5–12.8 tok/s on the M1 Pro (Fermion's figure for an M5 Air is 102), and
  spends 450–1,022 of its 1,300–2,400 output tokens on reasoning.
- The judges' spread between rounds was as large as most effects in `summary-quality-2026-12.md`;
  one round on 7 meetings shows a direction, not a precise size.

### Dictation cleanup (15 dictations, both passes)

|                                                    | Gemma 4 E4B      | Neutrino-2 (effort none) |
| -------------------------------------------------- | ---------------- | ------------------------ |
| Overall (1–5)                                      | **3.17**         | 2.73                     |
| Cleanup / layout (1–5)                             | **3.00** / 3.77  | 2.77 / 3.73              |
| Meaning changed (per 15)                           | **2.5**          | 6.5                      |
| Content lost (per 15)                              | 10               | 10                       |
| Misheard words fixed / missed                      | **11** / 29.5    | 9 / 32                   |
| Better per dictation                               | 9                | 2 (4 ties)               |
| Word distance to the ideal (raw transcript: 0.265) | **0.225**        | 0.250                    |
| List items in all 15                               | 12               | 0                        |
| Time: median, short ≤ 60 words                     | **2.8 s, 1.3 s** | 9.5 s, 7.1 s             |

### Not measured

- "Frag Sokki" (ask) answers.
- Neutrino summaries at effort `none` (faster; quality unknown) or `high`.
- An M5 Mac, where Fermion's speed figures come from.

### Files (private, outside the repo)

`$SOKKI_EVALS/runs/neutrino-2/` (run scripts, cleanups, cleanup verdicts, server log) and
`$SOKKI_EVALS/runs/summary-quality/` (`out/*.n-today-medium.1.json`, `out/*.g-today.5.json`,
judge packets `jN/`). Runtime and weights: `$SOKKI_EVALS/models/neutrino-2/`, Hugging Face cache.

## Sources

1. https://huggingface.co/FermionResearch/Neutrino-2 (model card, files, `WEIGHTS_MANIFEST.json`)
2. https://huggingface.co/FermionResearch/Neutrino-2/blob/main/LICENSE.md
3. https://www.fermionresearch.com/research/neutrino-2/ (release post, linked from the card)
4. https://x.com/fermion_ai/status/2135780975531770224 (the post Robin sent; read via api.fxtwitter.com)
