# Adding an underlined word to the dictionary (Mac, Nov 2026)

**Date:** 26 Nov 2026.

**Task:** Robin sees words underlined while typing on the Mac and wants to add them to "the dict" right away. Find out what underlines them, what "the dict" should be, and how Sokki can add a word so it is never underlined and never "corrected" again. UX first (four versions), then build.

## Findings

- **What underlines:** macOS's own spell checker (NSSpellChecker), not Sokki. Chrome and Electron apps (Slack, Claude) on the Mac ask the same system spell checker, so the red line looks the same everywhere. Sokki's autocorrect (`crates/sokki-autocorrect`) never draws anything; it only replaces a word after the space.
- **Sokki can teach macOS a word:** `NSSpellChecker.learnWord` from Sokki's process. Tested with a made-up word from a small command-line tool: before, the checker called it unknown; after `learnWord`, a *second, separate* process called it known (the word lives in the system's spelling service, shared by every app); `unlearnWord` took it out again. Robin's `~/Library/Spelling/LocalDictionary` is empty: he has never used "Learn Spelling".
- **Not yet checked:** whether a word already underlined in an open Chrome field loses its line at once or only once the text is edited again (needs a front window; night run).
- **Sokki has three word lists today, not synced:**
  1. Wörterbuch (`meetings.glossary`, plus `custom_words`) and learned words (`vocabulary_learned`), for dictation and summaries.
  2. `autocorrect_kept_words.txt`: words kept by undoing a fix with Backspace. Only autocorrect reads it.
  3. macOS's learned words. Sokki writes none.
  So a word in the Wörterbuch is still underlined by macOS, and autocorrect doesn't know it.
- **"The dict" should be one list:** the Wörterbuch. Adding a word there also teaches it to macOS (no underline in any app) and to autocorrect (never changed). Removing it removes it from all three.
- **Word learning** (`learn_words.rs`) takes candidates only among words the spell checker *doesn't* know, and skips everything already in the Wörterbuch or rejected. A word taught to macOS is therefore never a learning candidate again, which is right.

## Caveats from the neighbouring sessions (26 Nov)

- Autocorrect: `Lexicon::set_personal` replaces the whole set, so pass kept + dictionary words together on every reload; keep the Backspace skip list to kept words only. Personal words are also *fix targets* (a typo one letter from a name can become the name): measure on the eval sets in `mac-autocorrect-2026-11.md` before shipping.
- Word learning: learned words aren't proven precise yet (4 of 8 "add" verdicts wrong in the first real check), so only words the user adds go to macOS at once; learned words only after review or behind a switch. Removing a word must call `unlearnWord`. Test mode (`SOKKI_TEST_MIC`, `org.sokki.test`) must never call `learnWord`: it would write made-up test names into the real Mac dictionary.

## UX: four versions

Drawn on the "Sokki app" canvas, page "Offen" (boards `Wort-1-Kuerzel` … `Wort-4-Von-selbst`): 1 a shortcut on the word at the cursor, 2 a small pill after an underlined word Sokki saw typed (and after an undone fix), 3 underlined words of the focused field in Sokki's menu bar menu, 4 learned automatically after the second identical use. Robin's pick (27 Nov 2026): **2**, "bei mir aktiv, bei allen anderen noch aus".

## Built (27 Nov 2026)

