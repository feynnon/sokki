# Spelling variant, typo or new word on the dictionary pill (Nov 2026)

**Date:** 30 Nov 2026.

**Task:** Robin, on the pill "Add **artefact** to Vocabulary?": he can't tell whether he spelled the word wrong or whether it is a real word that just isn't in Sokki's dictionary. The same with "optimising" (British; he mixes British and American spelling). "Topics like this keep popping up." Find out why such words are offered, measure what the offers really are, and design how the pill tells a spelling variant, a likely typo and a truly new word apart, plus where repeated misspellings show. Earlier pill work: `autocorrect-add-word-2026-11.md`.

## Why "artefact" and "optimising" were offered

- The pill checks a typed word with the Mac's spell checker (`NSSpellChecker`) in each of the user's `spoken_languages`. Robin's are `["en", "de"]`.
- On the Mac, the dictionary `en` is **American English**. British English is its own dictionary, `en_GB`; Sokki never asked it. The Mac has `en_GB, en, en_AU, en_IN, en_SG, en_ZA, en_NZ, en_CA, en_JP` and a single `de` (no `de_CH` or `de_AT`).
- Measured with a small Swift tool on 30 Nov:

| word | en (US) | en_GB | de |
|---|---|---|---|
| artefact | no | yes | no |
| optimising | no | yes | no |
| summarisation | no | yes | no |
| colour | no | yes | no |
| optimizing | yes | no | no |
| color | yes | no | yes |

- So every British spelling counted as unknown and went to the pill on its second typing. Robin's own Mac is set to British English (system language `en-GB`), so his other apps don't underline these words. Sokki was stricter than his Mac.

## What the offers were (Robin's log, counts only)

`dictionary_offers.jsonl`, 29 Nov 09:16 to 30 Nov 19:17: 126 events (67 first sightings, 39 filtered as typos, 12 offers, 6 declined, 1 added, 1 edited). The 12 offers were 11 distinct words:

| kind | offers | how judged |
|---|---|---|
| real word in another spelling (British) | 2 | known in `en_GB`, not in `en` or `de` |
| likely typo | 1–2 | one a 3-letter word with several one-letter guesses; one a brand name in the wrong case |
| truly new word | 7–8 | names, chat abbreviations, German compounds and colloquial forms |

"optimising" isn't among them: it was typed once at most in the logged time (first sightings are kept as hashes only), so its pill came earlier or from the first-sighting count.

The 39 events the typo filter caught (26 words): 18 were only the case of a known word (mostly German nouns typed in small letters), the rest two swapped letters. 11 of the 26 words were caught twice or more: repeated typos are real.

Autocorrect's own list (`autocorrect_fixes.jsonl`, 26–30 Nov): 640 fixes, 434 of them only the case. 186 distinct typo → fix pairs, 13 of them twice or more, 2 three times or more; 9 target words fixed three times or more.

## Which English dictionaries to add

Checking every English dictionary the Mac has would let typos through. Typos known to a dictionary that isn't American English, from Robin's 188 distinct fixed typos, the 26 filtered ones and 20 common English typos:

| dictionary | typos it knows |
|---|---|
| en_GB | 0 |
| en_AU, en_NZ | "seperate", "dei" (a German typo of "die") |
| en_SG | "teh", "occured" |

None of Robin's 188 fixed typos is known in any English dictionary. Sokki now checks **American and British English** (`SPELLING_VARIANTS` in `src-tauri/src/dictionary.rs`); the others stay out until a real case needs them. German has only one dictionary on the Mac.

## Telling the cases apart (built without UI, 30 Nov)

