# The word judge: a language model decides typo or new word (30 Nov 2026)

**Task.** Robin, 30 Nov 2026: "In the current typo version, I'm missing the 'edit' button again.
I typed 'nachttest' and not sure what the correct writing would be … LLMs KNOW if this is a typo
or not. But they are slow. … In cases where we flag stuff, don't do anything live. Send the whole
section to an LLM, ask it about Typo, new word, misspelled. And use whatever it answers as the
new quick rule for our system. Thereby, the user needn't decide anything there. Same for
autocorrect on the phone, please. -> New agent, should test that rule on all my data please."

Measure first, on all of Robin's typing: how often the judge is right against his own past
decisions, how often it would corrupt a real word (the dangerous kind), latency and cost, for
Claude Haiku, Sonnet and Opus (his Claude Code, `claude -p`) and the built-in Gemma 4 E4B.
Then design and build it for the Mac and the phone keyboard. Numbers only; examples are made up.

## Short version

- **The judge works.** On Robin's 542 labelled flagged words, Sonnet fixed 97 % of the typos to
  the right word and Opus 98.5 %; neither added a single typo to the Wörterbuch.
- **Dangerous fixes are rare with Sonnet and Opus.** After checking every flagged case by hand,
  1 of 198 real words would have been changed for the worse by either (0.5 %: a nickname spelled
  on purpose). The other "wrong fixes" against Robin's labels were right: the labels held
  non-standard spellings ("gemanged" → "gemanagt", brand capitals, "widergespiegelt").
  Haiku made 7 harmful fixes (3.5 %), all German colloquial short forms ("ieine" for
  "irgendeine", "schaus") or a correct rare word.
- **Fast enough in the background.** Median per call 2.4 s (Sonnet), 3.3 s (Opus), 3.8 s
  (Haiku); one call per paragraph, about 1.8 words per call.
- **Words only the first letter's case off from a known word are left to autocorrect** (537 of
  1,564 flagged words, 34 %: "interesse"), as before.
- **Gemma 4 E4B (the built-in model) can't do it:** 26 % of real words harmed, 8 % of typos
  added as words (1 Dec). The judge runs only with Claude Code, Codex or a cloud model.
