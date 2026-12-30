# The word judge as a small local model: rescoring, distillation, live fixes (25–26 Dec 2026)

**Task.** Robin, 25 Dec 2026: "I'd love to do this kind of finetuning! Amazing use-case!" and
"Could we pick a really fast model, so that we can ALSO let the LLM do the corrections of the
typed words in realtime, while typing, potentially?" The word judge
(`llm-word-judge-2026-11.md`) needs Claude Code and 2–3 s a call; the built-in Gemma 4 E4B
harms 26 % of real words. Three questions:

0. Without training: keep the typo model's candidates (`crates/sokki-typos`) but let a small
   pretrained language model pick among them by reading the whole sentence. How much does
   context alone give?
1. Distillation: teach an open model Sokki can ship (Qwen3.5-0.8B, Gemma 4 E4B) Claude Opus's
   verdicts with LoRA on this Mac. Close to Sonnet, harmful fixes ≤ 1 %, offline?
2. Live: can a language model fix the last word at the space bar, by scoring candidates rather
   than generating text, inside the time before the next keys?

Numbers only; examples are made up. Nothing here is in the app.

## Short version

- **Context alone helps, but mostly as a second opinion.** Qwen3.5-0.8B-Base, untrained, read
  the sentence around each typo the typo model wants to fix. Used as a veto (a fix goes through
  only if the language model agrees), it halves the right words Sokki changes on Robin's
  typing (typing-truth 148 → 57, 47k-word set 47 → 27) and drops wrong fixes by a third, for
  7–27 fewer right fixes. Used as the decider, with the whole sentence, it fixes more: +4 to +8
  points (47k set 290 → 321 of 375, typing-truth 3,560 → 3,743, English sets +6.8 / +7.0
  points), with barely fewer right words changed (148 → 144, 47 → 45) and more typos turned
  into another wrong word on the English sets. (Measured twice more on 26 Dec after two
  reviews: the earlier runs' candidate pools differed from what the shipped model rescores;
  the conclusions held.)
- **Live scoring is fast enough.** With the text before the word already in the model's cache,
  scoring the median 6 candidates at the space takes 26 ms (p90 32 ms) on the M1 Pro, 2.1 GB.
  Keeping the cache current costs 21 ms per three new tokens while typing. The budget is one
  key interval: ~230 ms at an average 52 words a minute, ~100 ms for the fastest typists; Sokki's
  fix takes 40 ms today (median, p90 56 ms).
- **Distillation, first try: not good enough.** LoRA on Opus's verdicts (704 examples a half,
  graded on the other half) taught Qwen3.5-0.8B to tell typos from words much better (AUC 0.53 →
  0.77) and Gemma 4 E4B to pick the right fix more often (250 of 344 when it must fix), but as
  judges they fix only 12–16 % of typos right and leave most as "unsure", at 1.5–3 % harmed
  real words (Opus: 98.5 % and 0.5 %). Gemma also needed 7.6 GB. More (made-up) training data and a split job are the next
  step; the Claude Code judge stays.
- **Untrained, a small model is no judge.** Qwen3.5-0.8B (instruct), asked per word with the
  spell checker's suggestions: 36 % of real words harmed, 43 % of typos fixed right.

## Step 0: the typo model's candidates, picked by a language model

### How

- `sokki-typos cands` (new, measurement only): for each typed word the candidates the typo
  model's main loop competes with: the typed word itself, the umlaut form when two or more
  umlauts are missing, every word one slip away that is common enough (or the user's own), and
  only if none of these, common words two slips away; at most 10, the best by the old score.
  Each with log10 P(typed | word) (the slip model) and log10 P(word | previous word) (the pair
  table). A word a dictionary or the user's history knows as typed gets no candidates: it is
  never changed, as before. A word German builds (a compound, a verb form) gets candidates only
  where a rule doubts it: the web writes it as a typo, it is one slip from a much commoner word,
  or only its doubled-letter forms (then only those). Tests: `crates/sokki-typos/tests/fixes.rs`
  `candidates_*`.
- `scripts/word-judge/rescore.py`: each candidate gets ln P(candidate, then a word end | text
  before) from the language model, + `lam` × the slip score + `mu` × the pair score (both in
  natural log). "Word end" is the probability that the next token starts with a space or a mark,
  so "chan" doesn't win as the start of "chance" (with the rest of the sentence, its first
  token already says so; the word-end term then counts only where nothing follows). Live (`--live`): only the text before the word
  (up to 400 characters), as at the space bar. Full: the rest of the sentence too, as the
  background judge sees it. A word the typo model fixed by another rule (umlauts, ß, compounds,
  the last-letter rule after an unsure main loop,
  a slip across the space) keeps that fix: any fix that isn't the main loop's pick.
