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
| 15–22 Dec 2026 (Mac journal; 13 days since the last run, the 14 Dec one failed) | 28,522 | 944 | noun lower case (41 %) | 133 of 193 (+20 of 32 at the end) | app fixes 59 % of all slips, 40 % on 2–9 Dec; double-letter and umlaut-end rules on |
| 23–27 Dec 2026 (Mac journal, only the days since the last run) | 5,363 | 244 | noun lower case (45 %) | 33 of 54 | app fixes 46 % of all slips, down from 55 % by the same count: the cursor bug (M10), cause found and fixed; rare-swap and name rules on |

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

### 22 Dec 2026

Task: the weekly review (`weekly.sh`, truth by Claude Opus, 90 calls, 0 failed). The run of
14 Dec failed, so this one covers 13 days; the week row is its last 8. All typing now 176,745
words, 4,827 slips. Numbers corrected on 23 Dec after a second review (below).

**The data set was losing slips (fixed).** The app keeps only the last 256 KB of its fix log
(now back to 11 Dec). `build.py` rebuilt every paragraph from that log, so a slip autocorrect had
fixed before then counted as typed right, and its truth no longer matched. The raw text of
earlier builds was still in `truth-answers.jsonl`: 814 paragraphs with 1,484 fixes are back, 366
of them already lost on 9 Dec (that row and the 10 Dec baseline count too few slips). An earlier
raw text counts only if every word it changes is a known fix of that app: from the log, or from
the pairs of the runs of 3 and 9 Dec (`fix-pairs-old.tsv`). The first try took every raw text that
differed more, and brought back about 200 false slips from before M11 was fixed ("as" for "Das");
the second review caught it. Fixes of two words ("wi rhaben") before 11 Dec have no such evidence
and stay lost (about 14 on 2–9 Dec). Each build now keeps the fix log (`fixes.jsonl`), and
`truth.py` matches answers by id and raw text. Not recoverable: 9 Dec evening to 11 Dec 21:12.

Same measure on the corrected data (kinds grouped; case variants counted with their kind):

| | 2–9 Dec | 12–15 Dec | 15–22 Dec |
|---|---|---|---|
| Typed words | 49,155 | 14,651 | 28,522 |
| Slips (per 1,000 words) | 1,447 (29.4) | 518 (35.4) | 944 (33.1) |
| **App fixed, all slips** | **40 %** | **59 %** | **59 %** |
| Noun in lower case: share / app fixed | 40 % / 52 % | 40 % / 64 % | 41 % / 61 % |
| Swap: share / app fixed | 19 % / 52 % | 23 % / 69 % | 25 % / 70 % |
| Letter missing: share / app fixed | 17 % / 28 % | 15 % / 49 % | 13 % / 54 % |
| Umlaut or ß left out: share / app fixed | 4 % / 27 % | 1 % / 57 % | 2 % / 73 % |

- **Grew:** swaps 19 → 25 %. **Fell:** a letter missing 17 → 13 %, umlauts 4 → 2 %.
- **Autocorrect leaves most:** nouns in lower case (150), swaps (56), a letter missing at the end
  (24). In all typing the commonest letter slip the model leaves is fü (13 times).
- **Right words changed:** 409. 288 only in case (Call, Agent, Thread: the truth is unsure there),
  121 in letters, about 100 of them abbreviations written out on purpose (eig, wsl, vllt, evtl).
- **M10, the 10 Dec fix works:** fixes known but not applied fell from 23 to 15 % in T3 Code and
  from 20 to 14 % in all apps (12–22 Dec). What the model fixes and the app doesn't: nouns 282 vs
  228, swaps 178 vs 153. Letters missing inside a word: 37 and 37, no gap left.

Rules tried (default rules plus the new one):

| Rule (general form) | Slips fixed right (truth) | Fixed wrong | Right words changed in letters | Kept? |
|---|---|---|---|---|
| Before (10 Dec rules) | 2,812 of 4,493 | 47 | 152 of 171,527 | — |
| **One letter of a double left out** (`Rules::double_letter`): five times likelier than another missing letter; a form no dictionary has that is a common word with one letter doubled is a typo of it (solte, kanst, bischen, wolen). From 4 letters on, never for stretched words (seeehr); a form that passes for a word is only ever replaced by its doubled word, and nothing with a capital in mid-sentence is touched (names) | 2,828 (+16) | 47 | 152 | **yes, on** |
| … **and a non-word that ends in ä, ö, ü is cut off** (`Rules::last_letter`, 9 of 205,912 words in the German list end so): fü → für | 2,840 (+12) | 47 | 152 | **yes, on** |
| The same for non-words with any ending (before the data was corrected) | +13 | +3 | +7 (short forms, abbreviations: kla, Muc) | no |
| Noun after an article when the word is also a verb ("die kosten"), probe before the data was corrected | 14 after der/die/das | — | 198 ("das machen", "die haben") | no: needs the word after it |

