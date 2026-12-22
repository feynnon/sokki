# "Reasoning core" pruning for the summary model (22 Dec 2026)

On Robin's Mac (M1 Pro, 32 GB), llama.cpp b12572 (Sokki's `llama-server` version). Numbers only; the test
meetings are the public made-up set `summary-citations-made-up` (`all4`).

**Task (Robin, 22 Dec 2026, via the release manager):** an X thread claims that a large MoE model is "a giant
memorized encyclopedia wrapped around a tiny reasoning core": ~97 % of the MoE expert neurons of a 35B Qwen MoE
removed with zero retraining, and the rest still reasons. Robin's hypothesis: a meeting summary is in-context
work (the facts are in the transcript), so such a core could summarise as well as today's model while being
much smaller or faster. Find out whether that holds and whether Sokki can use or try it now.

## Short version

- **Not usable now, and not worth a follow-up for summaries yet.**
- The author's own results file says no system under 19.42B is validated. Their under-3B cores pass about
  3–4 of 12 test tasks. They fail at copying exact strings (an 8-digit number, a URL), which a summary needs
  for names. No checkpoint is published.
- The method can't run on this Mac within the 6.4 GB job limit, and its output can't run in llama.cpp.
- A small version of the idea that does run in Sokki's runtime fails Robin's hypothesis. A small MoE
  (LFM2-8B-A1B, about 1.5B active) writes far worse notes than Gemma even unpruned (judge score 1.6 against
  4.1 of 5). Removing experts makes it worse: at 25 % kept, 2 of 8 replies are readable JSON.
- In-context summarising needs model capacity, not only "reasoning". The weak spots are the ones Sokki cares
  about: mix-ups, misspelt names and left-out tasks.

## What the thread and the code say

- **Model:** Qwen4-35B-A3B. The code uses the MLX conversion `mlx-community/Qwen4-35B-A3B-oQ3e-mtp`:
  - 40 layers, 256 routed experts per layer (10,240), 8 active per token.
  - A 20.48B-coefficient per-layer embedding table ("PLE", the engram), kept 4-bit on disk.
  - The language body uses 15.53 GiB resident; the files take 28.74 GiB.
- **Method** (branch `feat/qwen4-35b-bookmark-core`, commits 56716673 and fd44f82b of 22 Dec):
  - Keep ~3.2 % of the routed SwiGLU channels per layer (e.g. 159,584), chosen by activation energy.
  - Refit each layer with a closed-form ridge solve (Cholesky) against the parent's MoE output on
    calibration traces: 179 tool-use trails, a 107,131-token "vault". No gradient training, but a least-squares
    refit.
  - "rel_chol" is the held-out relative reconstruction error of that fit. The best under-3B cores reach
    0.67–0.72, so about 70 % of the MoE output's variance is not reproduced.
  - "Under 3B" leaves out the 20B PLE table, which stays on disk and is read during inference.
- **Results in the repo:**
  - The under-3B cores pass about 3–4 of 12 "playgrounds". They do pass several reasoning tasks: a proof by
    contradiction, a CSV join, and declining to answer when the facts are missing.
  - Failures recorded in `FIELD_LOG.md`: an 8-digit number copied wrong, `https://` dropped from a URL, the
    model keeping its own mental sum over the calculator's result, and tool-error loops.
  - `RESULTS.md`, the summary file: "The strongest reproducible system is the original quantized Qwen4 with
    native PLE … The best physical reduction in this window is a 19.42B experimental language model. Its new
    failures disqualify it. No smaller system is validated."
  - The thread's "under 3B, still proves logic and joins CSVs" holds for single transcripts, not for a
    validated model.
- **What it needs:**
  - An Apple-silicon Mac (an M5 in the logs) with MLX 0.32.5, mlx-lm/mlx-vlm and a pinned oMLX fork. The
    agent harness (the "Topia" checkout) is not in the repo.
  - The parent's MoE pinned in memory (12.4 GiB), a 3.8 GiB calibration vault, ~9 s of Cholesky per layer and
    ~16 min per build and eval.
  - The harness caps prompts at 6,144 tokens; Sokki's meetings run 16–32k.