- Two ways to use it: **decide** (the best candidate replaces the typed word when it beats it by
  `delta`) and **veto** (only the typo model's own fixes, and only where the language model's
  best is the same word).
- Settings picked on one half of each set (hash of the word's id), reported on the other:
  `lam`, `delta`, `mu` maximise right fixes − 3 × right words changed − wrong fixes over the
  four sets. Picked: decide `lam` 1.5, `mu` 0.5, `delta` 2.0; veto `lam` 0.75, `mu` 0.5,
  `delta` 6.0 (live and whole sentence alike).
- The same words as the shipped model: `candidates` takes `correction`'s gates (mixed case such
  as iPhone, irgend- forms, Shift slips, known words, as above), drops web typos as
  `correction` does, and gives the typed word `correction`'s OOV score; `rescore.py` reads words
  as `Typos::fixes` does (a word with an apostrophe is not scored) and leaves out both words of
  a fix across the space, in the baseline and the rescoring alike.
- Model: Qwen/Qwen3.5-0.8B-Base (Apache 2.0, bf16, mlx-lm 0.32.2), M1 Pro 32 GB, build-slot.
  50–95 ms a word unbatched without a cache (the eval run, not the live path).

### Sets

The sets of `autocorrect-baseline-2026-12.md` with today's model (all its rules on), plus the
crates/sokki-typos set:

