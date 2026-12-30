# A language model as a live second pass behind autocorrect (29 Dec 2026)

**Task.** Robin, 29 Dec 2026: "Ich hab auch mal überlegt ob wir eventuell ein LLM live auf die
geschriebenen Wörter schauen lassen wollen. Weil viele Rechtschreibfehler werden ja immer noch nicht
abgefangen … das hört halt nicht auf. … Kann ein Haiku model, oder auch ein Gemma E4B typos alle auch
finden? Und wie schnell oder langsam geht das? Wenn wir die latency runterkriegen, und mehrere Passes
laufen lassen …" Measure how many of the slips autocorrect leaves a model fixes, how many right words
it changes, and how long a paragraph takes. Numbers only. **Nothing here is in the app.**

## Short version

- **Autocorrect alone fixes 62–65 % of the slips at best** (64 % over both samples; `typing-truth-2026-12.md`
  counts 67 % on 28–29 Dec, another set). With a model behind it: Haiku 85 %,
  **Sonnet 92 %**, Gemma 4 E4B (on the Mac) 79 %.
- **Fast enough for a pause, not for a key:** median 1.4 s (Haiku), 1.25 s (Sonnet), 0.5 s (Gemma).
- **Right words changed in letters**, of 17,949: autocorrect alone 16, then +11 (Haiku), +21 (Sonnet),
  **+52 (Gemma, whole paragraph)**. Some of the Claude ones are real slips the truth missed (das → dass).
- **A second pass** takes Haiku from 86 to 90 %. One Sonnet pass finds more (93 %) and is faster.
- Different from the word judge (`llm-word-judge-2026-11.md`), which learns rules from single unknown
  words and never touches the text: this pass reads the whole paragraph and fixes the text itself, so
  it also gets real-word slips and case.

## How

- Data: `typing-truth`, Mac typing from 10 to 29 Dec, paragraphs of 4+ words, seed 2912. **Sample**
  (600 paragraphs, 599 scored, 314 slips, 8,974 right words) and **fresh** (600 others, 330 slips, 8,975 right
  words; run once, after prompts and guard were fixed). Only words typed key by key count.
- Input: the paragraph with today's typo model applied (`sokki-typos fixes`, rules of 29 Dec), so the
  "autocorrect" row is its best case. In the app it fixes less (55 % on 28–29 Dec), and the pass would
  also catch the fixes that never arrived.
- One paragraph per call, no text around it, no temperature set. Claude through `claude -p` with a
  process started ahead (as the app does), thinking budget 0, four at a time (`WORKERS`); Haiku still used
  about 190 tokens a paragraph. Gemma 4 E4B Q4_K_M with its draft model on the app's llama-server,
  the cleanup model's settings, one at a time, M1 Pro, 5.4 GB.
- Answer: a list of fixes ("wrong => right", or OK). A small model fails at that: Gemma answered OK
  nearly always (70 % right) and wrote out short forms (vllt, iwo). Asked for the **whole paragraph
  back**, with only near words taken over (one slip, two in longer words), it got 83 %.
- `scripts/typing-truth/llm_pass.py`, `llm_pass_prompt.md`, `llm_pass_rewrite_prompt.md`,
  tests `test_llm_pass.py`; outputs in
  `$SOKKI_EVALS/runs/llm-pass/` (private).

## Results

"Right": exactly the truth, case included. "Letters": right words changed in letters. "All": also
case, mostly capitals on English words (User, Link), of which autocorrect makes most itself.

| | Sample: right | letters / all | Fresh: right | letters / all | s, median / p90 |
|---|---|---|---|---|---|
| Autocorrect | 65.0 % | 8 / 138 | 62.1 % | 8 / 95 | – |
| + Haiku | 86.0 % | 13 / 147 | 83.6 % | 14 / 108 | 1.34 / 2.45, 1.46 / 2.73 |
| + Haiku twice | 90.4 % | 13 / 151 | – | – | two calls |
| **+ Sonnet** | **92.7 %** | 17 / 158 | **91.2 %** | 20 / 121 | 1.24 / 2.29, 1.25 / 2.14 |
| + Haiku, then Sonnet | 92.7 % | 20 / 158 | – | – | two calls |
| + Gemma, list of fixes | 70.4 % | 45 / 190 | – | – | 0.22 / 0.38 |
| + Gemma, whole paragraph | 83.1 % | 33 / 317 | 75.2 % | 35 / 261 | 0.48 / 0.97, 0.47 / 0.92 |
| + Gemma, whole paragraph, guard | 80.6 % | 26 / 191 | 73.9 % | 31 / 143 | the same |
| + Gemma twice | 84.7 % | 44 / 362 | – | – | two calls |

- **Corrected the same day** after the review before the merge: a fix changed every place the word stands
  in the paragraph (now one place, in the order the model lists them), and one paragraph of the sample
  lost the end of a word at a curly apostrophe. That touched 1–4 paragraphs a run. The Claude answers
  concerned were asked again; the one paragraph is left out of every row, because Gemma wasn't run
  again. The first version also gave Gemma's harm as +65, a sum done wrong; the table had +52.
  `score` prints how many paragraphs it leaves out. `analyse.py` still reads a word with a curly
  apostrophe as one where the typo model sees two: 76 of 75,034 words since 10 Dec, no percentage moves.
- **Guard** (made on the sample): no capital taken away, none for a word English or German has in
  lower case, no apostrophe added, no stretched word shortened. It halves Gemma's wrong capitals; Claude
  loses more right fixes than it gains.
- Gemma's harm: colloquial forms (ner, nich, brauch), names, English words capitalised.
- **Cost** (Claude Code's own figure, API prices): $0.0004 a paragraph for Haiku, $0.005 for Sonnet. The
  maintainer types a median of 211 such paragraphs a day, up to 507: about $0.10 or $1 a day, taken
  from the Claude plan, not paid extra.

## Limits

- The truth was written by Claude Opus with a similar list of what a slip is. That may favour Claude
  over Gemma. The wrong changes were read by hand, the right ones not.
- Two samples of ~320 slips: a few points either way are noise.
- Not tested: replacing words further back while the user types on. `replace_holding` already holds the
  keys, selects from the word to the cursor and types it again; it has only been used on the last word.
- Typed text goes to Anthropic with Haiku or Sonnet; with Gemma it stays on the Mac.
- Not tried: a trained small model, or Gemma with the text before the paragraph.

Sources: own measurements, 29 Dec 2026; Claude Code (`claude -p`, models haiku and sonnet);
`word-judge-distill-2026-12.md` (scoring at the space bar), `llm-word-judge-2026-11.md`,
`typing-truth-2026-12.md`.