- **Format:** each layer keeps a different number of experts and channels, gets extra ridge bypass terms and
  a custom "sink" routing. llama.cpp/GGUF has none of these, so Sokki's `llama-server` can't load the result
  without a llama.cpp fork.
- **Licence:** the repo has no licence, so none of its code was copied. The scripts here are our own.

## Published checkpoints (Hugging Face, 22 Dec)

- The author's account (`parkingsoman`) holds only Gemma ONNX/GGUF ports; there is no reasoning core.
- Others have published expert-pruned Qwen4-35B-A3B models (REAP: whole experts removed by calibration). The
  smallest GGUF is `verycoololiver/Qwen4-35B-A3B-REAP-20B-12GB-GGUF` IQ4_XS at 10.6 GB, about twice Gemma 4
  E4B (5.0 GB) and over the 6.4 GB job limit. It was not run.

## Why it can't run here

- **Memory:** the parent pins 12.4 GiB while fitting, and the solve needs per-layer Gram matrices. The
  heavy-job limit is 6.4 GB. Expert streaming (oMLX, 8 slots) keeps inference at ~3.5 GiB. It does not cover
  the capture and fit, and one two-turn task took 975 s with ~2.5 TiB of logical expert reads.
- **Disk:** 28.7 GiB of weights would take free space from 80 GB to ~51 GB, below the 60 GB cleanup floor.
- **Runtime:** the result runs only in their MLX code, not in Sokki's llama.cpp.
- **To try it for real:** a 64 GB+ Apple-silicon Mac or a cloud GPU, the Topia harness from the author, and
  a llama.cpp port for ragged experts. Then measure on long (16k+) German transcripts.

## Analog experiment in Sokki's runtime

The same idea at a size that fits: remove MoE experts without retraining, keeping those that matter most on
summary-style text. Then run Sokki's summary request against the result.

- **Model:** LiquidAI `LFM2-8B-A1B` Q4_K_M (8.3B total, about 1.5B active, 32 experts per layer, top-4,
  German supported). It runs in llama.cpp b12572 as is.
- **Calibration:** `llama-imatrix` on ~220k tokens of public made-up text. That is Sokki's summary
  instructions, made-up German meeting dialogs (`coach-gottman-synth`) and made-up meeting notes
  (`news-personas-made-up`). The test meetings were not used.
  - Score per expert: the sum of squared activations at the input of its down projection over all tokens
    routed to it (frequency × strength, similar to REAP).
