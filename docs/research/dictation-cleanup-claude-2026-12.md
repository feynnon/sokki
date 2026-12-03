# Dictation cleanup with Claude: Haiku vs Sonnet vs Gemma

3 Dec 2026, on Robin's Mac (M1 Pro). Numbers and dictation ids only; the dictations and the
cleaned texts are private and not in this repo. Per-dictation numbers:
`data/cleanup_claude_2026-12.json`.

**Task (Robin, 3 Dec 2026):** Sokki will offer Claude, through the person's own Claude Code CLI,
as the dictation cleanup model instead of the on-device Gemma 4 E4B ("Kannst du noch ne Research
zur Qualität zwischen Haiku und Sonnet machen?"). Measure the cleanup quality of Claude Haiku and
Claude Sonnet, with Gemma 4 E4B (what ships today) as the baseline.

## Short version

- **Sonnet is the better cleanup model, and on real dictations also the faster one.**
  - Sonnet changed no meaning and lost no content in 30 cleanups (15 dictations × 2 runs).
  - Haiku changed, lost or added content in 5 of 15 dictations, the same ones in both runs. In
    one of them, a dictation that asks for research, it answered the request instead of cleaning
    it, in both runs.
- **Mean scores:** Sonnet 3.55, Haiku 3.33, Gemma 2.75 (of 5). Sonnet minus Haiku: +0.22,
  bootstrap 95 % CI −0.33 to +0.82. Without the answered dictation the means are close
  (3.55 vs 3.50). What separates the two is meaning errors, not the mean score.
- **Haiku 5.5 thinks before it answers on most longer dictations**, and some short ones too:
  17 of 30 calls, 400–2,500 thinking tokens. That makes it slower than Sonnet: median 4.4 s
  against 2.8 s per whole dictation, p90 13.8 s against 6.4 s. It also thought on a 30-word
  dictation (3.9 s), so the warm-process step times measured on made-up text (Haiku 1.15 s,
  `dictation-2s-2026-12.md`) won't hold for real dictations when Haiku thinks.
  - Sonnet thought in 1 of 30 calls.
  - `--effort low`, `alwaysThinkingEnabled: false` and `MAX_THINKING_TOKENS=0` did not stop
    Haiku's thinking (one probe each, 780–1,000 thinking tokens).
- **Both Claude models fix about twice as many misheard words as Gemma**: 23–25 against 12 per
  15 dictations, of the ~37 the ideals fix.
  - Gemma changed or lost content in 8 of 15 dictations.
  - Sonnet stays closest to the speaker's words, so it leaves more fillers than Haiku (26 against
    19 per 15 dictations; Gemma 28).
- **Layout:** Sonnet 4.17, Haiku 4.03, Gemma 3.55. Both Claude models make more list items than
  the ideals (14–19 against 5) and than Gemma (8–10). Robin prefers too many bullets to too few.

## Set and sample

- Set `dictation-cleanup-2026-11-24` (`docs/evals.md`), the fixed sample of **15 dictations with
  a hand-written ideal correction** (`ideal_corrections.json`; 8 phone, 7 Mac, 30–484 words).
  - The other 23 dictations of the set have no ideal, so they were not used.
  - Short ≤ 60 words: 6 dictations. Long: 9.