| Set                                                                         | Typos | Right words | Words the LM rescores |
| --------------------------------------------------------------------------- | ----- | ----------- | --------------------- |
| typing37k (public, English phone typing; sample seed 1210, QWERTY)          | 5,000 | 5,000       | 2,765                 |
| 136m (public, English physical keyboards; same)                             | 5,000 | 5,000       | 3,015                 |
| typing-truth (private, the maintainer's typing to 22 Dec, truth by Claude)  | 4,486 | 170,023     | 5,900                 |
| maintainer (private: `maintainer-typing` texts, 47k words, its typo labels) | 375   | 45,679      | 1,561                 |

typing-truth has grown since 10 Dec (2,843 slips then). The maintainer set counts what
`rescore.py` sees with the Rust model (290 of 375 fixed right today, 77 %); the 75.5 % in
`crates/sokki-typos/src/lib.rs` is the older Python twin's count.

The ceiling: the meant word is among the candidates for 2,499 of 5,000 typos (typing37k),
2,783 (136m), 1,716 of 4,486 (typing-truth; most of its slips are fixed by other rules or are
real words), 330 of 375 (maintainer).

### Results, whole sets (fixed right / fixed to another wrong word / right words changed)

|                              | typing37k           | 136m                | typing-truth            | maintainer (47k)     |
| ---------------------------- | ------------------- | ------------------- | ----------------------- | -------------------- |
| Typo model today             | 1,918 / 81 / 2      | 2,175 / 84 / 2      | 3,560 / 29 / 148        | 290 / 3 / 47         |
| + LM decides, live           | 2,209 / 138 / 0     | 2,488 / 144 / 1     | 3,709 / 56 / 141        | 318 / 4 / 41         |
| + LM decides, whole sentence | **2,256** / 106 / 0 | **2,526** / 115 / 1 | **3,743** / 42 / 144    | **321** / 3 / 45     |
| + LM veto, live              | 1,891 / 63 / 0      | 2,153 / 60 / 1      | 3,536 / 19 / 65         | 285 / 1 / 27         |
| + LM veto, whole sentence    | 1,897 / **56** / 0  | 2,149 / **53** / 0  | 3,535 / **18** / **57** | 283 / **1** / **27** |

Test halves only (the settings never saw them), whole sentence:

|                                                       | typing37k      | 136m           | typing-truth    | maintainer   |
| ----------------------------------------------------- | -------------- | -------------- | --------------- | ------------ |
| Typos                                                 | 2,535          | 2,521          | 2,275           | 168          |
| Typo model today: right / wrong / right words changed | 959 / 35 / 2   | 1,088 / 46 / 2 | 1,814 / 12 / 80 | 126 / 1 / 23 |
| LM decides                                            | 1,118 / 52 / 0 | 1,278 / 63 / 1 | 1,890 / 22 / 65 | 138 / 1 / 24 |
| LM veto                                               | 947 / 22 / 0   | 1,079 / 25 / 0 | 1,803 / 9 / 31  | 121 / 1 / 15 |

What it means: the language model knows which of two real words fits the sentence (English
sets: has/had, then/than one slip away), which the pair table can't, so as decider it fixes
more. But it also likes a common word over a rare right one, so as decider it lowers the
changed right words only a little (on the maintainer's test half it even rose by one: 23 → 24). As a veto it is clearly better: most of the typo model's harmful changes
(names, tech words, German chat forms) don't fit the sentence for the language model either.

Earlier, 20 Nov 2026 (`mobile/keyboard/tools/score_small_lm.py`, its output
`~/sokki-typing-data/scores-small-lm.txt`, not written up then): SmolLM2-135M/360M
(English-only) as the context scorer helped English (+4–5 points) and hurt German (−8 points on
the maintainer's German sentences). Qwen3.5 is multilingual and doesn't lose on German here.

## Step 1: distillation with LoRA

### How

- Teacher: Opus's verdicts of 30 Nov for all 1,564 flagged words (no new Claude calls). The
  student learns Opus's answer; it is graded against Robin's labels, like Claude.
- One example per word: the paragraph with the word marked «», the Mac spell checker's first
  five suggestions, and one answer line ("typo: Zeit", "new word: Quorbit", "misspelling: …",
  "unsure").
- Halves: the 878 paragraphs split in two by `sha1(section id)`; the model trained on half A
  judges half B and the other way round, so every word gets a verdict from a model that never
  saw it or its paragraph. A tenth of each half (78 words) is kept out of training to watch the
  loss and to set the thresholds below. 704 training examples per half.
- LoRA (mlx-lm 0.32.2): rank 16, scale 20, dropout 0.05, on q/k/v/o and the MLP of the last
  layers; only the answer's tokens count in the loss. Qwen3.5-0.8B (instruct, bf16): 16 layers,
  batch 4, 600 steps (~3.4 passes), learning rate 1e-4. Gemma 4 E4B (instruct, 4-bit): 8 layers,
  batch 2, 500 steps (~1.4 passes).
- Verdicts by scores, not free text: a first try took the greedy answer, and the trained Qwen
  said "typo" for all 782 words of a half (its most common answer). Now each word gets the
  log-probability of the four answers' first words; offsets for "new word" and "unsure" are set
  on the validation tenth against Opus (a fix of an Opus "new word" counts −3, a wrong fix and a
  "new word" for an Opus typo −1, an agreeing answer +1). The fix itself is
  the model's greedy continuation of "typo:". Run files: `runs/llm-word-judge/<model>-lora.jsonl`,
  scored by `score.py` like the Claude runs.
- The word is marked where it stands on its own in the paragraph (whole-word match). The first
  runs marked the last substring match, wrong for 8 of 1,564 words; the Qwen LoRA judged again
  with the fix (same adapters) gave the same numbers below, so the untrained and the Gemma runs
  were not repeated (Gemma needs 7.6 GB, over the 6.4 GB budget). Teacher and validation are
  keyed by paragraph and word (no word occurs twice, so this changed nothing).

### Results (Robin's labels: 198 real words, 344 typos; case-only words left out)

|                                             | Qwen 0.8B untrained | Qwen 0.8B LoRA                      | Gemma E4B LoRA | Sonnet       | Opus         |
| ------------------------------------------- | ------------------- | ----------------------------------- | -------------- | ------------ | ------------ |
| typos fixed to the meant word               | 2 (0.6 %)           | **55 (16.0 %)**                     | 41 (11.9 %)    | 334 (97.1 %) | 339 (98.5 %) |
| typos fixed to another word                 | 1                   | 20 (5.8 %)                          | 4 (1.2 %)      | 2            | 3            |
| typos added to the Wörterbuch               | 0                   | 11 (3 %)                            | 62 (18 %)      | 0            | 0            |
| typos left                                  | 341                 | 258                                 | 237            | 8            | 2            |
| real words changed against the label        | 0                   | 6 (3.0 %)                           | 3 (1.5 %)      | 8 (4.0 %)    | 11 (5.6 %)   |
| real words added to the Wörterbuch          | 0                   | 40 (20 %)                           | 55 (28 %)      | 176 (89 %)   | 176 (89 %)   |
| typo vs word told apart (AUC, 0.5 = chance) | 0.53                | **0.77**                            | 0.65           | –            | –            |
| typo fixed right if the model must fix      | 146 of 344          | 191                                 | **250**        | –            | –            |
| per word, M1 Pro                            | 0.36 s              | 0.38 s (scores) / 0.68 s (with fix) | 2.6 s / 3.5 s  | 2.4 s / call | 3.3 s / call |
| memory (peak)                               | 4.8 GB              | 5.1 GB                              | **7.6 GB**     | cloud        | cloud        |

(Greedy answers, before the scores: the untrained Qwen 36 % of real words harmed, 43 % of typos
fixed right; the trained one "typo" for every word. Thresholds tuned with no cost for a typo
learnt as a word, as first run: Qwen LoRA 21 fixed / 70 into the Wörterbuch / 2 harmed, Gemma
36 / 152 / 2; the fifth review counted that cost like a wrong fix, giving the table.)

Training cost: no money; Qwen ~48 min a half (2,996 s and 2,880 s), Gemma ~24 min a half
(1,470 s and 1,451 s; Qwen3.5's linear-attention layers train slowly in MLX), adapters 16 MB
(Qwen) and 24 MB (Gemma) each. A rented GPU wasn't needed.

What it means: **not good enough, neither model.** Both learnt something (Qwen tells typos from
words much better than before, Gemma picks the right fix far more often), but no threshold
gives both few harmful fixes and many right fixes: with typos learnt as words counted as bad,
the tuned judges leave about three quarters of the typos as "unsure" and still harm 1.5–3 % of
real words; counted as free, up to 44 % of the typos go into the Wörterbuch, where a typo
repeats every time, like a harmful fix. 704 examples a half are too few for a small model to learn what Opus knows about German
and English words. Gemma at 7.6 GB is also over the 6.4 GB budget.

What would likely help (not run): many more examples, mostly made up from Robin's correct words
(a slip copied from a real one, label known) plus Opus on the journal's new flagged words; a
split job: the student only decides typo or word, the fix comes from the typo model's
candidates ranked as in step 0 (Gemma forced to fix gets 250 of 344, step 0's candidates hold
the meant word for 330 of 375 on the 47k set); more steps on Gemma (500 was ~1.4 passes).

## Part 2: a live fix at the space bar

### The budget

The fix has to land before the user's next keys go far. Sokki logs no times between keys
(`autocorrect_fixes.jsonl` has the fix's own time, the journal only when an entry opened and was
written), so:

- Sokki's fix today, space to replaced word: median 40 ms, p90 56 ms, p99 77 ms (1,951 fixes in
  `autocorrect_fixes.jsonl`, Robin's Mac, to 25 Dec).
- Robin's journal: typed characters over the time the entry was open, entries of 40+ typed
  characters (4,531): median 5.0, p90 6.6 characters a second (pauses included, so his bursts
  are faster).
- 136M Keystrokes (Dhakal et al., CHI 2018): average 52 words a minute (~4.3 characters a
  second, ~230 ms a key), fastest 120 (~100 ms a key).
- So the language model has ~100 ms after the space for the fastest typing, ~200 ms for
  Robin's usual pace, on top of today's 40 ms.

### Measured (`scripts/word-judge/latency.py`, 300 real words with candidates, M1 Pro)

Qwen3.5-0.8B-Base, bf16, mlx-lm 0.32.2, one process at 2.1 GB:

| Step                                                                          | Median      | p90         | Max   |
| ----------------------------------------------------------------------------- | ----------- | ----------- | ----- |
| While typing: 3 new tokens into the cache                                     | 21.3 ms     | 21.6 ms     | 22 ms |
| At the space: score the candidates (median 6) as one batch on the cached text | **26.3 ms** | **31.6 ms** | 47 ms |
| Read up to 400 characters from nothing (a new field), less the last 3 tokens  | 24 ms       | 64 ms       | 72 ms |

So scoring fits easily: 26 ms at the space, against a budget of 100–200 ms. Generating doesn't
(Müsli 0.8B: ~550 ms for 14 words; the untrained judge below: 168 ms a word for 5–10 tokens).
The cost that matters is keeping the cache warm while typing: ~21 ms of GPU every few keys, all
day, and 2 GB of memory. The phone needs a far smaller model (distilled BERT taggers, 11–32 ms
on a Pixel 3a: `research_notes/Fast dictation cleanup on phones/tagging_and_edit_models.md`);
not measured on a phone here.

## Untrained judge, greedy (first baseline for step 1)

Qwen3.5-0.8B (instruct, bf16), the step-1 prompt (the word marked in its paragraph and the Mac
spell checker's suggestions; one line back), greedy, every flagged word:
`distill.py base mlx-community/Qwen3.5-0.8B-MLX-bf16`, scored by `score.py` against Robin's
labels (case-only words left out):

|                                         | Qwen 0.8B untrained | Sonnet       | Opus         |
| --------------------------------------- | ------------------- | ------------ | ------------ |
| typos fixed to the meant word           | 147 (42.7 %)        | 334 (97.1 %) | 339 (98.5 %) |
| typos fixed to another word             | 78 (22.7 %)         | 2            | 3            |
| typos added to the Wörterbuch           | 0                   | 0            | 0            |
| real words changed against the label    | 71 (35.9 %)         | 8 (4.0 %)    | 11 (5.6 %)   |
| … harmful after the hand check (30 Nov) | –                   | 1 (0.5 %)    | 1 (0.5 %)    |
| per word (call), median                 | 168 ms              | 2.4 s / call | 3.3 s / call |

It never says "new word": it has to learn the task.

## Known limits (from three reviews, 26 Dec)

What the measurements above don't cover, for whoever builds on them:

- Step 1's validation tenth is cut per word, not per paragraph: a validation word may share
  its paragraph with trained words, so the thresholds were set on slightly familiar text and
  may be a little optimistic. A per-paragraph cut needs new training runs.
- A "misspelling" verdict takes its spelling from the model's continuation of "typo:", not of
  "misspelling:" (one generated fix per word).
- `candidates` spells a word as the dictionary's first form; `correction` may write the
  sentence language's form (chance, not Chance). The counts ignore case, so they don't show
  it; the written word could differ in case.
- The live "score" time includes copying the cache once per candidate (`mx.repeat`), so it is
  an upper bound for a shared-prefix batch. Measured for Qwen only; Gemma's sliding-window
  cache is untested there.
- A fix counts as the main loop's when it is the loop's pick (`cands` prints it: best slip +
  pair score, ties as `correction` breaks them). Where another rule (ß, last letter) gives the
  very word the loop would pick, the language model may still overrule it.
- A "misspelling" answer has no offset of its own (only "new word" and "unsure" are tuned); it
  is rarely chosen, and `score.py` treats it as a fix like "typo".
- `sokki-typos cands` unwraps its I/O like the binary's other measurement modes (a dev tool,
  not in the app).
- `cands` sees the same context as `fixes`: the last three words, no next word.
- The text before a word ends in one plain space for the language model: a tab stays, several
  spaces become one.
- Checked and fine: no training example is cut at the 512-token limit (the longest is 261
  Qwen tokens); a word followed by a digit (19 of 7,461 rescored words) needs its word end
  scored, which it now is (no count changed).

## Licences

- Qwen3.5-0.8B and -Base: Apache 2.0 (model card, huggingface.co/Qwen/Qwen3.5-0.8B).
- Gemma 4: Apache 2.0, the first Gemma under it (Google Open Source Blog, 2 Apr 2026,
  opensource.googleblog.com/2026/03/gemma-4-expanding-the-gemmaverse-with-apache-20.html).
- Both allow shipping a fine-tuned version with the licence and notice kept. Adapters trained on
  Robin's typing are his data and stay in `$SOKKI_EVALS`.

## Sources

- Data: `llm-word-judge` (1,564 flagged words, 878 paragraphs; Opus's verdicts of 30 Nov in
  `runs/llm-word-judge/claude-opus.jsonl`, no new Claude calls), `typing37k`, `136m`,
  `typing-truth`, `maintainer-typing` (docs/evals.md). Runs: `$SOKKI_EVALS/runs/word-judge-distill/`.
- Code: `scripts/word-judge/rescore.py`, `distill.py`, `latency.py`; `sokki-typos cands`
  (`Typos::candidates`).
- mlx-lm 0.32.2 / mlx 0.33.0; Qwen/Qwen3.5-0.8B-Base, mlx-community/Qwen3.5-0.8B-MLX-bf16,
  mlx-community/gemma-4-e4b-it-4bit.
- Dhakal, Feit, Kristensson, Oulasvirta: Observations on Typing from 136 Million Keystrokes,
  CHI 2018, userinterfaces.aalto.fi/136Mkeystrokes; speeds as reported by Aalto University
  (aalto.fi/en/news/the-traits-of-fast-typists-discovered-by-analysing-136-million-keystrokes).
- Related: `llm-word-judge-2026-11.md`, `autocorrect-baseline-2026-12.md`,
  `muesli-and-cleanup-log-2026-11.md`, `typing-truth-2026-12.md`.