- **Pruning:** keep the top 24, 16 or 8 of 32 experts per layer. Slice the expert tensors, the router rows and
  the expert bias in the GGUF, and set `expert_count`. No refit (simpler than the thread's ridge step).
  - Activation energy kept per layer: 75 % → mean 0.94 (min 0.85); 50 % → 0.80 (0.67); 25 % → 0.58 (0.41).
- **Run:**
  - Sokki's captured summary requests for `u1`–`u4` (the `today` prompt, JSON schema, 16k context) replayed
    against `llama-server`, two drafts per meeting.
  - Gemma 4 E4B Q4_K_M ran with Sokki's flags and MTP draft. LFM2 ran with its model card's sampling
    (temperature 0.3, min-p 0.15, repeat penalty 1.05).
  - Every run went through `build-slot`, one at a time.
- **Judges:** one fresh Claude Code run with Opus 5.5 and no tools per meeting, scoring all 9 sets of notes
  blind and shuffled. The rubric is the one from `summary-quality-2026-12.md` (`make_judge.RUBRIC`).
  "Mix-ups" are the four R16 kinds.

| Variant | Size | Max RSS | Median time | Valid JSON | Score (1–5) | Readable | Mix-ups | Invented | Left out |
|---|---|---|---|---|---|---|---|---|---|
| Gemma 4 E4B (today) | 5.0 GB | 5.5 GB | 47 s | 8/8 | **4.1** | 3.8 | 0.4 | 0.1 | 1.6 |
| LFM2-8B-A1B, all experts | 5.0 GB | 5.3 GB | 12 s | 8/8 | 1.6 | 2.5 | 2.8 | 1.3 | 7.0 |
| 75 % of experts kept | 3.9 GB | 3.5 GB | 15 s | 7/8 | 1.1 | 2.0 | 5.3 | 1.1 | 6.3 |
| 50 % kept | 2.7 GB | 2.7 GB | 16 s | 5/8 | 1.4 | 1.3 | 2.1 | 0.4 | 9.9 |
| 25 % kept | 1.5 GB | 1.8 GB | 41 s | 2/8 | 1.3 | 1.0 | 2.0 | 0.3 | 12.5 |

Per summary, 8 summaries per variant (25 %: 4 judged, one draft). Time is from request to reply on the 8–26-min
made-up meetings. Gemma generates at 36–43 tok/s, LFM2 at 84–87 tok/s.

- **Names:** the exact-spelling check compared the transcript's proper names (capitalised words in neither the
  German nor the English dictionary) with the notes.
  - Gemma misspelt none.
  - LFM2 unpruned wrote "Harborline" for "Harbourline" three times in one set.
  - 75 % kept wrote "Radiwerk" for "Radwerk".
  - With fewer experts, fewer names appear at all, because more is left out.
  - Too few cases to rank the pruned variants against each other. Gemma is the only one without a misspelt
    name.
- **Breakdown pattern:**
  - At 50 % the notes copy transcript sentences as items ("Ich will nicht, dass da was falsch rüberkommt.").
  - At 25 % the model loops until the 3,072-token limit, so the JSON is cut off.
  - The lower mix-up count at 50–25 % comes from fewer items, not from better notes. "Left out" rises to
    10–12 per meeting.

## Conclusion for Sokki

- Robin's hypothesis doesn't hold at this size. Holding a 10–26-min transcript and keeping people, tasks and
  numbers apart needs the capacity of a ~4B-effective model. A ~1.5B-active MoE can't do it even with all its
  experts, and every cut made it worse.
- The knowledge the pruning removes is not only trivia. The thread's own failures (copying exact strings)
  are what a summary needs for names.
- Gemma 4 E4B already uses a version of the "memory on disk" idea: its per-layer embeddings are why "E4B" runs
  like a 4B model with more stored parameters.
- Worth watching, not building: a validated, published small core in GGUF, measured on long German
  transcripts. If one appears, rerun this bench (scripts below) against it.

## How it was run (outside the repo)

Scripts are kept in `$SOKKI_EVALS/runs/reasoning-core/scripts/`; the models and the build were deleted after the run:

- `make_calib.py`: the calibration text.
- `prune.py`: the GGUF expert slicing.
- `run_variant.py`: the replay and timing.
- `names.py`, `propernames.py`: the name checks.
- `judge_make.py`: the judge packets.

Outputs, verdicts and the imatrix (made-up meetings only) are kept in `$SOKKI_EVALS/runs/reasoning-core/`.

## Sources

- X thread: https://x.com/shonuudle/status/2135200646123209096 (22 Dec 2026, read in Chrome by the release
  manager)
- Code: https://github.com/ParkingSoman/Cale_Experimentation, branch `feat/qwen4-35b-bookmark-core`
  (`research/qwen4_35b_lab/decomposition/README.md`, `RESULTS.md`, `TREE_METHOD.md`,
  `avengers_results/FIELD_LOG.md`), read 22 Dec via the GitHub API
- https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ3e-mtp
- https://huggingface.co/LiquidAI/LFM2-8B-A1B-GGUF
- https://huggingface.co/verycoololiver/Qwen4-35B-A3B-REAP-20B-12GB-GGUF (smallest REAP GGUF found)
- REAP: https://github.com/CerebrasResearch/reap
- Sokki's summary bench and rubric: `docs/research/summary-quality-2026-12.md`, `scripts/summary-quality/`