- Prompt "v4" (`crates/sokki-engine/src/cleanup.rs` `PROMPT`; checked byte-identical to the
  24 Nov run's v4).
  - Dictionary: the 12 terms of the 24 Nov runs. Today's `custom_words` (1 term) is in that list,
    so all three models got the same dictionary.
- **Whole dictation in one call per model** (`user_message` with nothing committed = the raw
  text). The app cleans in ~30-word live pieces plus a last step; this compares the models, not
  the app's piece logic.

## Method

- **Claude:** Claude Code 2.1.332, `claude -p --output-format json --model haiku|sonnet --tools ""
  --strict-mcp-config --setting-sources "" --settings '{"disableAllHooks":true}'
  --no-session-persistence --disable-slash-commands --system-prompt <v4>`.
  - Text on stdin, run from an empty temp dir, with the `CLAUDECODE`/`CLAUDE_CODE_*` variables
    removed. Models: claude-haiku-5-5 and claude-sonnet-5-5.
  - 2 runs each; at most 3 calls in parallel; no temperature set.
  - Times are wall time of the whole `claude -p` call, CLI start included (~1 s).
- **Gemma 4 E4B:** the shipped setup's existing outputs from 24 Nov, prompt v4: Sokki's
  llama-server, Q4_K_M, MTP, the model card's sampling.
  - Set 1: whole text (`corr/lc_mtp_full.json`).
  - Set 2: live 60-word pieces, as Sokki shipped then (`corr/lc_mtp_live.json`).
  - Gemma times are from that run, on a busy Mac (pessimistic).
- **Judge:** Claude Opus 5.5 via `claude -p`, no tools, blind.
  - Two sets: set 1 is Gemma whole text, Haiku run 1 and Sonnet run 1. Set 2 is Gemma live,
    Haiku run 2 and Sonnet run 2.
  - Per dictation the three versions were shuffled into A/B/C (seeded), with the transcript, the
    ideal and the ideal's unsure spots. A second pass had the order reversed.
  - Per version the judge counted: meaning changed, content lost, content added, fillers or
    repetitions left, misheard words fixed, missed and introduced. It scored cleanup, layout and
    overall from 1 to 5, using the 24 Nov rubric plus counts, with "more bullets rather than
    fewer".
  - 60 judge calls, no failures. Each number below is the mean of the two passes.
- **Judge-free check:** word edit distance to the ideal (`score_corr.py` of the 24 Nov round).

## Results (15 dictations, means over both sets and both passes)

Counts are per 15 dictations (one run), averaged over the two runs and two passes.

| | Gemma 4 E4B | Claude Haiku | Claude Sonnet |
|---|---|---|---|
| **Overall (1–5)** | 2.75 | 3.33 | **3.55** |
| Overall, without the dictation Haiku answered | 2.71 | 3.50 | 3.55 |
| Cleanup (1–5) | 2.67 | 3.35 | 3.17 |
| Layout (1–5) | 3.55 | 4.03 | 4.17 |
| Meaning changed | 4.5 | 5.8 | **0** |
| Content lost | 5.8 | 5.8 | **0** |
| Content added | 0.2 | 11.0 (0.5 without the answered dictation) | 0.2 |
| Dictations with any of these three | 8 of 15 | 5 of 15 | 0 of 15 |
| Answered the dictation instead of cleaning it | 0 | 1 dictation, both runs | 0 |
| Fillers/repetitions left | 28.5 | 18.8 | 26.0 |
| Misheard words fixed / missed | 11.8 / 25.2 | 22.8 / 12.2 | 25.2 / 12.0 |
| Wrong words introduced | 5.2 | 4.5 | 0.5 |
| Edit distance to the ideal (raw transcript: 0.267) | 0.228 / 0.224 | 0.41 / 0.44 (0.217 / 0.203 without the answered one) | **0.203 / 0.198** |
| List items (ideals: 5) | 8 / 10 | 19 / 16 | 14 / 17 |
| Better than Gemma, per dictation (overall) | – | 12 of 15 (worse 3) | 10 of 15 (worse 2) |
| Haiku vs Sonnet, per dictation (overall) | – | better in 7 | better in 7 (1 tie) |

**Speed and tokens per whole dictation** (`claude -p` with CLI start; Gemma on 24 Nov, busy Mac):

| | Gemma 4 E4B | Claude Haiku | Claude Sonnet |
|---|---|---|---|
| Median | 2.6 s | 4.4 s | **2.8 s** |
| p90 | 7.9 s | 13.8 s | **6.4 s** |
| Short ≤ 60 words, median | 1.1 s | 3.0 s | 2.5 s |
| Long, median / p90 | 3.3 / 10.6 s | 6.4 / 15.2 s | 3.8 / 8.2 s |
| 484 words | 14.4 s | 13.7–14.6 s | 8.2 s |
| Output tokens, median / mean | 118 / 174 | 640 / 1,081 | 209 / 348 |
| Calls that thought (thinking tokens) | – | 17 of 30 (mean 699) | 1 of 30 (mean 24) |

The warm step times for the app (one ~64-word last step on made-up text, process started with
the recording) are in `dictation-2s-2026-12.md`: Haiku 1.15 s, Sonnet 1.23–1.45 s, Gemma
2.5–2.8 s. Those are without thinking; the real dictations here made Haiku think in more than
half the calls.

**By length** (overall; meaning changed + lost + added per 15-dictation run):

| | Gemma | Haiku | Sonnet |
|---|---|---|---|
| Short ≤ 60 words (6), overall | 2.96 | 3.75 | **4.00** |
| Short, meaning/lost/added | 2.8 | 1.0 | **0** |
| Long (9), overall | 2.61 | 3.06 | **3.25** |
| Long, meaning/lost/added | 7.7 | 21.6 (6.1 without the answered dictation) | **0.2** |

## Judge checks and limits

- **Position bias:** the overall score means by position were A 3.17, B 3.40, C 3.07 (the middle
  is favoured a little).
  - The reversed pass moves A and C and leaves B in the middle. Per model, the two passes differ
    by at most 0.1 (Gemma 2.80/2.70, Haiku 3.30/3.37, Sonnet 3.57/3.53), so the ranking is not a
    position effect.
  - The two passes gave the same overall score in 68 of 90 ratings; mean difference 0.24.
- **A Claude judge rates Claude outputs.** It could favour Claude's style over Gemma's. But it
  found 6.6 meaning or loss errors per run in Haiku's outputs outside the answered dictation, so
  it does not wave Claude through. Haiku's errors
  were named the same way in both passes. The judge-free edit distance gives the same order:
  Sonnet closest, then Haiku without the answered dictation, then Gemma.
- 15 dictations, one speaker (German, a few English). The Haiku–Sonnet difference in the mean
  score is not significant. The difference in meaning errors (0 against 5 dictations, the same
  in both runs) is the robust finding.
- Gemma's outputs are from 24 Nov, Claude's from today; the prompt and the dictionary are the
  same.
- Not measured: Claude in the app's live pieces (the context message, the open paragraph), and
  Opus as the cleanup model.

## Sources

- Runs (private, texts included): `$SOKKI_EVALS/runs/cleanup-claude/2026-12-03/`.
  - Scripts: `run_clean.py`, `judge.py`, `analyse.py`, `distance.py`.
  - Data: `claude_runs.json`, `judge_runs.json`, `key.json`, `summary.json`, `distance.json`.
- Gemma outputs: `$SOKKI_EVALS/dictation-cleanup-2026-11-24/data/corr/lc_mtp_full.json`,
  `lc_mtp_live.json` (24 Nov, `dictation-formatting-and-cleanup-2026-11.md`).
- Warm-process step times: `dictation-2s-2026-12.md`.
