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

Robin's pick: open.

## Sources

1. Apple, NSSpellChecker (`availableLanguages`, `checkSpelling(of:startingAt:language:…)`, `guesses(forWordRange:in:language:…)`): https://developer.apple.com/documentation/appkit/nsspellchecker
2. Own measurement, 30 Nov 2026: a Swift tool asking each Mac dictionary about Robin's logged offers and fixes (words not recorded here) and 20 common English typos.
3. Logs: `dictionary_offers.jsonl`, `autocorrect_fixes.jsonl` in `~/Library/Application Support/org.sokki.app/` (counts only).
4. Code: `src-tauri/src/dictionary.rs` (`spelling`, `english_form`, `one_letter_from`), `crates/sokki-journal/src/mac.rs` (`spell_known`, `spell_guesses`).
