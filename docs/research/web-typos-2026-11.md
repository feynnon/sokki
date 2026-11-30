# Autocorrect left "nciht": typos the word table counts as words (Mac, 30 Nov 2026)

**Task.** Robin, 30 Nov 2026: "sowas wie 'nciht' wird immer noch nicht von autocorrect
aufgegriffen aufm mac? … Ich will wissen warum." Find the cause, fix it, back every threshold
with his numbers (counts only, no text).

## Cause

The typo model (`crates/sokki-typos`) never changes a word it knows. "Known" includes any word
the frequency table rates zipf ≥ 3 (`COMMON`). That table is built from web text, where some
typos are common: "nciht" and "teh" both sit at zipf 3.25. So they passed as real words and
were left as typed, although neither the German nor the English dictionary has them. The pair
table knows them too ("<s> nciht"), so letting them compete with their own frequency was not
enough (the sentence start stayed at 57 %).

Ruled out, each checked:

| Suspect | Finding |
|---|---|
| kept list (Backspace bug, 0.2.77) | empty since the cleanup (30 Nov, 21:13); "nciht" was never on it |
| Vocabulary, Wörterbuch, declined words | not there |
| app exclusions | 18 of 20 "nciht"/"teh" were in T3 Code, where Sokki fixes other typos |
| language | autocorrect has no language setting; `spoken_languages` (en, de) is dictation's |
| seeing the word typed | the fix list has no "missed" line for it: the model said "leave it" |
| Mac spell checker | autocorrect doesn't use it. The dictionary pill does, and offered "nciht" as a typo of "nicht" 4 times on 30 Nov |

Other swaps from the brief, after "das ist"/"ich bin"/"ich habe" (QWERTY): dsa → das, ncoh →
noch, acuh → auch, adn → and were already fixed. "wiel" stays: weil, wie and viel are all one
slip away and the best gets 71–77 % of the vote (needs 95 %, KNOWN_ISSUES M4). "hcon" stays: no
common word one slip away holds more than 32 %.

## Robin's data (counts only)

- Typing journal 26–30 Nov 2026: 1,280 entries, 58,840 words. "nciht" 17 times, "teh" 3 times;
  18 in T3 Code, 1 Claude, 1 WhatsApp. None fixed.
- Fix list (`autocorrect_fixes.jsonl`): 1,006 lines; no line for either word.

## Fix

`Typos::web_typo`: a word only the frequency table knows (no dictionary form, not a Vocabulary
word) no longer counts as known when swapping two neighbouring letters gives a dictionary word
at least `WEB_TYPO_GAP` = 1.0 zipf (10×) more common. It then competes like any unknown word
and the usual 95 % vote decides. Such a word is also no longer a fix target ("ncith" went to
"nciht"). The gap is the one the model already uses for umlaut twins ("konnen" → "können").

## Measured (QWERTY, Robin's Vocabulary; before → after)

| Variant | Journal: new changes (typo → word / correct word changed) | Robin's texts, 47k words: new changes | de-clean-10k, 154,981 words | typing37k right / wrong | 136m right / wrong |
|---|---|---|---|---|---|
| before | – | – | 381 | 717 / 21 | 801 / 26 |
| any table-only word competes | +84 (29 / 55) | +35 | 433 (+52) | 728 / 24 | 814 / 28 |
| same, any slip, gap 1.0 | +55 (24 / 31) | +27 | 394 (+13) | 728 / 22 | 813 / 26 |
| same, any slip, gap 2.0 | +52 (23 / 29) | +27 | 384 (+3) | 728 / 22 | 812 / 26 |
| swap only, gap 0 | +24 (23 / 1) | +6 | 381 | 720 / 21 | 805 / 27 |
| **swap only, gap 1.0 (built)** | **+20 (20 / 0)** | **+5, all typos** | **381 (sentence mode)** | **720 / 21** | **805 / 26** |
| swap only, gap 2.0 | +21 (21 / 0) | +5 | 381 | 720 / 21 | 805 / 26 |

"Correct word changed" = the Mac spell checker (de, en_US, en_GB) knows the typed word. In
word-by-word mode de-clean shows 2 more changes, both "André" cut to "Andr" by the measuring
tokenizer; on whole sentences (`fixes`) the build changes nothing new. Labelled typos in Robin's
texts: 290 right / 6 wrong / 98 missed before and after (the labels hold only words the
model didn't know, so "nciht" isn't among them).

## Tests

- `crates/sokki-typos/tests/fixes.rs` `a_common_web_typo_no_dictionary_has_is_fixed` and
  `crates/sokki-autocorrect/tests/typing.rs` `a_swap_the_web_spells_often_is_still_fixed`:
  both fail before the change, pass after.
- Night run (types into the front window): `scripts/night/test-autocorrect-race.sh`, case
  `web` (`examples/race.rs`): "Das geht nciht so " in Chrome must end "nicht".

## Not done

The phone keyboard (`Typos.kt`) and the Python twin have the same gap (KNOWN_ISSUES M8).

## Sources

- `~/Library/Application Support/org.sokki.app/typing_log/`, `autocorrect_fixes.jsonl`,
  `autocorrect_kept_words.txt`, `dictionary_offers.jsonl`, `settings_store.json` (counted
  30 Nov 2026, no text copied).
- Eval sets: maintainer-typing, de-clean-10k, typing37k, 136m (`docs/evals.md`).
- Related: `mac-autocorrect-2026-11.md` ("The model's own misses"), `backspace-keeps-typo-2026-11.md`.