- Public English sets (5,000 typos each): typing37k 1,913 → 1,914 right, 87 → 88 wrong; 136m
  2,170 → 2,172, 88 → 88. Right words changed: 2 and 3, as before.
- `replay.py`: 375 → 396 right, 11 wrong as before, "real word changed" 65 → 66. The one is
  Kanste → Kannste, which the word judge had labelled a word; the truth has it as a slip.
- The rules were tuned on the same typing they are measured on; the next week is the first test on
  new typing. "fü" alone is 12 of the 28 new right fixes.
- Words with a letter three times in a row: 134 meant and left, 34 slips (23 fixed), 1 meant and
  changed. No rule needed.
- German nouns with a capital in mid-sentence gain nothing from the double-letter rule: it can't
  tell them from names.
- The phone keyboard (`Typos.kt`) has neither rule (KNOWN_ISSUES M8).

### 28 Dec 2026

Task: the weekly review (`weekly.sh`, truth by Claude Opus, 10 calls, 0 failed). A quiet week, so
the table counts only 23–27 Dec, the days no earlier run had; `weekly.sh` itself takes seven days
(12,338 words, 462 slips, 48 % fixed) and overlaps the last run. Both columns below are counted the same way from
`analyse.py` (fixed = exactly the truth); the 22 Dec table counted a little looser (59 %). All typing now 182,108 words, 5,071
slips.

| | 15–22 Dec | 23–27 Dec |
|---|---|---|
| Typed words | 28,522 | 5,363 |
| Slips (per 1,000 words) | 944 (33.1) | 244 (45.5) |
| **App fixed, all slips** | **55 %** | **46 %** |
| Model alone would fix | 65 % | 64 % |
| Noun in lower case: share / app fixed | 41 % / 59 % | 45 % / 46 % |
| Swap: share / app fixed | 25 % / 68 % | 22 % / 61 % |
| Letter missing: share / app fixed | 13 % / 52 % | 12 % / 53 % |

- **Grew:** nouns in lower case 41 → 45 %; slips per 1,000 words 33 → 46. Small numbers: 244 slips.
- **Autocorrect leaves most:** nouns in lower case (54), swaps (18), a letter missing (13).
- **Right words changed:** 80: 61 only in case, 49 of them words the English dictionary has too
  (below); 14 abbreviations written out on purpose.
- **The model didn't get worse, the app delivered less (M10).** Known fixes not applied: 14 % on
  17–22 Dec, 25 % on 23–27 Dec (the same word reported again within 10 s counted once), 27 % in T3
  Code. It comes in blocks: 2 fixes made and 25 left between 16:00 and 17:00 on 27 Dec.

**Cause and fix.** T3 Code shows the cursor one character behind the text at the first look after a
key; Sokki corrects for that since 10 Dec. But when a letter and the space after it both came between
two looks, the text had grown by two and the cursor by one, and the check that ignores spaces at the
end took that as a fitting read. Sokki then kept a cursor one too far left, and as long as the cursor
kept showing late, no later read fitted: every word was "not seen typed". `on_key` now corrects the
cursor in that case too, and when a read still doesn't fit but the new characters stand in one clear
place just after the old cursor, the typed run starts again there. Tests (`tests/typing.rs`): both
patterns failed before and pass now, and a paste is still never taken for typing. Simulation
(`a_cursor_that_shows_after_the_text_still_fixes`): 1,390 → **1,440 of 1,440** typos fixed, 0 wrong;
the other two simulations unchanged. The real check is the share of `missed` after the release.

Rules tried (default rules plus the new one; truth on all typing; public sets 5,000 typos each):