- Switch `autocorrect_add_words` (Settings › Typing, below autocorrect; off by default, on for Robin).
- Autocorrect reports every word typed key by key that it leaves (`Outcome::Typed`). If the Mac's spell checker doesn't know it and it isn't in the Wörterbuch, a pill shows where the dictation pill sits for 4 s: "Quorbit ins Wörterbuch?" with ⌃⌥W, "Hinzufügen" and ✕. Each word only once per run; ✕ never again (`dictionary_declined_words.txt`). Never over a dictation.
- ⌃⌥W is caught by Sokki's keyboard hook only while the pill shows (`sokki_keys::catch_key`); the rest of the time it is the app's.
- A fix undone with Backspace puts the typed word in the Wörterbuch right away, with "Rückgängig" on the pill.
- One dictionary: the Wörterbuch (`meetings.glossary`). With the switch on, Sokki teaches its words to the Mac's spell checker within 2 s of any change (the page, the pill, `sokki config`) and takes back what is removed; switched off, it takes back everything it taught (`spelling_taught_words.txt`; words the user taught macOS by hand are never touched). Learned words (`vocabulary_learned`) are not taught.
- Tests: engine `a_word_typed_key_by_key_with_no_fix_is_reported_for_the_dictionary_offer`; hook `a_caught_key_needs_its_exact_modifiers_and_ends`; `dictionary.rs` unit tests (3); Playwright `tests/word-pill.spec.ts` (5); end to end in a test app `scripts/test-word-pill.sh` (6/6 on 27 Nov: three words taught, one taken back on removal, all taken back with the switch off, the real Mac's dictionary untouched, no word in the log).
- Not tested without a person yet: the pill after real typing (autocorrect is off in test mode; needs a keyboard), and whether Chrome drops an existing underline at once.

## Changed after first use (29 Nov 2026)

**Task:** Robin, after two days with the pill: he likes it, but "da waren auch einige eindeutige typos dabei. Zuletzt auch \"LEsbar\"", and suggests offering a word only once it is typed a second time.

**Result:** Up to 29 Nov the pill offered 11 words; 2 were added, 1 declined (counts from Sokki's log, which by design names no words, so which typos were offered can't be read back). Now:
- A word is offered only the second time it is typed (any case, also across restarts). The first sighting is kept as a hash only, in `dictionary_seen_words.txt` (at most 5,000, oldest dropped), so the typed words never sit on disk. A typo is rarely typed the same way twice; a name or term you use is.
- Two capitals followed by small letters ("LEsbar") is a slip on Shift, never offered. Words in all capitals ("NASA") and "iPhone" still are.
- Unchanged: a fix undone with Backspace adds the word at once (that is a deliberate choice, not a typo).
- Tests: `offers_a_word_only_the_second_time_it_is_typed`, `a_slip_on_shift_is_no_word` in `dictionary.rs`.

## Second round of feedback (29 Nov 2026)

**Task:** Robin, after a day with the pill: hold it a bit longer (5 s), keep it while the mouse is over it, remember a declined word, and "vor allem typos vorgeschlagen … Wir tracken hoffentlich welche Wörter vorgeschlagen wurden".

**Result:**
- The pill holds 5 s (was 4 s), and stays while the mouse is over it; the 5 s start again when it leaves. ⌃⌥W works as long as it shows.
- Declined (✕) was already remembered across restarts (`dictionary_declined_words.txt`); it now also goes on the Wörterbuch's "never learn" list, so word learning never picks it either.
- Every suggestion is noted with what became of it, in `dictionary_offers.jsonl` in the app data folder only (typed words; never in Sokki's log, a report or the repo): `offered`, `added`, `declined` (offered with neither: faded unanswered), `typo` (filtered, with the known word), `first_seen` (counted only, no word). Before 29 Nov only counts exist: 21 offers in the log by 29 Nov 07:47, which words isn't known.
- New filter: a word the Mac's spell checker guesses as a known word with only a slip is a typo, never offered. Measured on 29 Nov with the Mac's de+en guesses, 16 made-up typos and 24 real new words (names, product and tech terms, "eig", "wsl"):

| Rule | typos caught | new words wrongly caught |
|---|---|---|
| any one letter wrong, missing, extra, or two swapped | 16 of 16 | 16 of 24 (Tauri, Sokki, Gemma, Ollama, Vercel, eig, wsl …) |
| two neighbours swapped, or only the case (guess written normally) | 15 of 16 | 1 of 24 (Tauri: guess "Tarui") |

  The second rule ships; the one typo it misses (a missing letter) still needs the second typing to show up. With the log, the rule can be checked on Robin's real suggestions after a few days.
- Tests: `a_word_one_slip_from_a_known_one_is_a_typo` (dictionary.rs), Playwright `the pill stays while the mouse is over it` (6/6).
- Second-time rule checked in the installed 0.2.44 (29 Nov 08:47): a first sighting stored as one hash, no plain word, no pill.

## Abbreviations (29 Nov 2026)

**Task:** Robin: "Ich hab so Wörter die ich als Kurzform schreibe: wsl -> wahrscheinlich, eig -> eigentlich … cooler fände ich, wenn eig automatisch zu eigentlich geschrieben wird. Wie könnten wir sowas enablen, mit ner guten UX?" Four designs on the canvas (boards `Abk-1-An-der-Pille` … `Abk-4-Mit-Tab`); Robin picked the recommendation, 1 (pill) plus the list from 3 (29 Nov).

**Built:**
- Setting `abbreviations` (short, long). Autocorrect writes a short form out when it is typed key by key and ended by a space or punctuation, before any typo fix. A short form in small letters takes the typed capitals ("Eig" → "Eigentlich", "EIG" → "EIGENTLICH"); one with capitals of its own ("mMn") only matches as written. Backspace right after brings the short form back this once (`Outcome::Restored`; nothing is kept, unlike an undone fix). Pasted or dictated short forms stay.
- The pill: for a new word of 2 to 5 small letters with a guess for the long form, a third button "Abkürzung …" shows "eig → eigentlich" with "Sichern"; then "eig → eigentlich, ab jetzt" with Undo. The guess: a common German short form (`STARTER_ABBREVIATIONS`), else the Mac spell checker's first completion that is at least 3 letters longer. The pill's window can't take typing (a non-activating panel), so a different long form is set on the Wörterbuch page.
- Wörterbuch page: section "Abkürzungen" (add as "kurz = lang", also → or ->), suggestions (the starter list) with one click, "N aus macOS übernehmen" (System Settings › Keyboard › Text Replacements, read from `~/Library/KeyboardServices/TextReplacements.db`, read only; one-word shortcuts), and an arrow on every short word of the list ("eig") to make it an abbreviation with the guess. A short form leaves the word list.
- Short forms are never offered as new words, and with `autocorrect_add_words` on they are taught to the Mac's spell checker (no underline).
- Works where autocorrect works: not in Apple's own apps (`allowed`), where macOS's own text replacements do the same.
- Tests: engine `tests/typing.rs` (4: written out after space and comma, capitals, Backspace only this once, a longer word starting the same stays); `dictionary.rs` `abbreviation_short_forms_are_in_the_dictionary_and_taught`; Playwright `tests/word-pill.spec.ts` (2 new) and `tests/abbreviations.spec.ts` (3); end to end in a test app `scripts/test-word-pill.sh` (short form taught and taken back with the switch, the real Mac dictionary untouched, the log names no word).

## Correcting a word before adding it (29 Nov 2026)

**Task:** Robin, on the pill "Add omarchy to Vocabulary?": "I had it written with not capital O, so I don't want to add it like that. can we make it such, that I can correct it before adding?" Four designs on the canvas (`Schreibweise-1-Gross-Klein` … `Schreibweise-4-Im-Woerterbuch`). Checked first: typing in the pill itself is possible (a non-activating NSPanel may become key without activating Sokki, like Spotlight; `can_become_key_window` is off today). Robin picked 4: "Für Dummys wie mich perfekt. Ist am klarsten."

**Built:** the offer pill has "Bearbeiten …" with ⌃⌥E (both keys always shown as a chip at their button, Robin's rule A). It hides the pill, opens Sokki on the Wörterbuch page and puts the word in the add field, selected: type the right spelling, Enter. The keyboard hook now catches several keys at once (`sokki_keys::catch_key`). The pill window is 560 px wide (transparent) to fit "Hinzufügen ⌃⌥W", "Bearbeiten … ⌃⌥E" and "Abkürzung …". An edit is noted in `dictionary_offers.jsonl` as `edit`.

**Tests:** hook `a_caught_key_needs_its_exact_modifiers_and_ends` (two keys at once); Playwright `the word can be corrected in the Wörterbuch first` and `a word from the pill's Bearbeiten waits in the field, selected`.

## Designs not picked (removed from the canvas, 29 Nov 2026)

- Word to the Wörterbuch, picked 2 (pill after the word, 27 Nov). Not picked: 1 (a shortcut on the word at the cursor), 3 (underlined words in the menu bar menu), 4 (learned by itself after the second use; learned words were not precise enough yet, 4 of 8 wrong in the first check).
- Abbreviations, picked 1 (pill) plus the list from 3 (29 Nov). Not picked: 2 (learns short forms by itself), 4 (confirm with Tab first). From 3 only the Wörterbuch list was kept.
- Correcting a word before adding it, picked 4 (Bearbeiten in the Wörterbuch, 29 Nov: "Für Dummys wie mich perfekt. Ist am klarsten."). Not picked: 1 (upper/lower case in one click), 2 (click the word in the pill and type), 3 (Sokki suggests the spelling).
- Hinzufügen button with its key, picked A (key chip inside the button, Robin's rule A, 29 Nov). B, C and D (the other key-hint styles) were not picked, with the shortcut rule (see `shortcut-hints-2026-11.md`).

## Sources

1. Apple, NSSpellChecker (`learnWord(_:)`, `unlearnWord(_:)`, `hasLearnedWord(_:)`): https://developer.apple.com/documentation/appkit/nsspellchecker
2. Chromium uses the platform spell checker on macOS: https://chromium.googlesource.com/chromium/src/+/main/components/spellcheck/browser/spellcheck_platform_mac.mm
3. Own test, 26 Nov 2026: a Swift tool calling `learnWord` / `unlearnWord` on a made-up word, checked from a second process.
4. Code: `crates/sokki-autocorrect/src/lib.rs` (kept words), `src-tauri/src/learn_words.rs`, `crates/sokki-journal/src/mac.rs` (`spell_known`).

## Filter check, 3 Dec 2026 (release manager)

Task: count the dictionary pill's events on Robin's Mac a few days after
0.2.46–0.2.49 and judge whether `autocorrect_add_words` can be on for
everyone. Source: `dictionary_offers.jsonl` on that Mac, 29 Nov – 2 Dec 2026
(counts only, no words).

| Event | Count |
|---|---|
| first_seen | 107 |
| typo (filtered, never offered) | 68 |
| offered | 19 |
| added | 2 |
| declined | 7 |
| edit | 1 |
| variant | 8 |
| kept_judged (LLM word judge) | 5 |
| kept_asked | 1 |
| two_ways / fix | 1 / 1 |

- Of 19 offers, 10 faded without a reaction, 7 were declined, 2 added.
- 7 of 19 offers lie within edit distance 2 of a known word (`near`), so
  about a third of what still reaches the pill looks like a typo.
- The filter already holds back 68 typos before any offer.
- Since 0.2.100 (2 Dec) the switch is on for everyone (Robin's decision) and
  the LLM word judge decides most words without a pill; the pill counts above
  are mostly from before that. Next check: the same counts a week after
  0.2.100.