- **Built:** no pill for typed words any more; the judge runs when the user pauses; its answer is
  a typo fix or a Wörterbuch word; the Wörterbuch lists what was learned with Undo (design A,
  pending Robin's pick); the phone keyboard sends its unknown words to the paired Mac and gets
  the rules back.

## Data (counts only)

Built by `scripts/word-judge/build.py` into `$SOKKI_EVALS/llm-word-judge/` (private, README there).

| Source | Words typed | Distinct flagged words |
|---|---|---|
| Mac typing journal, 26–30 Nov 2026 (typed spans only) | 23,883 | 500 |
| `maintainer-typing` texts (19 Nov, mostly typed on the Mac) | 46,210 | 1,006 |
| Phone journal (21–26 Nov) | 2,499 | 58 |
| **All** | 72,592 | **1,564** in 878 paragraphs |

"Flagged" is what Sokki's word check flags (`dictionary.rs` `check_typed`): letters only, 3+
long, no Shift slip, not in the Wörterbuch, unknown to the Mac's spell checker in de, en and
en_GB. Of these, 537 differ from a known word only in the first letter's case; they are not sent
(below). 1,027 words in 682 paragraphs go to the judge.

**Truth** (Robin's own past decisions), for the 1,027 words sent:

| Truth | Words | From |
|---|---|---|
| typo, with the meant word | 344 | `maintainer-typing` labels (336), phone journal labels (7), the kept-word cleanup Robin called "all bad" (1) |
| real word | 198 | labels "intended" (180), phone labels (14), Wörterbuch (4) |
| none | 485 | of these, 80 drawn at random (`random.Random(11)`) and checked by hand (35 real words, 18 typos, 4 unsure, 23 case-only) |

The pill's logs (`dictionary_offers.jsonl`: 2 added, 4 declined, 1 fixed) were too few to count
on their own.

## Results

Each verdict is turned into what Sokki does (`word_judge.rs` `action`): typo or misspelling →
a typo fix to the model's word; new word → into the Wörterbuch, only if the model kept the
letters (it may change the capitals); unsure → nothing. Words sent only (case-only left out).
Prompt: `src-tauri/src/word_judge_prompt.md`, the same for every model. No temperature set.

### Against Robin's labels (198 real words, 344 typos)

| | Haiku | Sonnet | Opus |
|---|---|---|---|
| typos fixed to the meant word | 322 (93.6 %) | 334 (97.1 %) | **339 (98.5 %)** |
| typos fixed to another word | 4 (1.2 %) | 2 (0.6 %) | 3 (0.9 %) |
| typos added to the Wörterbuch | 3 (0.9 %) | **0** | **0** |
| typos left (unsure) | 15 | 8 | 2 |
| real words added to the Wörterbuch | 161 (81 %) | 176 (89 %) | 176 (89 %) |
| real words only capitalized ("originalfarben" → "Originalfarben") | 4 | 9 | 4 |
| real words fixed to another spelling, against the label | 14 (7.1 %) | 8 (4.0 %) | 11 (5.6 %) |
| … of these harmful after a check by hand | **7 (3.5 %)** | **1 (0.5 %)** | **1 (0.5 %)** |

The "fixed against the label" cases, checked one by one: most are right fixes of a non-standard
spelling the labels called intended (a hyphen, an apostrophe, a brand's capitals, a misspelled
compound, "gemanged" → "gemanagt", "inbetween" → "in between"). Harmful: Haiku 7 (German chat
short forms such as "ieine" → "eine", "schaus" → "schaust", an anglicism "owne" → "owner", a
correct rare word made wrong, a nickname), Sonnet and Opus 1 each (the nickname).

### Against the hand check (80 unlabelled words; 35 real, 18 typos)

| | Haiku | Sonnet | Opus |
|---|---|---|---|
| typos fixed right | 16 | 17 | 18 |
| real words harmed | 0 | 0 | 0 |
| real words only capitalized | 1 | 5 | 2 |

### Agreement on the 485 unlabelled words (same action)

Sonnet ~ Opus 456 (94 %), Haiku ~ Opus 431 (89 %), Haiku ~ Sonnet 422 (87 %).

### Speed and cost (`claude -p`, Claude Code 2.1.332, 3 calls at once)

| | Haiku | Sonnet | Opus |
|---|---|---|---|
| per call, median / p90 / max | 3.8 / 6.7 / 16.5 s | 2.4 / 4.8 / 8.5 s | 3.3 / 6.3 / 12.0 s |
| tokens in / out per call (mean) | 1,874 / 555 | 1,852 / 164 | 1,852 / 240 |
| cost per call (Claude Code's `total_cost_usd`, API prices) | $0.0007 | $0.0050 | $0.0114 |
| cost per 100 words | $0.04 | $0.28 | $0.64 |

About 1,000 of the input tokens are Claude Code's own overhead. On a Claude subscription the
cost counts against the plan's usage, not money. Claude Code also asks Haiku for a small side
job in about half the calls; it's in the cost above. The Mac journal had about 100 flagged words
a day (500 in 5 days, before the case-only filter), so Sonnet costs about $0.20 a day at API
prices. Robin types about 200 unknown words a day
(500 in the 5-day journal, before the case-only filter), so Sonnet costs about $0.30 a day at API
prices.

### Gemma 4 E4B on the Mac (built-in model), 1 Dec 2026

The first 250 paragraphs of the fixed order (`random.Random(7)`; 426 words, 141 of them labelled
and sent), `scripts/word-judge/gemma.sh 250`: the installed 0.2.79's llama-server, Gemma 4 E4B
Q4_K_M with its draft model, the model card's sampling, reasoning off; 4.4 GB at the end. The
same paragraphs for the Claude models:

| same 141 labelled words (58 real, 83 typos) | Gemma | Haiku | Sonnet | Opus |
|---|---|---|---|---|
| typos fixed to the meant word | 69 (83 %) | 77 | 81 | 82 |
| typos fixed to another word | 7 | 1 | 0 | 1 |
| typos added to the Wörterbuch | **7 (8 %)** | 2 | 0 | 0 |
| real words changed against the label | **15 (26 %)** | 5 | 3 | 5 |
| per call, median / p90 | 2.2 / 16.9 s | 3.8 / 6.3 s | 2.3 / 4.4 s | 3.5 / 6.1 s |

Gemma rewrites style rather than fixing typos: chat short forms and anglicisms into standard
German ("iwas" → "etwas", "upgedateten" → "aktualisierten", "prios" → "Prioritäten"), stretched
words ("seeeeeehr" → "sehr"), and it "keeps" typos as new words. The fix-target guard only
brings the 15 down to 11. Not usable as a judge.

## First real use (0.2.91–0.2.98, 1–2 Dec 2026)

Task: read Robin's first real batches (log and `word_judge.jsonl`), counts only.

- 39 batches judged, 136 words: 66 new words added, 47 fixed (43 typos, 4
  misspellings), 21 unsure, 2 judged but left alone. 0 undone so far.
- 34 pills shown. Speed: most batches 3–8 s; a few 60–600 s (40-word batches
  of many paragraphs).
- From 08:00 on 2 Dec Claude Code answered "You've hit your weekly limit"
  (reset 20:00). Every 15-minute retry still sent all ~26 paragraphs: 1005
  failed calls in a day, 38 batches waiting. Fixed: a batch now stops at its
  first failed paragraph when nothing answered yet and waits for the next try.
  Whether the judge's own calls helped reach the limit isn't measurable from
  the log (no token counts).

### Learned words in dictation (2 Dec 2026)

Robin asked whether dictation uses what the judge learns. It does, in part:
new words go into the Wörterbuch (`meetings.glossary`), and dictation swaps a
word that sounds like one of them (6+ letters; Parakeet takes no word list,
log: `vocabulary_terms=0`). Typo fixes don't matter for dictation. The
cleanup model gets only `custom_words`, not the Wörterbuch (not changed:
that is a prompt change and needs its own measurement). New: the daily word
learning (`learn_words.rs`) also hear-tests each Wörterbuch word once (40 a
run), so a form Parakeet hears instead becomes an exact heard-as pair. Test
app (`scripts/test-learn.sh`, made-up words): 3 words heard in the run,
"Zylotrix" heard as "Xyletrix" and kept as a pair.
Log check of 0.2.100 on Robin's Mac (3 Dec): word learning had stopped every
10 minutes since 30 Nov, because with Claude Code as the model typed words may
not be judged; so the hear test never ran. Fixed (c3f1b292a): typed words wait,
the rest of the run counts and is saved; tested in the test app with
`claude_cli`.
0.2.103 on Robin's Mac (3 Dec): the run went through, 40 Wörterbuch words
hear-tested, 26 pairs kept. Most were forms the English voice made up for
German words, some of them real words (a game's name, a short name). Removed
from his settings; fixed (74c842db7): a Wörterbuch pair needs both voices to
hear the same wrong form (journal names keep the old rule). 0.2.100–0.2.102
had noted 98 words as tested without saving their pairs; the tested list
moved to `hear_tested-2.txt`, so every Mac tests them once more.

### Gemma verbessern (1.–3. Dez 2026)

Task (Robin, 1 Dec): make the judge work with the built-in Gemma 4 E4B too,
e.g. with more context. Set: `llm-word-judge` items, Robin's labels only
(case-only words left out). Runs: `scripts/word-judge/gemma.sh`
(llama-server from Sokki.app, the model card's sampling), scored against
Sonnet on the same words. "Filter": a fix only to one of the Mac spell
checker's suggestions for the typed word (`guesses` in items.jsonl).

First 250 sections (where the filter was found; 58 real words, 83 typos):

| Variant | Real words harmed | Typos fixed right | Median s/section |
|---|---|---|---|
| Gemma | 15 | 69 | 2.4 |
| Gemma + filter | 4 | 63 | 2.4 |
| Gemma + suggestions in the prompt | 16 | 72 | 2.9 |
| same + filter | 9 | 67 | 2.9 |
| same + reasoning on | 10 | 71 | 17.8 |
| same + reasoning + filter | 9 | 67 | 17.8 |
| Sonnet | 3 | 81 | – |
| Sonnet + filter | 0 | 71 | – |

Held out (sections 250–499, 247 judged; 60 real words, 95 typos):

| Variant | Real words harmed | Typos fixed right |
|---|---|---|
| Gemma | 9 | 87 |
| **Gemma + filter** | **5** | 82 |
| Sonnet | 3 | 91 |
| Sonnet + filter | 1 | 85 |

Result: the filter is the one change that helps Gemma, and it holds on
unseen sections: Gemma + filter harms 9 of 118 real words in all (7.6 %),
Sonnet + filter 1 of 118, and fixes 145 of 178 typos right (Sonnet + filter
156). More context (the suggestions in the prompt, also with reasoning) made
Gemma change more real words, not fewer, and reasoning costs 7x the time.
Not tried: voting over several samples, a bigger model (needs Robin's OK on
the memory limit). In the app the filter needs the spell checker's guesses
at judge time (not built).

Decision (Robin, 3 Dec 2026, "wie du vorschlägst"): the Gemma judge stays
off. 9 of 118 real words harmed is too many for a rule that repeats on every
typing; `JUDGE_ON_DEVICE` stays off and the filter is not built.

## Decisions (measured)

- **Case-only words stay autocorrect's job.** A word whose first letter's case flipped is a
  known word ("interesse") is not sent. Autocorrect already capitalizes nouns with the sentence
  around them; a fixed rule ("hof" → "Hof") would also hit "bunch hof" in English. 537 of 1,564
  flagged words (34 %); 196 calls fewer.
- **No "fix only to a known word" guard.** Tried: a fix only when the Mac's spell checker or the
  Wörterbuch knows the target. It blocked 13 right fixes of Opus and Sonnet (compounds and names
  the Mac's dictionary lacks: "Abstraktionelevel" → "Abstraktionslevel", place names) and no
  harmful one; Haiku's harmful fixes went to known words anyway. In the code, switched off
  (`FIX_ONLY_TO_KNOWN`).
- **Haiku is not good enough for this.** 3.5 % of real words harmed, and the harm repeats every
  time the word is typed. Sonnet and Opus: 0.5 %. The judge uses the person's own model setting
  (`meetings.cli_model`; Robin: Sonnet), no override.
- **No judge on the Mac's own model.** With the built-in Gemma (or Ollama) the judge stays off and
  words are left as typed (`JUDGE_ON_DEVICE` off): it harmed 26 % of real words, and still
  7.6 % with the spell-checker filter (Robin, 3 Dec 2026: stays off). When Claude Code
  or Codex fails, Sokki does not fall back to Gemma for the judge (summaries still do); the words
  wait 15 minutes and are tried again.
- **A new word keeps the model's capitals only.** If the model spells a "new word" with other
  letters, nothing happens (no case in the data; a guard against a made-up spelling).

## How it works (built 30 Nov 2026)

- **Nothing asks.** A word typed key by key that autocorrect leaves (`Outcome::Typed`, now with
  its paragraph, up to 400 characters before the word) and no dictionary knows waits in a queue.
  No pill asks about it.
- **Batching.** When the user pauses (no new flagged word for 30 s; 120 s with a model on the Mac,
  which loads for each batch), at most 40 waiting words go out, at the latest after 10 minutes
  of continuous typing. Words of one paragraph go in one call (a later word's paragraph that
  contains an earlier word carries it).
- **Caching.** Each word is judged once (`word_judge.jsonl` in the app data folder: verdict,
  rule, undo; never in Sokki's log). An unanswered word may come again.
- **Privacy.** The judge uses the language model set for meetings (`meetings.llm_provider`), and
  only a cloud model or the person's Claude Code / Codex, which they picked themselves; with the
  built-in Gemma (the default) nothing is sent and nothing is judged.
- **Rules.** Typo or misspelling → `typo_fixes` (autocorrect writes it out like an abbreviation;
  Backspace right after keeps the typed word once). New word → Wörterbuch (also taught to the
  Mac's spell checker). Unsure → nothing.
- **Right after a check** (since 1 Dec 2026, Robin: "anzeigen, dass das gelernt wurde, sobald
  das LLM das learning eingetragen hat? Dann kann der User das noch live revoken"): the
  dictionary pill shows what the check learned, 5 s, standing still under the mouse. One typo
  fix: "Gelernt: morgne → morgen", Undo. One new word: "Gelernt: Quorbit", Edit (out of the
  Wörterbuch, the page opens with the word in its field) and Undo. Several: "Wörter gelernt: 3",
  Show (the Wörterbuch list). Not over a dictation, not with the overlay off. Nothing on the
  phone yet.
- **Afterwards.** The Wörterbuch page lists what Sokki learned, newest first, with Undo. Undo of
  a typo fix puts the typed word into the Wörterbuch (it was right); Undo of a new word takes it
  out and never learns it again.
- **Phone.** The keyboard has no language model. A word it leaves as typed and doesn't know waits
  in `sokki_judge_queue.jsonl` with the text before it. When the keyboard opens and the link to
  the paired Mac is up (at most once a minute), up to 60 words (≤ 56 KB, under the link's 64 KB
  header) go to the Mac (`Request::Words` over sokki-link); the Mac judges them like its own and
  answers with every rule it has (Wörterbuch words and typo fixes). The keyboard applies a typo
  fix before its own model (`WordJudge.fixFor` in `Suggest.kt`) and keeps the words as personal
  words. Without a paired Mac nothing leaves the phone.

## Designs (canvas, page "Offen", 30 Nov 2026)

Decided 1 Dec 2026: **B** with the list from A. Robin asked for the pill after each check ("Könnte
ich mir cool vorstellen"), which is B; its list is A's card, built on 30 Nov. Changed from the
drawn B: one learned rule shows itself on the pill with its own Undo (live revoke per rule), and
several show as a count with Show only, no Undo for all (an Undo of a typo fix puts the typed
word into the Wörterbuch, wrong for the rest of a batch). C and D were dropped: C waits a week,
D shows nothing at the moment Robin wants to see it.

Four versions of what the user sees afterwards; all: nothing while typing.
- A "Gelernt-Liste": a card "Learned while you typed" on the Wörterbuch page, each rule with
  Undo (recommended; built provisionally so Undo exists).
- B "Leise Pille": after each batch a short pill "Sokki learned 2 typos and 1 word" with Show and
  Undo, plus the list.
- C "Wochenrückblick": a badge at Vocabulary and a weekly card "Looks right / Show all".
- D "In den Listen": no log; new words get a blue dot in the word list, typo fixes appear in
  "Typos Sokki fixes".

## Tests

- Rust: `word_judge.rs` (sections, parsing, actions, guard), `dictionary.rs` (case flip),
  `crates/sokki-autocorrect/tests/typing.rs` `a_typed_word_comes_with_its_paragraph`.
- Playwright: `tests/word-judge.spec.ts` (the list, Undo), `tests/word-pill.spec.ts` (the
  pill after a check: one fix, one new word, several), and the existing `word-pill`,
  `spelling`, `abbreviations` specs.
- Test app, end to end without a keyboard: `scripts/test-word-judge.sh` (made-up words through
  the test-only `word_typed` socket request, a fake Claude Code CLI, the rules checked in the
  settings, the log names no word).
- Phone: `WordJudgeTest` (rules file, capitals); the link and the keyboard on a real phone wait
  for a paired device.

## Sources

- Robin's data, counted on 30 Nov 2026: `typing_log/`, `dictionary_offers.jsonl`,
  `settings_store.json`, `maintainer-typing` (no text copied here).
- Claude Code 2.1.332 (`claude -p --tools "" --strict-mcp-config --setting-sources ""`,
  `--json-schema`), models claude-haiku-5-5, claude-sonnet-5-5, claude-opus-5-5.
- Gemma 4 E4B Q4_K_M with its draft model, the installed Sokki 0.2.79's llama-server.
- Related: `spelling-variants-2026-11.md`, `backspace-keeps-typo-2026-11.md`,
  `web-typos-2026-11.md`, `autocorrect-add-word-2026-11.md`, `word-learning-2026-11.md`,
  `cli-llm-provider-2026-11.md`.
