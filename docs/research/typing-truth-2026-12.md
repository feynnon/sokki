# What the maintainer's typos are, and which general rules catch them (3 Dec 2026)

**Task.** Robin, 3 Dec 2026: look at all his spelling slips and find general rules (and
generalisations of them) that catch them, not only the ones he suggested. Build a data set of
what he typed raw, what autocorrect made of it, and what it should say (written by a language
model), make it available to future agents, and look at it weekly. Then think about getting such
data from users with their consent.

## The data set: typing-truth (private)

`$SOKKI_EVALS/typing-truth/` (README there; index `docs/evals.md`). Built by
`scripts/typing-truth/build.py` (raw: autocorrect's logged fixes taken back; corrected: as sent),
truth by `truth.py` (Claude Opus via `claude -p`, prompt `truth_prompt.md`: slips only, style and
colloquial forms kept), compared by `analyse.py`, candidate rules tried by `rules_probe.py`.

| Source | Paragraphs | Words typed key by key |
|---|---|---|
| Mac journal 26 Nov – 3 Dec (typed spans) | 2,846 | 41,333 |
| `maintainer-typing` texts, 19 Nov (before Mac autocorrect) | 1,187 | 46,645 |
| Phone journal 21–26 Nov | 181 | 2,504 |
| **All** | **4,214** | **90,482** |

Truth run: 119 + 4 calls, 0 failed, ~70 min with 6 calls at a time. Limits: the fix log starts
30 Nov, so a typo autocorrect fixed before that is invisible (raw = corrected); truth is a model's
reading, and it is unsure about capitals of English nouns in German sentences (below).

**Truth as a rater.** On the 17 words Robin rated by hand on 26 Nov, the truth agrees with him on
15 (88 %). The third word-learning check is rated with it (`word-learning-2026-11.md`).

**A bug found on the way (KNOWN_ISSUES M11, fixed):** the journal took the first letter of 178 of
2,145 messages for prefill, so their first word never counted as typed.

## 2,370 slips by kind

"App": what reached the field on the Mac (journal, 30 Nov on). "Model": the Mac model with the
3 Dec rules run over the raw paragraph, as if every word were typed in its sentence.

| Kind | Slips | Share | App fixed | Model fixes |
|---|---|---|---|---|
| Noun or name typed lower case | 1,090 | 46 % | 141 of 400 | 757 |
| Two letters swapped | 431 | 18 % | 83 of 222 | 320 |
| A letter missing | 273 | 12 % | 32 of 162 | 109 |
| A space: a letter slipped across it, missing, extra | 187 | 8 % | 0 of 72 | 34 |
| A letter extra | 133 | 6 % | 9 of 68 | 55 |
| Shift or Caps Lock at the wrong time (UNterlagen, lEute) | 93 | 4 % | 0 of 58 | 50 |
| A wrong letter | 68 | 3 % | 4 of 28 | 16 |
| Umlaut or ß left out | 50 | 2 % | 10 of 32 | 38 |
| Several slips, misspelt | 45 | 2 % | 0 of 28 | 1 |

- The model fixes far more than reaches the app: swaps 74 % vs 37 %, missing letters 40 % vs
  20 %. The gap is KNOWN_ISSUES M10 (a fix not applied when the field's text doesn't match the
  keys), not the model.
- The model changed 1,196 words the truth kept: 1,116 only in case (mostly English nouns
  capitalised in German sentences, where the truth is unsure, and abbreviations Sokki writes out
  on purpose), 80 in letters. Of the 80: 21 are "irgend" short forms (iwas → was, iwelche →
  welche), 9 are words the writer uses often (tech words, product names), the rest single cases.
- Missing letters at the end of a word (55) and slips the model is unsure about stay with the word
  judge, which learns them as the writer's own pairs.

## Rules tried (`rules_probe.py`, against truth)

| Rule (general form) | Fixed right | Other | Right words changed |
|---|---|---|---|
| **A letter slipped across a space** ("wi rhaben", "th emac", "stuf flike"): move one letter across the space when both new words are common (zipf ≥ 4) and much commoner than the typed pair; never for acronyms or own words | 20 | 8 | **0** |
| **Any odd capital from Shift timing** (Shift held too long, too late, inside): the word with the first letter's case kept, rest lower case, when that is a known word | 41 (held too long), 22 (all shapes, rarer forms) | 2–3 | 1–3 |
| **Own words**: a form the writer typed 3+ times that no dictionary has and that has no common word (zipf ≥ 4) one slip away is never changed | 818 right words kept | — | 24 typos kept (mostly case: a product or project name in lower case) |
| **"irgend" short forms** (i + was/wie/wo/welche …) are words | 79 kept right | — | 1 typo kept |
| A missing space ("wielange"): an unknown word that is two common words | 1 | 4 | **15**: dropped |
| A space inside a word: two tokens that join to a known word | 0 | 30 | 13: dropped (these are slips across the space, rule 1) |

Own words plus "irgend" forms would have stopped 30 of the model's 80 wrong letter changes.

## Built (3 Dec, Robin: "wie vorgeschlagen umsetzen")

- **Letter slipped across a space** (`Rules::boundary`, `Typos::boundary_slip`; live in
  `sokki-autocorrect`: both words typed, one space, the pair replaced at once). It must also beat
  what the model makes of the second word alone ("an dne" stays "an den"). Replay on all typing:
  24 new fixes, 23 right (the 24th unclear), no labelled right word changed.
- **"irgend" short forms** (`Rules::irgend`): iwas, iwie, iwo, iwelche … never changed. Replay:
  labelled right words changed 47 -> 31.
- **Own words** (`Typos::own_word`, `Autocorrect::set_own_words`): the app counts words typed key
  by key in the journal (last 60 days, at most hourly); those typed 3+ times that no dictionary
  or common word explains and with no common word one slip away are never changed.

## Users' data: "Share my typos" (built 3 Dec, Robin: "Auch das Sharing von Daten von allen Nutzern")

How others do it: Gboard keeps typing on the phone and learns there (federated learning; only
model updates leave, with secure aggregation and differential privacy, while charging on Wi-Fi;
on by default, can be switched off). SwiftKey asks first and then sends occasional typing
"snippets" to a Microsoft improvement service, not linked to the account. Google also learned
out-of-vocabulary words federated (arXiv 1903.10635).

What Sokki does (`src-tauri/src/typo_share.rs`, switch "Share my typos" in Settings › Sharing,
off until the user turns it on; `counter/` `POST /typos`):

- No new language-model pass: the pairs already exist on every Mac. The word judge's typos (the
  user's own model fixed them; Claude Code, Codex or a cloud model, since the built-in Gemma
  judges too badly, `llm-word-judge-2026-11.md`), and autocorrect's list: fixes kept, fixes
  undone (the model was wrong), fixes known but not made (M10).
