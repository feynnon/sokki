# Better default meeting summaries: prompt, models, Gemma (Dec 2026)

10 Dec 2026, on Robin's Mac (M1 Pro, 32 GB), Sokki 0.2.141. Numbers only. The meetings, transcripts and
summaries are private and are not in this repo.

**Task (Robin, 10 Dec 2026, via the release manager):** make the default summary after a meeting better; it
"is being sent around and therefore is the point of contact for many people". Three questions: (1) a better
prompt (structure, mix-ups, length, citations, readable for people who were not there); (2) the best model per
provider Sokki offers, local and cloud: quality, error rate, time, cost; (3) more out of Gemma: chunking,
two-step, self-check, context length, quantization, prompt format (temperature stays the model's own).
Builds on `summary-mixups-2026-12.md` (R16), `summary-citations-2026-11.md`, `meeting-summaries-2026-11.md`.

## Short version

- **Sonnet through Claude Code stays far ahead** and needs no change: 4.6 of 5, 0.3 mix-ups per summary on
  8 real calls (44 rated summaries), ~20 s. Almost all its mix-ups are in one call from 23 Nov whose transcript
  gives one name to several voices (fixed since as P16); with right labels it makes none.
- **The readability prompt (p2)** (one point per topic with a topic label, outcome first, short tasks, a
  milder commitment rule) helps the mid-range cloud models and hurts Gemma:
  - Haiku, real calls: mix-ups 2.75 → 1.44 per summary, score 3.1 → 3.4, readable 3.4 → 3.7.
  - Codex gpt-6-luna (the free ChatGPT model), made-up meetings: score 4.0 → 4.6, mix-ups 0.38 → 0. On
    Robin's 8 real calls (16 summaries each, with his OK): same score 3.75, readable 3.9 → 4.5, mix-ups
    1.0 → 0.9, but more left out (1.0 → 1.4). Not enough for a separate prompt per provider; Codex keeps
    today's prompt.
  - Sonnet: no measurable change (4.3 both). Gemma: worse (score 2.7 → 2.2, mix-ups 2.0 → 2.7).
- **Gemma stays at ~2.7 of 5 whatever we tried.** Nothing within the 6.4 GB memory limit moves it far:
  - Three drafts and a majority vote on decisions/tasks (no model in the vote): mix-ups 2.0 → 1.6
    (−22 %), same score, ~90 s instead of ~42 s. With the commitment rules: 1.1 (7 summaries only).
  - The commitment rules of 3 Dec (branch `t3/summary-mixups-2`, never merged): re-measured −6 % (1.9 against
    2.0, 21 summaries), not the −38 % of 3 Dec. Not worth merging alone.
  - Instructions after the transcript: worse (3.1 mix-ups). QAT (Google's quantization-aware 4-bit, 4.2 GB):
    worse (3.0 against 1.9 in the same packets). Q5_K_M: no better (2.1). Q4_K_M stays.
  - Long calls (51–65 min) read in one pass with a 32k context instead of in parts: 30–40 % faster for calls
    over ~16k tokens, same quality, +0.2 GB peak memory. **Built** (Robin's OK, 10 Dec): the built-in model
    now runs with 32k context (`BUILTIN_MODEL.context` in `crates/sokki-engine/src/llm.rs`).
  - A larger on-device model (Gemma 4 26B, 13–17 GB): not tested. Robin, 10 Dec: the people who need it
    don't have machines strong enough; it can be offered as a summary model, never the default.
- **The TL;DR line costs nothing** (closes KNOWN_ISSUES S15): Gemma with and without it 1.71 / 1.64 mix-ups in
  the same packets; Gemma's notes read better with it (3.1 against 2.9).
- **The dictionary** (220 entries since early Dec, 130 of them everyday lower-case words, all listed in every
  summary prompt) does not measurably change Gemma's notes: today's 1.71, the 40 terms of 2 Dec 1.71.
- **Gemma's notes on 2 Dec (1.3 mix-ups) were not better than today's (2.0):** that was one run under other
  judges. Across this study today's Gemma ranged 1.7–2.3 per round of judges. The judges' spread between
  rounds is as large as most effects above; only effects that hold across rounds are reported as such.

## Setup

- **Meetings:** the private set `r16-summaries` (`docs/evals.md`): 7 real calls read in one pass (21–45 min,
  German and English, 2–6 speakers) and one 65-min call; plus 2 newer long calls (51 and 57 min, copied into
  the run folder). The public set `summary-citations-made-up` (4 made-up meetings, 8–26 min) for providers
  that may not see Robin's data (Codex; the API providers were not run).
- **Gemma:** Sokki's bundled `llama-server` and Gemma 4 E4B Q4_K_M with its MTP draft, Sokki's flags (16k
  context, `--reasoning off`, the model card's sampling, `--cache-ram 0`). One summary per meeting and prompt
  through Sokki's own code (`sumbench`, captured through a proxy), then more drafts by replaying the captured
  request (the transcript stays in the server's cache, so a draft costs only the writing). Every run through
  `build-slot` at low priority, stopped when a meeting started (it did once, at 13:58: the QAT run lacks one
  call). Peak memory of the server: 5.5–5.6 GB (16k), 5.8 GB (32k), 4.7 GB (QAT), 5.4 GB (Q5_K_M).
- **Claude Code / Codex:** Sokki's `claude_cli` / `codex_cli` paths (`sumbench cli:claude:<model>`,
  `cli:codex:<model>`), Robin's subscriptions. "More reasoning" is a wrapper adding
  `-c model_reasoning_effort="high"` (Sokki passes none).
- **Prompts** are templates in `DEFAULT_PROMPT`'s form, passed as the person's own prompt
  (`scripts/summary-quality/prompt-*.txt`): today, r (today + the commitment rules of 3 Dec), p2, p2r.
- **Judges:** fresh Claude Code runs with Opus 5.5, no tools, one packet each (`judge_cli.sh`): the numbered
  transcript and 5–11 sets of notes under shuffled letters, title and TL;DR included. Per set: score 1–5,
  every wrong item with its type (the R16 kinds `detail_moved`, `done_as_open`, `wrong_owner`,
  `unclear_as_fact`, plus `invented`, `other_wrong`), important decisions/tasks left out, and new: readable
  1–5 for someone who was not there. "Mix-ups" below = the four R16 kinds. 5 rounds of packets; every
  packet held today's Gemma or Sonnet as an anchor. Judges counted about as strictly as the 3 Dec Opus judges.

## Results: real calls (one pass), all rounds pooled

| Variant | Rated | Score | Readable | Mix-ups / summary | All errors | Left out | Median time |
|---|---|---|---|---|---|---|---|
| Claude Sonnet 5.5, today's prompt | 44 | **4.57** | **4.57** | **0.34** | 0.34 | 0.45 | 19.5 s |
| Claude Sonnet 5.5, p2 | 16 | 4.31 | 4.31 | 0.44 | 0.50 | 0.69 | 14.6 s |
| Claude Haiku 4.5/5.5 (`haiku`), p2 | 16 | 3.38 | 3.69 | 1.44 | 2.88 | 1.31 | 42 s |
| Claude Haiku, today | 16 | 3.12 | 3.44 | 2.75 | 3.75 | 0.94 | 25 s |
| Gemma, today (shipped) | 42 | 2.67 | 3.10 | 2.02 | 2.64 | 2.71 | 42 s |
| Gemma, 3 drafts + vote | 14 | 2.64 | 3.07 | 1.57 | 1.93 | 2.93 | ~90 s¹ |
| Gemma, commitment rules (r) | 21 | 2.38 | 3.14 | 1.90 | 3.19 | 2.86 | 44 s |
| Gemma, r + 3 drafts + vote | 7 | 2.71 | 3.57 | 1.14 | 2.14 | 3.14 | ~90 s¹ |
| Gemma, p2r | 14 | 2.57 | 3.14 | 2.43 | 3.93 | 2.93 | 44 s |
| Gemma, p2 | 14 | 2.21 | 3.07 | 2.71 | 3.36 | 2.86 | 44 s |
| Gemma, p2, instructions after the transcript | 7 | 2.00 | 2.57 | 3.14 | 4.29 | 3.00 | 50 s |

¹ The first draft (42 s) plus two drafts from the cache (24 s each, median). Measured as separate requests;
  generating the three drafts in parallel slots was not tested.

Same packets (round 4), the TL;DR line and the dictionary:

| Gemma variant | Rated | Score | Readable | Mix-ups | Left out |
|---|---|---|---|---|---|
| today | 14 | 2.71 | 3.14 | 1.71 | 2.64 |
| no TL;DR | 14 | 2.71 | 2.86 | 1.64 | 2.43 |
| the 40-term dictionary of 2 Dec | 14 | 2.50 | 3.21 | 1.71 | 2.64 |
| both | 14 | 2.43 | 2.86 | 2.07 | 2.64 |

Same packets (round 5), quantization (Unsloth GGUFs; QAT = `gemma-4-E4B-it-qat-UD-Q4_K_XL`, 4.2 GB):

| Gemma file | Rated | Score | Mix-ups | Done listed as open | Peak memory |
|---|---|---|---|---|---|
| Q4_K_M (shipped) | 7 | 2.57 | 1.86 | 2 | 5.6 GB |
| Q5_K_M | 14 | 2.57 | 2.14 | 5 | 5.4 GB |
| QAT UD-Q4_K_XL | 12 | 2.50 | 3.00 | 9 | 4.7 GB |

- **The vote** keeps the draft that agrees most with the other two; its decisions and tasks stay only when
  another draft has them too (shared cited lines and words, and for a task the same owner); points, title and
  TL;DR are the base's (`vote.py`). It dropped 0–7 items per meeting and added none. Lower mix-ups in 5 of 7
  calls; more left out (2.9 against 2.7): the vote drops real tasks that only one draft found.
- **What Gemma gets wrong** (today, 42 summaries, 85 mix-ups): unclear or merely proposed things written as
  decided or as tasks 45, tasks for the wrong person 16, finished things listed as open 16, details moved 8.
  Same order as in R16.

## Results: made-up meetings, all providers (4 meetings × 2 runs)

| Model (path) | Score | Readable | Mix-ups | Left out | Median time | Price per summary² |
|---|---|---|---|---|---|---|
| Claude Sonnet 5.5 (Claude Code), today / p2 | 5.00 / 5.00 | 4.50 / 4.25 | 0 / 0 | 0 / 0 | 13 / 18 s | ~$0.04 |
| Claude Opus 5.5 (Claude Code) | 5.00 | 4.12 | 0 | 0 | 17 s | ~$0.08 |
| Codex gpt-5.6-terra | 4.75 | 4.00 | 0 | 0.25 | 31 s | – |
| Codex default (gpt-6-luna), p2 | 4.62 | 4.00 | 0 | 0.38 | 29 s | ~$0.002 |
| Codex gpt-6-luna, more reasoning | 4.50 | 3.88 | 0.12 | 0.38 | 38 s | ~$0.002 |
| Claude Haiku (Claude Code) | 4.38 | 3.88 | 0.12 | 0.12 | 25 s | ~$0.002 |
| Codex default (gpt-6-luna), today | 4.00 | 3.75 | 0.38 | 0.75 | 27 s | ~$0.002 |
| Gemma 4 E4B, today / r / p2r | 2.75 / 2.50 / 2.75 | 2.88 | 0.62 / 1.00 / 1.25 | 3.0 / 2.5 / 2.5 | 42 s | 0 (on device) |

² API list price for ~15k tokens in, 1k out (research below); through a subscription it is part of the plan.

- Made-up meetings are easier than real ones (clear decisions, clean labels): every model scores higher.
- gpt-6.1-terra and gpt-6.2-sol refuse a ChatGPT sign-in in Codex 0.172 ("not supported when using Codex
  with a ChatGPT account"), although OpenAI's Codex page lists them for Plus. Only luna and the older
  gpt-5.6-terra run.

## Codex gpt-6-luna on real calls (8 calls × 2 runs, Robin's OK)

Same blind packets: Luna today, Luna p2, Sonnet today and Gemma today side by side (16 packets).

| Model, prompt | Rated | Score | Readable | Mix-ups | All errors | Left out | Time |
|---|---|---|---|---|---|---|---|
| Sonnet, today (anchor) | 16 | 4.56 | 4.19 | 0.19 | 0.25 | 0.31 | ~20 s |
| Codex gpt-6-luna, p2 | 16 | 3.75 | 4.50 | 0.62 | 0.88 | 1.38 | 21 s |
| Codex gpt-6-luna, today | 16 | 3.75 | 3.94 | 0.94 | 1.00 | 1.00 | 21 s |
| Gemma, today (anchor) | 16 | 2.12 | 2.56 | 3.25 | 4.38 | 2.94 | ~42 s |

- Luna's mix-ups are mostly owners (wrong person 3–4) and plans written as decided (4–8), as on 3 Dec (L7).
- p2 trades fewer mix-ups and better reading for more left-out tasks; overall the same. Codex stays on
  today's prompt (no per-provider prompt without a clear gain).

## Long calls (51–65 min): in parts (16k) or in one pass (32k)

Gemma, today's prompt, 3 calls × 3 summaries (two runs; round 2 also re-rated run 1), the app's flags except the
context (`CTX=32768` for the server and the summarizer):

| | Rated | Score | Mix-ups | All errors | Left out | Time 65 / 57 / 51 min | Peak memory |
|---|---|---|---|---|---|---|---|
| 16k, in parts (today) | 9 | 2.56 | 2.11 | 2.78 | 3.56 | 149–152 / 90–95 / 59–67 s³ | 5.3–5.6 GB |
| 32k, one pass | 9 | 2.33 | 1.78 | 3.11 | 4.22 | 84–103 / 65–69 / 59–75 s | 5.2–5.8 GB |
| Sonnet, for comparison | 6 | 4.33 | 0.17 | 0.50 | 0.17 | 22 s | – |

³ The 51-min call fits 16k and is read in one pass either way.

- One pass is 30–40 % faster for calls that don't fit 16k (one request instead of 4–6), with the same
  quality within the judges' spread (fewer mix-ups, more left out). It does not make the notes better.
- Memory stays within the limit: Gemma 4 shares its key/value cache across layers and uses sliding-window
  layers, so 32k costs ~0.2 GB more at peak.

## Research: models, prices, techniques (10 Dec 2026)

- **Local, within ~6.4 GB:** no current model is clearly better than Gemma 4 E4B. Qwen3.5-4B/9B (Mar 2026)
  have better long-context scores (9B: LongBench v2 55.2) but scored below Gemma in our 25 Nov round; Ministral 3
  and Phi-4-mini hallucinate a lot (Vectara HHEM 21.7–24.2 %, 23.5 %). No Qwen 3.6+/4 under 15B exists.
  Sources: https://gemma.ai/models/gemma-4/model-card/ ,
  https://huggingface.co/Qwen/Qwen3.5-9B , https://raw.githubusercontent.com/vectara/hallucination-leaderboard/main/README.md
- **Above the limit:** Gemma 4 26B-A4B (MoE, 3.8B active) has 5.2 % on the Vectara leaderboard and needs
  ~13 GB (Q3_K_M) to ~17 GB (Q4_K_M) (https://huggingface.co/bartowski/google_gemma-4-26B-A4B-it-GGUF). Not run:
  Robin (10 Dec) ruled it out as a default, since the people who would need it lack the memory; it may be
  offered as an optional summary model.
- **Quantization:** published mean KL divergence for E4B: Q8_0 0.001, Q6_K 0.006, Q5_K_M 0.016, Q4_K_M 0.057
  (one uploader, https://huggingface.co/BEG19/gemma-4-E4B-it-GGUF); Google claims QAT beats post-training
  quantization without numbers (https://blog.google/innovation-and-ai/technology/developers-tools/quantization-aware-training-gemma-4/).
  Our notes don't show either difference.
- **Gemma 4 prompting:** a real system role (unlike Gemma 1–3), sampling temperature 1.0 / top-p 0.95 /
  top-k 64; no advice on where to put instructions around a long document or on JSON
  (https://gemma.ai/get-started/prompt-formatting/).
- **Techniques:** quotes first, then write (Anthropic,
  https://platform.claude.com/docs/en/test-and-evaluate/strengthen-guardrails/reduce-hallucinations ;
  "Attribute First, then Generate", https://arxiv.org/abs/2403.17104) is the best-supported; R16 measured
  its Gemma form (evidence words) with fewer mix-ups but worse notes. Self-correction without an outside
  checker is weak below ~13B ("Small Language Models Need Strong Verifiers to Self-Correct",
  https://arxiv.org/abs/2404.17140), as R16's check pass found.
- **Prices** per 1M tokens in/out and per summary (15k in, 1k out): Haiku 5.5 ~$0.002, Sonnet 5.5 ~$0.04,
  Opus 5.5 ~$0.08, gpt-6-luna ~$0.002. On Vectara bigger models are not more faithful: Opus 5.5
  9.9 %, Haiku 4.5 9.8 %, gpt-6-sol 6.5 % (https://platform.claude.com/docs/en/about-claude/pricing ,
  https://developers.openai.com/api/docs/pricing).
- **Other notes apps:** a short recap, topic sections, decisions, next steps with an owner and links to
  moments; Google Meet (Apr 2026) gives each decision a status (aligned / needs discussion / disagreed /
  shelved) (https://workspaceupdates.googleblog.com/2026/04/new-ways-to-customize-ai-generated-meeting-notes.html). Sokki's note already has this shape.

## Not done

- The API providers (OpenAI, OpenRouter) on Robin's real calls; Claude Code and Codex cover the same models.
- Three drafts generated in parallel slots of one llama-server (could bring the vote's time close to one
  draft's); a larger local model (memory limit).

## Sources

- Bench: `scripts/summary-quality/` (`run.sh`, `drafts.py`, `vote.py`, `ablate.py`, `cli.sh`, `make_judge.py`,
  `judge_cli.sh`, `score_judge.py`, `prompt-*.txt`), `scripts/r16-summaries/sumbench` (now with
  `PROMPT_FILE`, `CTX`, Codex).
- Outputs and verdicts (private): `$SOKKI_EVALS/runs/summary-quality/` (`out/`, `drafts/`, `stats.jsonl`,
  `judge/`, `judge2/`, `judge3/`, pooled `jR/`).
- Data: `r16-summaries`, `summary-citations-made-up` (`docs/evals.md`).
