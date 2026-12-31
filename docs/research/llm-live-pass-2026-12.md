# A language model as a live second pass behind autocorrect (29–30 Dec 2026)

**Task.** Robin, 29 Dec 2026: "Ich hab auch mal überlegt ob wir eventuell ein LLM live auf die
geschriebenen Wörter schauen lassen wollen. Weil viele Rechtschreibfehler werden ja immer noch nicht
abgefangen … das hört halt nicht auf. … Kann ein Haiku model, oder auch ein Gemma E4B typos alle auch
finden? Und wie schnell oder langsam geht das? Wenn wir die latency runterkriegen, und mehrere Passes
laufen lassen …" Measure how many of the slips autocorrect leaves a model fixes, how many right words
it changes, and how long a paragraph takes. Numbers only. **Nothing here is in the app.**

## Short version

600 paragraphs that no prompt, guard or person had seen before, 357 slips, optimised prompts, the new
yardstick (30 Dec):

| | TP | FN | FP letters / case | TP rate | FP rate | Precision | s, median / p90 |
|---|---|---|---|---|---|---|---|
| Autocorrect alone, best case | 238 | 119 | 10 / 7 | 66.7 % | 0.19 % | 93.3 % | – |
| **+ Gemma 4 E4B, guard** | 315 | 42 | 21 / 17 | 88.2 % | 0.44 % | 89.2 % | 0.46 / 1.02 |
| + Gemma, no guard | 333 | 24 | 28 / 26 | 93.3 % | 0.62 % | 86.0 % | 0.46 / 1.02 |
| + Haiku | 319 | 38 | 15 / 4 | 89.4 % | 0.22 % | 94.4 % | 1.79 / 3.67 |
| **+ Sonnet** | 340 | 17 | 15 / 2 | 95.2 % | 0.19 % | 95.2 % | 0.92 / 1.99 |

- **Gemma on the Mac now finds as much as Haiku**, in a quarter of the time, and spoils about 20 more right
  words per 600 paragraphs than autocorrect alone. Sonnet finds the most and spoils none on balance.
- **The prompt mattered more than the model.** On 29 Dec Gemma looked far behind; most of that was a
  yardstick that knew one spelling per word, and a prompt made for a large model.
- For a pause, not for a key: 0.5 to 2 s a paragraph.
- Different from the word judge (`llm-word-judge-2026-11.md`), which learns rules from single unknown
  words and never touches the text: this pass reads the whole paragraph and fixes the text itself, so
  it also gets real-word slips and case.

## Second round (30 Dec 2026)

**Task.** Robin: "Ich glaube ich hätte gerne erstmal, dass der prompt optimiert wird bevor wir hier zu early
conclusions führen welches Modell wirklich besser ist. Und was wirklich Fehler sind muss hier auch noch
geschärft werden."

