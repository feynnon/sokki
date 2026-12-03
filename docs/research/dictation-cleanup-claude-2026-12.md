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

## Parallel last step (3 Dec)

**Task (Robin, 3 Dec 2026):** with Claude Sonnet as the cleanup, finish the last step sooner by
splitting it into 2–3 parts sent to Claude at the same time, then joining the replies. Measure
whether the split and join hurt quality against one call for the same text.

### Short version

- **For a last step of ~64 words the split saves almost nothing: 0.16 s** (median, warm
  processes as in the app: 1.95 → 1.80 s; faster in 28 of 33 runs). Sonnet's fixed latency
  dominates; halving the reply (149 → 87 tokens for the largest group) saves little.
- **It pays for longer last steps:** ~100 words 2.44 → 1.94 s (−0.51 s, 12 of 12 faster);
  ~150 words 3.22 → 2.11 s (−1.21 s, 8 of 8). Timing only; quality was judged at ~64 words.
- **Quality at ~64 words is about the same.** The judge preferred one call in 7 of 22 pairs, the
  split in 6, tie 8, split verdict 1. No content lost or added, no context repeated, and no
  broken or doubled sentence at a join in any split output.
- **What the join costs: paragraph breaks.** The join merges the two prose paragraphs at every
  cut (24 of 24 joins). One call put a paragraph break at that point in 4 of 24 (2 dictations).
  Layout problems: 7 split against 3 one-call (per 22 pairs). A small last group (10–11 words,
  2 dictations) left a trailing filler or lost its own paragraph; one call won all 8 judgements
  there.
- **Letting Claude mark a new paragraph is worse.** Variant: each later group may start its
  reply with "¶", and the join keeps that group separate. Claude set the mark at 12 of 24
  joins, where one call had a break at 4. One call won 20 judgements to 10 (14 ties); layout
  problems 12.5 against 3.

### Set and method

- Set `dictation-cleanup-2026-11-24`: the 15 dictations with an ideal correction, of those the
  12 with ≥ 40 words (phone23, phone56, phone93, phone22, phone88, phone91, mac34, mac45, mac50,
  mac43, mac24, mac59). 11 were split; phone56 (sentences too long) stayed one group.
- Prompt v4 and the 12-term dictionary, as above. Messages exactly as `user_message` in
  `cleanup.rs` (the last 800 characters of `committed`, same wording). Claude Sonnet
  (claude-sonnet-5-5), Claude Code 2.1.332, the flags above, no temperature, ≤ 3 calls at once.
- **Last step:** the last ~64 words of the raw transcript, cut at the sentence start closest
  to word n−64. Head = everything before; `committed` = Sonnet's cleanup of the head in one
  call (not cut from the whole-dictation outputs). 6 of 12 dictations have no head (≤ 85 words):
  their whole text is the last step.
- **A:** one call, `user_message(tail, committed)`.
- **B:** the tail's sentences (cut after . ! ? … and whitespace, not after a digit or "."),
  grouped in order until a group has ≥ 25 words; a last group under 10 words joins the one
  before; at most 3 groups (else target ⌈words/3⌉). Groups had 10–59 words; 10 dictations got
  2 groups, mac50 3. Group 0 with `committed` as context; group k with `committed`, a blank line
  and the raw groups before it. All groups sent at once. Join: replies split at blank lines; the
  last paragraph of group k and the first of group k+1 become one paragraph when both are prose
  (no line starting with "- ", "* " or "1. "), else they stay separate.
- **Times:**
  - `claude -p` per call (CLI start included), 2 runs per dictation, A and B alternating first.
  - Warm: as the app's `cli_llm::Waiting`. One Claude Code process per request, started 4 s
    ahead with `--input-format stream-json`; time from sending to its exit. 3 runs per
    dictation; B's processes all sent at once.
  - Longer last steps (~100 and ~150 words; the dictations with ≥ 120 or ≥ 170 words) were
    timed warm, 2 runs each.
- **Judge:** Claude Opus 5.5 via `claude -p`, no tools, blind, pairwise. It saw the cleaned
  context, the raw last step and the two cleaned versions as X/Y (seeded random order), and was
  told that a version may have been made in pieces. Two passes with X/Y swapped, 2 runs: 48
  judgements, none failed. It counted per version: meaning changed, content lost, content added,
  context repeated, fillers left, broken/doubled/wrongly merged or split sentences, and layout
  problems. It scored overall (1–5) and named the better version or a tie.
