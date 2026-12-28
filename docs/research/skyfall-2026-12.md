# Skyfall (open-source computer use on the Neural Engine): what Sokki can take (23 Dec 2026)

**Task (Robin, 23 Dec 2026):** a post on X [1] that quotes Skyfall's launch
[2]: "Is this something we could integrate into sokki somehow, is it
opensource?" Read with `vegaflow-2026-12.md` (the plan for "Sag's Sokki" and
the earlier tests) and `skydive-2026-12.md`.

**How:** README, model card, notices, benchmark files and source of commit
df5a2d3 read; the app was **not run** (it needs macOS 27, the test Mac has
26.7.3). Its method was measured with Sokki's own built-in model.

## Short version

- **Open source: yes.** Code MIT [3], model Apache-2.0 [4]. Both fit Sokki.
- **The app as a part of Sokki: no.** Swift, macOS 27+, Apple silicon,
  nightly Google libraries, self-declared alpha, English only.
- **The method: yes.** It answers what our 18 Dec test left open (Gemma did
  not notice when it was done). The model only *picks* one control from a
  list; code splits the request, tracks the steps and decides when it is done.
- **Measured with Sokki's Gemma 4 E4B:** the right control in 47 of 48
  requests, German and English, 0.16 s each. It still can't tell when a task
  is done (2 of 16), so that part has to be code.

## What it is

- Menu-bar app by Kamil Pyć; repo created 19 Dec 2026, v0.3.0 on 23 Dec,
  1,741 stars, 37 open issues and PRs [3].
- Order of work: rules (no model) → router (one of click, press, type,
  scroll, open, answer, decline, ask) → pick an element id from the
  accessibility tree, scored in one call, or `none` → screenshot only when the
  tree lacks the target. Below a threshold it asks. Irreversible steps always
  ask.
- Model: Gemma 4 E2B, 3.0 GB, LoRA fine-tune on 17,729 rows, about 4.5 h on an
  M4 Pro. Vendor's own test on unseen macOS screens: router 53.1 % → 98.1 %,
  element pick 89.3 % → 100 %, `none` 69.2 % → 100 % [4].
- Vendor's whole-task bench: 51 of 52 pass, but on simulated apps; the README
  itself says not to read it as a success rate on a real Mac [3].
- The launch film is "a staged reconstruction" [5]. "82 ms" from the post was
  not found in the README; the site says 336 ms median from the end of speech
  to the proposed action on an M4 Pro [5].
- It has an MCP server, so Claude Code can use it as eyes and hands [3].
- macOS 26: requested in issue 19; PR 46 (open on 23 Dec) falls back to the GPU
  with Google's untuned model [6].

## Measurement: its method with Sokki's model (23 Dec, M1 Pro 32 GB)

llama-server from Sokki 0.2.175, `gemma-4-E4B-it-Q4_K_M`, reasoning off,
temperature 0, answer limited by a grammar to one id. Six of Skyfall's screen
trees (MIT), 31 made-up requests and 8 made-up chains, each in English and
German. No real app was clicked. Prompt written for this test, not theirs.

| Decision | English | German | Median |
|---|---|---|---|
| right control for one step | 24/24 | 23/24 | 0.16 s |
| "nothing here fits" | 4/7 | 6/7 | 0.14–0.16 s |
| right next step inside a chain | 13/15 | 14/15 | 0.16 s |
| stops when everything is done | 1/8 | 1/8 | 0.16 s |
| separate question "is it done?", when it is | 2/8 | 2/8 | 0.19 s |
| separate question "is it done?", when it isn't | 7/7 | 7/7 | 0.16–0.19 s |

Small sample, clean trees with 17–27 controls and hand-written answers: it
shows the direction, not a success rate. Against 18 Dec (`vegaflow-2026-12.md`):
Gemma writing JSON for a whole task took 18–24 s and got 3 of 10.

Script and raw answers: `$SOKKI_EVALS/runs/act/skyfall-method.py` and
`skyfall-method-2026-12-23.json`.

## What this changes in the "Sag's Sokki" plan

- Local Gemma moves from "single steps only" to a candidate for short chains,
  **if** code splits the request and ends it. Not yet tested on a real app.
- Take from Skyfall (MIT, keep the notice): the decision order, the rules for
  splitting and finishing (`NextStep.swift`), the confirmation words, the test
  cases. Rewrite in Rust; the hands stay agent-desktop (Mac, Windows, Linux).
- "Nothing fits" is the weak spot of the untuned model (10/14): a wrong click
  is worse than a question. Needs a threshold, or a fine-tune of our own; the
  recipe is described on the model card, the training code is not published.
- Not scheduled: new features wait until after 3 Jan 2027 (`docs/strategy.md`).

## Sources (all read 23 Dec 2026)

1. https://x.com/bradgessler/status/2135642677823856867
2. https://x.com/KamilPyc/status/2135131770118909999
3. https://github.com/PycKamil/skyfall
4. https://huggingface.co/KamilPyc/gemma-4-E2B-skyfall-coreai
5. https://skyfallmac.github.io/
6. https://github.com/PycKamil/skyfall/issues/19, https://github.com/PycKamil/skyfall/pull/46