- **Variant:** a word that `en` doesn't know but `en_GB` does is never offered. It is noted as `variant` in `dictionary_offers.jsonl`. This would have removed 2 of the 11 offers.
- **Two spellings:** for each English word only one of the two knows, Sokki looks up its other spelling (the other dictionary's first guess at most two letters away, known there and not in the first: "organise" ↔ "organize") and counts both in `dictionary_two_ways.json` (app data folder only). The first time both have been typed, it notes `two_ways`. A word German knows too ("color") isn't counted. This is what a "pick one" pill would need.
- **Likely typo:** the silent typo filter stays as measured on 29 Nov (two swapped letters or only the case). A known word **one letter** away is now noted with each offer (`near`), not shown: on 29 Nov that rule matched 16 of 24 new words, and in Robin's 11 offers 7 had such a guess (both British words, the names, a chat abbreviation). It can't tell a typo from a name alone; with `near` in the log, how often an offer with one is declined can be counted.
- The checks run on the dictionary's own thread, not autocorrect's: autocorrect's loop waited on the spell checker before.

## Designs (canvas, page "Offen", 30 Nov)

Four versions, each with the pill for two spellings, a likely typo and a new word on a full Mac screen, and where repeated misspellings show:

- A "Die Pille sagt, warum" (recommended): a small tag names the case ("Two spellings", "Typo?", "New word"); a typo gets "Fix from now on"; a Vocabulary card lists repeated typos and words written two ways.
- B "Nur neue Wörter": no pill for variants or typos; a "Your spelling this week" card on the Vocabulary page.
- C "Eine Schreibweise": choose British, American or both once; Sokki rewrites the other spelling.
- D "Wörter zur Wahl": the pill only shows the word and its alternative as buttons; a 7-day "Typing record".

Robin's pick (30 Nov): **A**, with changes: "the way it's phrased, I don't know what the button does. It's more clear if I can click the 2 spellings directly … with the likely good writing highlighted in the blue." Also: no "…" after "Edit", and every pill shows how long it stays (a bar at its foot).

Second round of A (canvas board `Spelling-A2-Woerter-als-Knoepfe`):
- Two spellings and likely typo: the two words are the buttons, the likely right one blue with ⌃⌥W, the other with ⌃⌥E. Typo: the right word = Sokki corrects that typo automatically from now on; the typed word = it is right, into the Wörterbuch. Two spellings: the picked word is the one Sokki writes from now on.
- New word: as in the first round, "Edit" without dots (the shipped pill too).
- A 2 px bar at the pill's foot runs out over the 5 s; with the mouse over the pill it stays and the bar stops.

Third round of A (Robin, 30 Nov: a typo needs "something like 'known word: definitely' … because I might be uncertain"; for two spellings "it should ask whether to set US or british english, and keep that"), board `Spelling-A3-Bekanntes-Wort`, replacing the second round:
- Likely typo: "definitely · known word" (blue, ⌃⌥W) or "definately · as you typed" (⌃⌥E, into the Wörterbuch). After the blue button: "Sokki fixes definately → definitely from now on", with Undo.
- British or American: once Sokki sees both spellings, the pill asks once "Write English as British / American" (blue: the one typed more). Sokki then writes every English word that way (Backspace right after keeps the typed one); on the Vocabulary page it can be changed (British / American / Both). This replaces picking per word pair.

Not picked (removed from the canvas, 30 Nov): B (no pill for variants and typos, only a weekly card), C (choose British or American once, Sokki rewrites the other), D (the pill shows only the words, no label; its "words as buttons" went into A's second round).

## Sources

1. Apple, NSSpellChecker (`availableLanguages`, `checkSpelling(of:startingAt:language:…)`, `guesses(forWordRange:in:language:…)`): https://developer.apple.com/documentation/appkit/nsspellchecker
2. Own measurement, 30 Nov 2026: a Swift tool asking each Mac dictionary about Robin's logged offers and fixes (words not recorded here) and 20 common English typos.
3. Logs: `dictionary_offers.jsonl`, `autocorrect_fixes.jsonl` in `~/Library/Application Support/org.sokki.app/` (counts only).
4. Code: `src-tauri/src/dictionary.rs` (`spelling`, `english_form`, `one_letter_from`), `crates/sokki-journal/src/mac.rs` (`spell_known`, `spell_guesses`).

## Built (30 Nov 2026): A, third round

Robin: "Since there's many more americans, I'd put american first :D … ready to be implemented!"

- **New word:** the pill as before, with a "New word" tag; "Edit" without dots (all languages).
- **Likely typo:** when a known word is one letter away (`one_letter_from`), the pill shows "Typo? Which do you mean?" with "definitely · known word" (blue, ⌃⌥W: Sokki fixes this typo from now on, setting `typo_fixes`) and "definately · as you typed" (⌃⌥E: into the Wörterbuch). Afterwards "Sokki fixes definately → definitely from now on" with Undo.
- **British or American:** the first time a word from the pair list has been typed both ways and `english_spelling` isn't set, the pill asks "English spelling: Write English as [American · optimize] [British · optimise]". American is always first; the spelling typed more often is blue with ⌃⌥W. ✕ means "Both" (never asked again). Afterwards "American English from now on: optimise → optimize" with Undo (back to asking).
- **Rewriting:** the typo fixes and the other English spelling go to autocorrect as extra abbreviations (`dictionary::rewrites`): typed key by key, a capital kept, Backspace right after keeps the typed word once. A word in the Wörterbuch is never rewritten.
- **The pair list** (`src-tauri/data/english_spellings.tsv`, `scripts/english-spellings/build.sh`): 1,800 American → British pairs from American-British-English-Translator (MIT). Kept are the 1,374 the Mac knows on exactly one side and German knows in neither form, also with a capital. Dropped: 282 the Mac's British dictionary also knows in the American form (Oxford "-ize"), 68 German words ("Analyse", "Liter", "Kilometer", "Organisation", and oddly "Organise"), 66 others. So "organise" is never rewritten; "optimise", "artefact" and "behaviour" are.
- **Countdown:** a 2 px bar at the pill's foot runs out over the 5 s (`WORD_HOLD`). With the mouse over the pill it stops (grey); when the mouse leaves it starts from full again, as the pill's timer does. The pill window is 640 px wide (was 560).
- **Wörterbuch page:** a card "English spelling" (American / British / Both) and "Typos you repeat": typo fixes ("Fixed automatically", ✕ to stop) and typos Sokki noticed twice or more (swapped letters; only the case doesn't count) with "Fix from now on".
- **Translations:** the pill's new text is in all 26 languages; the Wörterbuch card is translated in English and German only, the other languages show the English text for now.
- **Tests:**
  - Rust `dictionary.rs` 14/14, including the pair list (no German word, also with a capital), rewrites per setting, and repeated typos.
  - Autocorrect engine `a_typo_fix_and_the_other_english_spelling_are_rewritten_like_abbreviations`.
  - Real Mac dictionaries `british_spellings_are_only_in_en_gb`.
  - Playwright `word-pill.spec.ts` 14/14 (5 new) and `spelling.spec.ts` 3/3. The whole suite: 196 passed.
- **Not tested without a person:** the pill after real typing, and autocorrect rewriting in a real app. Both need the keyboard; Robin's own typing is the first real test.
