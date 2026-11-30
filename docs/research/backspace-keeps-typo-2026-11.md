# Backspace after a fix saved the user's own typo (Mac, 30 Nov 2026)

**Task.** Robin, 30 Nov 2026: "More than once, when I go back, delete characters, because
there was a typo I saw, I got a '… now saved' and I need to hit undo then." Find which signal
autocorrect reads as "keep what I typed", measure it on his data (counts only), fix it.

## What happened

Autocorrect's undo rule (`crates/sokki-autocorrect`, step 5): one Backspace right after a fix,
deleting exactly the space after the fixed word, put the typed word back, added it to
`autocorrect_kept_words.txt` (never fixed again, and known to the model as a word), and the
host saved it straight to the Wörterbuch with the "… saved" pill and an Undo
(`dictionary::kept`).

The signal can't tell "undo Sokki's fix" from "I saw my own typo while typing and went back":
the first Backspace of a hand correction is exactly that one key. Sokki swaps a word 15–60 ms
after the space, so the user, who looks at what they typed, doesn't see the fix before the
Backspace.

## Robin's data (autocorrect_fixes.jsonl, dictionary log; 26–30 Nov 2026)

| | count |
|---|---|
| fixes made | 697 |
| fixes undone with Backspace | 22 (3.2 %) |
| … within the same or the next second after the fix (log resolution: 1 s) | 22 of 22 |
| … whose restored word the Mac spell checker (de, en_US, en_GB) doesn't know | 18 of 22 |
| "… saved" pills since the pill exists (29 Nov) | 7 |
| … taken out with the pill's Undo, 2–5 s later | 7 of 7 |
| words on the kept list | 24, 19 unknown to the spell checker; the Undo left all 24 there |

So every save from this path was wrong, and the pill's Undo only took the word out of the
Wörterbuch: autocorrect still never fixed those typos again.

## Fix

- **Kept only once the word is ended as it is.** Backspace right after a fix still brings the
  typed word back at once (`Outcome::Reverted`), but nothing is kept yet. If the next change is
  a word-ending character right after the unchanged word, the word is kept
  (`Outcome::Undone`, as before). If the user deletes into the word or types onto it, it was
  their own typo: nothing is kept (`Outcome::Retyped`). No new threshold: the decision is
  what the user types next, not a time.
- **A kept word a letter from a known one is asked about, not saved.** `dictionary::kept` now
  runs on the dictionary's thread with the spell checker: a known word (or its other English
  spelling) needs no saving; a word one slip or one letter from the spell checker's guesses
  gets the ordinary "add?" pill; only other words are saved with the "… saved" pill.
- **The pill's Undo also takes the word off the kept list** (`sokki_autocorrect::forget_kept`;
  the autocorrect thread reloads the list every 5 s), so the typo is fixed again.
- `autocorrect_fixes.jsonl` gets `reverted` and `retyped` lines, to count how often each
  happens from now on.

Not changed: abbreviations, typo fixes and English spellings written out (`Restored`, "this
once") never kept anything.

## Tests

- `crates/sokki-autocorrect/tests/typing.rs`: Backspace, then the word ended (kept, also after
  a restart, and fixed again after `forget_kept`); Backspace on into the word and retyped
  (nothing kept, the typo still fixed next time); a letter typed onto the restored word.
- `src-tauri/src/dictionary.rs`: `kept_word` asks for a word a letter from a guess.
- Night run (needs the front window): `scripts/night/test-autocorrect-race.sh`, case `own`
  (`examples/race.rs`): type a typo and a space, Backspace back into it, fix it by hand; must
  end fixed, nothing kept.

## Cleanup

Robin's 24 kept words are listed only in his own session, never in the repo. A one-time
cleanup waits for his OK.

## Sources

- `~/Library/Application Support/org.sokki.app/autocorrect_fixes.jsonl`,
  `autocorrect_kept_words.txt`, `dictionary_offers.jsonl`, `~/Library/Logs/org.sokki.app/*.log`
  (counted on 30 Nov 2026, words not copied).
- Related: `autocorrect-add-word-2026-11.md`, `spelling-variants-2026-11.md`.