| Rule (general form) | Slips fixed right (truth) | Fixed wrong | Right words changed in letters | typing37k right / wrong | 136m right / wrong | Kept? |
|---|---|---|---|---|---|---|
| Before (22 Dec rules) | 2,995 of 4,725 | 50 | 158 of 176,630 | 1,914 / 88 | 2,172 / 88 | — |
| **A rare form that is a 1,000× commoner word with two letters swapped** (`Rules::rare_swap`): doer → oder, weider → wieder, ncihts → nichts, dne → den. Also when the other language's dictionary or German word building has the form; needs 70 % of the probability instead of 95 %. Never for own words, words of the sentence's language ("a doer"; also a German noun typed in lower case), English verbs in German form, or listed names. A form **no dictionary has** may be an abbreviation or identifier (uint, lto): it needs 95 % as before, unless the swapped word is among the commonest (zipf 5.5) and 10,000× commoner | 3,038 (+43) | 52 | 157 (−1) | 1,918 / 90 | 2,179 / 89 | **yes, on** |
| **… and a short word (up to 6 letters) with a capital in mid-sentence never becomes a word without one** (`Rules::name_guard`): surnames, "Auth", "Eval", "Devs" stay. Only German capitals and the user's own words count as "with a capital", and in an English sentence words English only has with a capital (Monday); not the names the English dictionary lists beside a word (Mork is no More) | both rules: 3,036 (+41) | 51 | **151 (−7)** | 1,914 / 85 | 2,178 / 84 | **yes, on** |
| **A word only the English dictionary has gets no German capital** (`Rules::english_lower`: lead, thread, flow, but also there, please) | −3 | 0 | 0; 368 of 2,067 wrong capitals gone | — | — | **yes, on** since 29 Dec (the maintainer's pick) |

- **Abbreviations and identifiers (the review before the merge):** the first version asked 70 % for
  every form and changed uint → unit. On 7,249 names of commands, packages, modules and keywords,
  after "ich hab das auf", it changed 8 more than without the rule (ipcs → pics, lto → lot, odg →
  dog …); now 3, two of them typos anyway (dne, ncihts), the third ise → sie. aws was never hit: it
  is common enough (zipf 3.25). Price: 12 fixes fewer (schua, sned, 2 of 5 weider), 2 fewer wrong,
  1 right word more kept. Swapping only forms a dictionary has would leave 8 of the 41 extra fixes,
  95 % for all others 17. After "the", uint → unit still comes from the main rule, as before.
- The name rule alone: 6 right words kept, 2 fixes lost. In English it leaves a few more misspelled
  first names as typed (typing37k: 4 fixes fewer).
- Thresholds (first version): a share of 60 % fixes 16 more at 2 more wrong, 80 % 5 fewer at 4 fewer
  wrong. Forms up to zipf 4 give 4 more right (ide → die, asl → als), but common names and short
  forms live there.
- `replay.py`: 402 → 428 right, 11 wrong before and after, "real word changed" 66 before and after.
- All 366,000 dictionary words, in lower case after "ich habe": the swap rule changes 26, all rare
  English ones (hirer, nuder), none German.
- A second review (`merge-gate.sh` with `REVIEW=1`) found four cases before the merge, all fixed and
  tested: own words losing their capitals, an empty last line ending a word, German nouns typed in
  lower case, and an English first word of a message. A third found the abbreviations and names above
  and a space typed together with the empty line Claude's composer adds: the word wasn't fixed. A fourth: Mnoday stayed in English sentences, own words
  didn't compete with a swapped one, "Fur" became "Für" despite its capital, and a run started
  again after a late cursor forgot the keys still to show. A fifth: "doer" after words that don't say
  which language the sentence is in; now it stays. No change to any number here.
- Tuned on the same typing it is measured on; on 23–27 Dec alone it fixes 4 more and breaks none.
  The English sets were not tuned on: as many right or more (0, +6), fewer wrong (−3, −4).
- **English words in German sentences:** the maintainer types their capital himself 20 % of the time,
  against 62 % for German nouns, but has not taken back one of Sokki's ~120 such capitals either.
  **29 Dec: his pick is lower case; the rule is on.** Words the German dictionary has too (User, Link,
  Agent, Meeting) still get the capital. Tried: lower case also for words English uses 3× more often
  than German (wordfreq): 626 of 1,030 wrong capitals gone for 38 right ones lost, but it would hit
  German nouns the set hardly has (See, Held, Hang, Front, Patient). Not built.
- **After the release (0.2.176, 28 Dec, about 13:30; checked 29 Dec):** the app fixed 55 % of 418 slips
  on 28–29 Dec (46 % on 23–27 Dec; 28 Dec holds half a day of the old version), the model alone would
  fix 67 %. Known fixes not applied: 25 % → **11 %** (40 of 362), 9 % since 0.2.177.
- The 22 Dec rules on new typing: all 5 letters missing from a double were fixed, no right word lost.
- **Names after ":" or a line break (M13, asked for on 23 Dec):** in all typing the model changed
  no right word after a line break and one after ":" (a misspelling the truth kept). No rule needed.
- **Not worth a rule:** two-letter swaps (ot → to, fo → of). "fo" was "of" 6 times and "for" 3 times.
- The phone keyboard (`Typos.kt`) has neither rule (KNOWN_ISSUES M8).