- **Judge-free:** word edit distance to the ideal's matching end. Word alignment of transcript
  and ideal (Levenshtein backtrace) maps the cut into the ideal.

### Results (~64-word last step, 11 split dictations × 2 runs)

| | A: one call | B: split + join |
|---|---|---|
| Better (44 judgements) | 15 | 13 (tie 16) |
| Better, both passes agree (22 pairs) | 7 | 6 (tie 8, split 1) |
| Overall (1–5) | 4.39 | 4.50 |
| Meaning changed | 1 | 0 |
| Content lost / added | 0 / 0 | 0 / 0 |
| Context repeated | 0 | 0 |
| Fillers left | 4 | 6 |
| Broken, doubled or wrongly merged sentence | 2.5 | 0 |
| Layout problems | 3 | 7 |
| Edit distance to the ideal's end (raw: 0.264) | 0.201 | 0.195 |
| Time, `claude -p`, median / p90 | 2.59 / 2.97 s | 2.24 / 2.66 s |
| Time, warm process, median / p90 | 1.95 / 2.14 s | 1.80 / 2.04 s |
| Output tokens, median (B: largest group) | 149 | 87 |
| Requests for the last step | 1 | 2–3 |

Counts are per 22 pairs, mean of the two passes. The 2.5 broken sentences in A are a
sentence split or fragment left by the model, not a join. Position check: X preferred 13
times, Y 15.

- **Joins (24):** 24 of 24 prose to prose, so all were merged. No group reply ended in "…" and
  none started in lower case.
  - One call had a paragraph break at the same point in 4 of 24 (phone93 and mac43, both runs).
    The judge flagged those, and a filler left in a 10-word group (mac34), as B's main problems.
  - Where B won (phone88, phone91, mac24), it repaired a garbled sentence better or left fewer
    fillers than A. That looks like run-to-run variance, not an effect of the split.
- **Group 0 is the slowest** in 24 of 33 warm runs (median 1.76 s against 1.56 s for the
  others): the first group is usually the largest. Balanced groups would cut the largest one.

**Longer last steps** (warm, timing only):

| Last step | Dictations × runs | A median / p90 | B median / p90 | Saved, median | A tokens / B largest |
|---|---|---|---|---|---|
| ~64 words | 11 × 3 | 1.95 / 2.14 s | 1.80 / 2.04 s | 0.16 s | 149 / 87 |
| ~100 words (89–110) | 6 × 2 | 2.44 / 2.57 s | 1.94 / 2.00 s | 0.51 s | 251 / 101 |
| ~150 words (138–161) | 4 × 2 | 3.22 / 3.58 s | 2.11 / 2.28 s | 1.21 s | 394 / 157 |

### Verdict and join rule

- **Split only long last steps.** Below ~90 words the gain is ≤ 0.2 s for 2–3× the requests
  (they count against the plan's limits) and more layout problems. From ~100 words it saves
  0.5–1.2 s.
  - The threshold between 64 and 100 words was not measured.
  - Quality at 100–150 words was not judged.
- **Keep the prose + prose merge.** It never broke or doubled a sentence. It lost a paragraph
  break at 4 of 24 joins, and letting Claude mark paragraphs ("¶") was clearly worse.
- **A last group under ~15 words** gave worse results in both cases seen (10 and 11 words). One
  real case, so per "As few rules as possible" the 10-word rule stays until more show up.
- 11 dictations, one speaker, one judge model (Claude rating Claude). Same limits as above.

### Sources

- Runs (private, texts included): `$SOKKI_EVALS/runs/cleanup-claude/2026-12-03-parallel/`.
  - Scripts: `run_parallel.py` (A/B, `claude -p`), `timing_warm.py`, `timing_long.py` (warm),
    `run_marker.py` (¶ variant), `judge.py`, `judge_marker.py`, `joins.py`, `analyse.py`.
  - Data: `runs.json`, `timing_warm.json`, `timing_long_100.json`, `timing_long_150.json`,
    `runs_marker.json`, `judge_runs.json`, `judge_marker_runs.json`, `joins.json`,
    `summary.json`.