- Once a day, at most 1,000 pairs, under the install's random id with its proof of work: typed,
  meant, kind of slip, source, language, keyboard layout, and the word before (judge pairs).
- A pair leaves only if the meant word is one the Mac's spell checker knows and not one of the
  user's own words (Wörterbuch, glossary, learned), so names and private terms stay. The word
  before leaves only as a lower-case dictionary word. Never a sentence. The counter refuses
  anything else (letters only, 40 characters, a fixed list of kinds and sources; tests
  `counter/test/typos.test.mjs`).
- Turned on, the last 30 days go out with the next sync. "Delete what was shared" deletes them
  at the counter (D1 `typos`).

Tests: `typo_share` unit tests (kinds, the filter, the word before); `scripts/test-typo-share.sh`
end to end (a test app against a local counter, made-up pairs: three may leave, a name, an own
word and a capitalised word before may not); the live counter took a made-up pair and refused a
sentence (3 Dec). Consent wording: `sokki.voice.typos*` in `src/i18n/locales/*/translation.json`
(de and en written for this, es, fr, it, nl, pt translated; the other locales show English).

### Load on large data (3 Dec, Robin: "getestet, dass das hier gut performt auf großen Datensätzen?")

Measured on the maintainer's real data, scaled up (numbers only):

| What | Data | Before | After |
|---|---|---|---|
| Live autocorrect, all 3 Dec rules on | 472,760 words (texts ×10) | 0.17 ms/word, 82 MB | 0.18 ms/word (+8 %), 87 MB |
| Own words: read and count the journal (hourly) | a year, 107,088 entries, 66 MB | 2.0 s, in the autocorrect thread (all files read) | 0.27 s in a thread of its own (`store::read_since`, last 60 days) |
| Own words: the model's check | 6,310 candidates | 0.2 s every hour | 0.25 s once at start, 2 ms an hour after (`own_checked`) |
| Filtering candidates with the Mac's spell checker | 5,900 words | — | 13.7 s: dropped |