**Yardstick** (`llm_judge.py`, `llm_judge_prompt.md`). Every change the truth, autocorrect or a run makes is
judged once by Opus, which doesn't know who made it; the verdict is kept and used for every run. Robin's
rules: another good spelling (ahja / ah ja, gibts / gibt's, nich / nicht, a compound joined) is no error; a
broken name, a word put into the other language, another word or word form is one. A short form written
out (iwie to irgendwie) counts as an error too; that rule is ours. An English word that only got a
capital (user to User) is counted apart: the judge wasn't steady there, and autocorrect makes most of them
(78 of the 88–94 on the final set). Slips are pooled from all runs, so rates fall a little with every
new run: compare rows of one table only.

**Prompts**, chosen on `sample` (599 paragraphs, 367 slips), then run once on `final`:

| Sample | TP rate | FP | Precision | s, median |
|---|---|---|---|---|
| Autocorrect | 59.7 % | 14 | 94.0 % | – |
| Gemma, old prompt, guard | 76.6 % | 25 | 91.8 % | 0.48 |
| Gemma, long rule list, guard (without / with examples) | 67.8 / 74.9 % | 44 / 26 | 85.0 / 91.4 % | 0.53 / 0.48 |
| Gemma, rule list and examples, no Wörterbuch, guard | 75.5 % | 18 | 93.9 % | 0.46 |
| Gemma, short, examples, Wörterbuch, guard | 77.1 % | 25 | 91.9 % | 0.48 |
| Gemma, short, more noun examples, guard (without / with Wörterbuch) | 78.5 / 76.6 % | 23 / 30 | 92.6 / 90.4 % | 0.47 / 0.51 |
| **Gemma, the same in German, no Wörterbuch, guard** | **82.6 %** | 27 | 91.8 % | 0.48 |
| Haiku, old prompt | 79.3 % | 15 | 95.1 % | 1.34 |
| **Haiku, new list prompt with Wörterbuch** | **83.4 %** | 14 | 95.6 % | 1.79 |
| Haiku, whole paragraph | 83.4 % | 36 | 89.5 % | 0.91 |
| Sonnet, old prompt | 87.7 % | 13 | 96.1 % | 1.24 |
| **Sonnet, new list prompt with Wörterbuch** | **91.6 %** | 19 | 94.6 % | 1.00 |
| Sonnet, whole paragraph | 88.6 % | 20 | 94.2 % | 1.00 |
| Sonnet, over the text as typed (`INPUT=raw`) | 85.8 % | 13 | 96.0 % | 1.64 |

- On the final set the new prompt took Haiku from 84.9 to 89.4 % and Sonnet from 91.3 to 95.2 %. Gemma's old
  prompt wasn't run there.
- **Gemma:** examples as earlier chat turns help, rule lists hurt (LLM to llm, And to Und), instructions in
  German beat English ones. The Wörterbuch (483 words) in the prompt doesn't help it: it pulls other words
  towards the list (ahja to its own spelling there). It works better in the guard: a word from it changes
  only to its own spelling.
- **Claude:** the Wörterbuch and the sharper list of real-word slips help. Haiku thinks before it answers
  whatever the budget says (180–290 hidden tokens), which is why it is slower than Sonnet; `--effort low`
  took about a third off in a small test, but not in the full run.
- **Guard today** (`allowed`): near words only, own words protected, no capital taken from a word or an
  abbreviation, no capital for an English word that German doesn't have as a noun.
- Yardstick limits: Claude judges Claude, blind. Four verdicts on the final set and one on the sample were
  put right by hand (two names). The harmful changes were read by hand, the harmless ones only spot-checked.
  Prompts are for the maintainer's typing; nobody else's was measured.
- `llm_pass_prompt.md` differs from the measured text in one example (a made-up name instead of a real one).

The rest of this note is the first round, with the old prompts and the old yardstick; `llm_pass.py score` is
gone, `llm_judge.py score` replaces it.

## How (first round)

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

## Results (first round)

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

## Counted as hits and misses (first round)

Robin asked for true and false positives. Both samples together: 1,199 paragraphs, 18,593 words typed
key by key, 644 slips and 17,949 right words. TP: a slip that ends up exactly right. FN: a slip left,
or changed to something else. FP: a right word that was changed, in letters or only in case. TN: a
right word left alone. Everything counts autocorrect and the model together.

| | TP | FN | FP letters | FP case only | TN | TP rate | FP rate | FP rate, letters | Precision | Precision, letters |
|---|---|---|---|---|---|---|---|---|---|---|
| Autocorrect | 409 | 235 | 16 | 217 | 17,716 | 63.5 % | 1.30 % | 0.09 % | 63.7 % | 96.2 % |
| + Gemma, whole paragraph | 509 | 135 | 68 | 510 | 17,371 | 79.0 % | 3.22 % | 0.38 % | 46.8 % | 88.2 % |
| + Gemma, guard | 497 | 147 | 57 | 277 | 17,615 | 77.2 % | 1.86 % | 0.32 % | 59.8 % | 89.7 % |
| + Haiku | 546 | 98 | 27 | 228 | 17,694 | 84.8 % | 1.42 % | 0.15 % | 68.2 % | 95.3 % |
| + Sonnet | 592 | 52 | 37 | 242 | 17,670 | 91.9 % | 1.55 % | 0.21 % | 68.0 % | 94.1 % |

- "Precision, letters" leaves the case-only FPs out.
- **Gemma needs the guard.** Without it, it changes the case of 305 more right words (I to i, English
  nouns capitalised, which Robin doesn't want); with it 62, nearly all names and nouns.
- Gemma's 52 new FPs in letters, read one by one: 19 are taste or spelling rules (an apostrophe, a
  colloquial form split or written out), 14 a real word made wrong, 8 two words joined or a slip next
  to it, 6 a name broken, 5 an English word turned German. The guard stops 11 of them.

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
