# Autocorrect out of the box: why obvious typos were left, and what fixes more (10 Dec 2026)

**Task.** Robin, 10 Dec 2026: "how many IMO easy to catch typos are still being left along, like
… 'chacne' -> Clear typo of chance. How could it be that this typo is not being caught
automatically, in just the vanilla version of our app, without any LLM based learning on top?"
Find why, measure the baseline on a fixed set of real typos (public English and German sets, the
maintainer's own privately), improve it without a language model, and measure before and after.
Every rule must fix real cases; wrong fixes are expensive.

## Why "chacne" stayed

Not the model. The Mac model (`crates/sokki-typos`) fixes "chacne" in every sentence. The fix log
(`autocorrect_fixes.jsonl`) has it: `missed`, "edit not seen typed", in T3 Code (KNOWN_ISSUES M10).

| 5–10 Dec 2026, Robin's Mac | Fixed | Known but not applied ("missed") |
|---|---|---|
| T3 Code | 786 | 234 |
| Slack | 20 | 9 |
| Chrome, WhatsApp | 97 | 2 |
| **All** | **903** | **229 (20 % of the fixes Sokki knew)** |

**Cause.** Sokki fixes a word only if every letter of it came in key by key: each read of the
field must show the last read's text plus the new keys, at the cursor. T3 Code's composer (a rich
editor in an Electron app) shows a typed key in the text a few ms *before* the cursor moves past
it. Such a read doesn't fit (the new letter sits after the cursor), so the word's typed run breaks
and the fix is logged as missed. The app's debug log shows the pattern: 63 of the 140 broken runs in the
current log files (9–10 Dec) are "text one letter longer, all of the old text kept, cursor one behind".

**Reproduced** in the typing simulation (`crates/sokki-autocorrect/tests/fast_typing.rs`, new
`App::sel_lag`): the cursor shows 3, 8 or 15 ms after the text, 8–20 keys a second, 720 runs,
made-up sentence with two typos. Sokki before: **305 of 1,440 typos fixed** (21 %), the rest
logged as missed, with the same three reasons as Robin's log.

**Fix** (`Autocorrect::on_key`): when all that changed since the last read is characters added
exactly at the last cursor, and the cursor shows before their end, the cursor is taken as after
them. A fix is still typed only once a read of the field shows the cursor where it should be (the
existing check before every swap), so a wrong guess can only leave a word, never change a wrong
one. A first try (wait and read again until the cursor catches up) fixed 944 of 1,440: the user
often types the next letter before the cursor shows the space.

| Simulation | Before | After |
|---|---|---|
| Cursor 3–15 ms behind the text (new) | 305 of 1,440 | **1,390 of 1,440**, 0 runs wrong |
| Fast typing, 0–30 ms lag (existing) | 1,600 of 1,600 | 1,600 of 1,600, 0 wrong |
| Typing above other lines (existing) | 1,974 of 2,400 | 1,980 of 2,400, 0 wrong |

Not testable in the background on the real app: it needs real keys in T3 Code's composer. The
check after the release is the fix log: the share of `missed` in T3 Code (23 % before).

## The model itself: baseline

`scripts/autocorrect-baseline/score.py <sokki-typos binary> <label>`: the Mac model with its
default switches, as if every word were typed in its sentence.

- **typing37k** (public, English, phone typing, Aalto): 5,000 typos and 5,000 right words, fixed
  sample, seed 1210, QWERTY.
- **136m** (public, English, physical keyboards, Aalto): the same.
- **typing-truth** (private, mostly German, the maintainer's Mac and phone typing to 9 Dec, truth
  written by Claude): 2,843 one-word slips, 122,280 right words typed key by key.

The GitHub Typo Corpus (German) was planned but its download is gone (404, 10 Dec 2026).

| Before | typing37k | 136m | typing-truth |
|---|---|---|---|
| Typos fixed right (letters) | 1,833 (36.7 %) | 2,103 (42.1 %) | 1,660 (58.4 %) |
| … also in the right case | 1,692 | 1,972 | 1,625 |
| Typos changed to another wrong word | 71 | 73 | 28 |
| Right words changed in letters | 2 (0.04 %) | 3 (0.06 %) | 91 (0.07 %) |

What the English sets leave (typing37k / 136m, 5,000 typos each): 2,248 / 2,005 are typed as
another real word (then → when, of → if, sent → send); no word list can see those, they need the
sentence. 598 / 581 are non-words one slip from a word; most have two or more likely words
(hasd: has or had; espect: expect, respect, aspect) and stay because the model wants 95 % of the
probability. 250 / 238 are two or more slips.

## Two model changes

1. **The spelling of the sentence's language** (`Rules::sentence_spelling`). "chacne" became
   "Chance", the German noun, also in an English sentence: the fix took the first spelling any
   dictionary lists. It now takes the spelling of the sentence's language, and a word typed in
   lower case takes a lower-case form (English lists names: Chance, More; "omore" became "More").
   Letters unchanged, only case:

   | Right case | typing37k | 136m | typing-truth |
   |---|---|---|---|
   | Better | 93 | 105 | 16 |
   | Worse | 11 (names typed lower case: jhon → john) | 5 | 0 |

2. **A form the web never writes is fixed more boldly** (`Rules::bold_nonword`). A typed word that
   no dictionary has, the frequency table has never seen (zipf 0), no German rule builds, at least
   4 letters, takes the best word one slip away with 80 % of the probability instead of 95 %, if
   that word is common (zipf ≥ 4).

   | Variant (on top of 1) | typing37k right / wrong | 136m right / wrong | typing-truth right / wrong / right words changed |
   |---|---|---|---|
   | none | 1,833 / 71 | 2,103 / 73 | 1,660 / 28 / 91 |
   | **0.8, zipf 0 (on)** | **1,913 / 87** | **2,170 / 88** | **1,679 / 33 / 94** |
   | 0.7, zipf 0 | 1,930 / 101 | 2,186 / 101 | 1,681 / 38 / 103 |
   | 0.6, zipf 0 | 1,939 / 109 | 2,197 / 112 | 1,683 / 42 / 110 |
   | 0.8, also rare web forms (zipf ≤ 2.5) | 1,959 / 106 | 2,218 / 98 | 1,704 / 35 / 113 |
   | 0.9, zipf ≤ 2.5 | 1,899 / 86 | 2,166 / 82 | 1,687 / 32 / 100 |

   Picked 0.8 at zipf 0: on the maintainer's typing it fixes 19 more slips for 3 right words
   changed (a surname, an English tech word, a misspelt joke word). Rare web forms (zipf ≤ 2.5)
   would fix 44 more but change 22 right words, most of them names and product names the web
   knows a little. Lower shares (0.7, 0.6) changed a model name and other tech words.

## Before and after, model only

| | typing37k | 136m | typing-truth |
|---|---|---|---|
| Typos fixed right | 1,833 → **1,913** (+1.6 pts) | 2,103 → **2,170** (+1.3 pts) | 1,660 → **1,679** (+0.7 pts) |
| … in the right case | 1,692 → **1,850** | 1,972 → **2,139** | 1,625 → **1,658** |
| Changed to another wrong word | 71 → 87 | 73 → 88 | 28 → 33 |
| Right words changed in letters | 2 → 2 | 3 → 3 | 91 → 94 (of 122,280) |

The big lever is not the model but the fix the app actually applies (M10, above): before, one in
five fixes the model knew never reached the text in T3 Code.

## Not done

- Real-word typos (then → when): need the sentence, i.e. a language model; the word judge and
  learning cover the user's own repeated ones.
- The phone keyboard (`Typos.kt`) has neither model change; `tools/parity.py` differs on them.
- Keyboard layout: the English sets are scored with QWERTY, the maintainer's with QWERTZ (the
  default). Sokki doesn't read the Mac's layout yet.

Sources: typing37k, userinterfaces.aalto.fi/typing37k; 136M keystrokes,
userinterfaces.aalto.fi/136Mkeystrokes; GitHub Typo Corpus, github.com/mhagiwara/github-typo-corpus
(download 404 on 10 Dec 2026); code: `crates/sokki-autocorrect/src/lib.rs` (`on_key`),
`crates/sokki-typos/src/lib.rs` (`Rules`); earlier notes: `typo-rules-2026-12.md`,
`typing-truth-2026-12.md`, `autocorrect-typing-race-2026-11.md`. Run files (private):
`$SOKKI_EVALS/runs/autocorrect-baseline/`.