Word learning reads only its window too (`read_since`). The counter: D1's free plan writes
100,000 rows a day for the whole account, a pair costs about two, and a heavy typer sends ~200 a
day, so ~250 such sharers would fill it. So the app merges repeated pairs into one with a count
(`typo_share::merge`, `n`), and the counter keeps typo writes within a daily budget
(`KV_TYPO_ROWS_BUDGET`, default 30,000 rows), answering "try later" beyond it; the app then tries
the next day, and what already went out stays sent. Workers Paid: 50 million rows a month
included, then $1 per million (developers.cloudflare.com/d1/platform/pricing).

## Weekly

`scripts/typing-truth/weekly.sh` adds the week's typing, writes its truth and runs the analysis
and probe. A T3 task ("Autokorrektur: Wochenblick", Mondays 06:30) reads the results, proposes and
measures at most 3 rules, adds a row here and hands the branch to the release manager.

| Week | Typed words | Slips | Top kind | App fixed (swaps) | Note |
|---|---|---|---|---|---|
| to 3 Dec 2026 (all so far) | 90,482 | 2,370 | noun lower case (46 %) | 83 of 222 | first run |
| 2–9 Dec 2026 (Mac journal) | 47,199 | 1,234 | noun lower case (37 %) | 80 of 162 (+17 of 55 at the end) | missing letters up 12 → 18 %; giver rule on |

### 9 Dec 2026

Task: the weekly review (`weekly.sh`, truth by Claude Opus, 78 calls, 0 failed). All typing now
126,000 words, 3,083 slips. Shares this week against 3 Dec:

- **Grew:** a letter missing 12 → 18 % (224: inside 94, at the end 63, one of a double 39),
  umlaut or ß left out 2 → 4 % (44). **Fell:** noun in lower case 46 → 37 %, space slips 8 → 4 %.
- **Autocorrect leaves most:** nouns in lower case (254 left), swaps (77 + 37 at the end), a
  letter missing inside (61) and at the end (54: fü, tim, abou, getipp; the model fixes 9).
- **Autocorrect changed 382 right words** (truth): 277 English nouns capitalised in German
  sentences (claude, agent, hook, meeting: the truth is unsure there), 105 letters, of them ~85
  the user's own abbreviations written out on purpose (eig, vllt, evtl, wsl, bzgl).
- **Model fixes, app doesn't deliver (M10):** nouns 323 vs 199, swaps 125 vs 80, Shift held too
  long 30 vs 9 (UNd, ODer stayed), umlauts 22 vs 8, missing inside 50 vs 30: ~200 a week.
- **Measurement fix:** 206 of the model's 1,429 "right words changed" were the word itself
  (weiß → weiß, heißt → heißt), which the app already drops. `Typos::fixes` now drops them too.

Rules tried (replay on all typing, `scripts/typo-rules/replay.py`; truth, `analyse.py`):

| Rule (general form) | Typos fixed right | Fixed wrong | Right words changed | Kept? |
|---|---|---|---|---|
| Before (3 Dec rules) | 343 | 10 | 51 (truth: 1,223) | — |
| **A letter leaves only a word that isn't one** (`Rules::boundary_giver`): "abou the" was "about he"; the word giving the letter away across the space must not be a word itself | 344 | 9 | 51 (truth: 1,223) | **yes, on** |
| A non-word one letter short of a very common word (`Rules::last_letter`, zipf ≥ 5, 100× commoner than typed and 10× than the next): fü → für, abou → about, tha → that | 361 | 10 | 54 (truth: 1,247: nich, kanns, meh, seh) | no, switch off |
| Missing space split ("wielange", `rules_probe.py`) | 1 | 8 | 19 | no, as on 3 Dec |

The last-letter rule fixes 18 more but also takes clipped colloquial forms the writer means; it
needs a way to tell those apart (they recur, a slip rarely does the same way twice) before it can
go on.

