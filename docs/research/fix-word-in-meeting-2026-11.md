# Correcting a misheard word in a meeting (Nov 2026)

**Date:** 30 Nov 2026. Card `fix-word-in-meeting`.

**Task:** Robin saw a company name misheard in a meeting's summary: "Intuitiv würde ich das anklicken und korrigieren wollen, an dieser Stelle. Und dann sollte es überall berücksichtigt werden." Find out how someone finds this, what it changes (this meeting, older meetings, the vocabulary), whether the vocabulary fixes future transcription with Parakeet, and what happens with common words. Four designs, then build Robin's pick. All examples are made up ("Kolibri", heard as "Colibrie").

## What existed

- The Wörterbuch (`meetings.glossary`) goes into every summary prompt and, from 6 letters, into the fuzzy swap after recognition (`apply_custom_words`).
- "Heard as" pairs (`vocabulary_heard_as`, Wörterbuch page) are fixed exactly after recognition. Until now they came only from the hear test.
- Both run on meeting transcripts too, not only dictations: the meeting pipeline polishes each window's text with the same `post_process_transcription_text` (`meeting/process.rs`, `EngineTranscriber::polish`). So a word in the Wörterbuch already reaches future meetings.
- Nothing changed an existing note's text except the speaker rename (`rename_meeting_speaker`), and nothing in the reader said a word could be fixed.

## Does the vocabulary fix future transcription? (Parakeet)

Parakeet (transcribe-cpp) takes no word list or prompt, so the fix has to come after recognition. Measured on 30 Nov with 6 made-up company names in 4 German sentences each, spoken by 3 macOS voices (Anna, Eddy, Sandy), transcribed with `sokki transcribe` (Sokki 0.2.66, Parakeet). Set: `$SOKKI_EVALS/fix-word/` (README there); run: `$SOKKI_EVALS/runs/fix-word/parakeet-2026-11-30.json`.

| | right |
|---|---|
| Parakeet alone, all 72 places | 13 (18 %) |
| Heard forms per name and voice | 1–3; one name always the same ("Colibri" ×12), the others differ by voice ("Fenmora" / "Filmora", "Centafo" / "Centavo" / "Zintavo") |

The scenario: the person fixes the word in one meeting (one voice); the next meetings have other speakers (the other two voices), 144 places:

| Fix after recognition | right |
|---|---|
| none | 26 (18 %) |
| exact "heard as" learned from the one meeting | 70 (49 %) |
| fuzzy swap with the word in the Wörterbuch (threshold 0.18) | 96 (67 %) |
| both (what Sokki does) | 104 (72 %) |
| both, fuzzy also against the heard forms | 108 (75 %) |
| ordinary words swapped by mistake in the same sentences | 0 |

What still fails is mostly a first letter heard differently ("Plenwald" for "Brennwald", "Centafo" for "Zentavo"): too far for the fuzzy swap without breaking ordinary words. Each further correction adds one more heard form, so the rate rises with use. The last row (fuzzy against heard forms) adds a rule for +4 places; not built ("as few rules as possible").

Sources: `docs/research/word-learning-2026-11.md` (Parakeet takes no word list; the swap's false positives on real dictations), FluidAudio and NeMo word boosting as the later route (same doc).

## Decisions

- **Text replace, no new summary.** The summary is not written again: a new one would change wording, time marks and cited lines the person already read. The word is replaced as a whole word in the title, the summary (tasks and decisions are part of it) and the transcript; the person's own notes ("Meine Notizen") stay as typed. The search index and the tasks list update from the file.
- **Vocabulary:** the right word goes into the Wörterbuch with the heard form as a "heard as" pair (source `correction`). Both are listed on the Wörterbuch page and can be removed there.
- **Older meetings:** offered with the count of places and meetings, on by default (Robin, 30 Nov: "by default alle Häkchen gesetzt"); Undo takes them back too.
- **Undo:** restores the notes, titles and the Wörterbuch as they were (in memory, the last 20 corrections).
- **Common words** (the Mac's spell checker knows the heard word, e.g. "Kosten"): the card starts with "only this place", no other meetings and without the Wörterbuch, so a deliberate fix of one sentence doesn't rewrite every "Kosten". Matching is case-aware: "Kosten" never touches "kosten"; a word in small letters also matches its sentence-start capital.
- Logs carry counts only, never the words.

## Designs

Four versions on the canvas page "Offen" (30 Nov), each in the whole app: A select the word, then "Korrigieren ⌘E" and a card with three choices; B double-click and type over the word; C right-click, a list of every place to tick; D Sokki underlines names it doesn't know by itself. Recommended and built first: A, with C's right-click as a second way in.

**Robin picked A on 30 Nov**, with every box ticked by default. Dropped: B (typing over the word hides what else changes: other meetings, the Wörterbuch, and a double-click in a reader usually means "select"); C as the main way (a list of every place is slow for the usual case, a name wrong everywhere; its right-click stays as a second way into A); D (Sokki underlining names it doesn't know needs a confidence per word that Parakeet doesn't give, and would mark many right names; can come later on top of A).

## Built (30 Nov 2026)

- Select a word (1–3 words) in the summary or transcript: a small bar "Korrigieren ⌘E". Right-click on a word selects it and opens the card at once.
- The card: the right spelling (the word preselected), "In diesem Meeting" (with the count per part), "In anderen Meetings: N" (only when there are some; on), "Ins Wörterbuch" (on). "Ändern ↩", Esc closes. After it: "Korrigiert zu „Kolibri“ · Stellen: 8 · im Wörterbuch" with "Rückgängig ⌘Z" for 8 s.
- Code: `crates/meeting-core/src/fix_word.rs` (pure), `src-tauri/src/meeting/fix_word.rs` (commands), `src/components/settings/meetings/FixWord.tsx`.

## Tests (30 Nov 2026)

- Unit: `cargo test -p meeting-core fix_word` (whole words, own notes untouched, one place only, a small word at a sentence start, several words and umlauts, the parts agree with `split_note`).
- Playwright `tests/fix-word.spec.ts`, 6/6: the bar on a selected word (not on a whole sentence), the card's counts and defaults, the arguments sent, the corrected note and Undo ⌘Z, other meetings, right-click on a transcript word with "only this place" (index 2), a common word, Esc.
- Test app (`FIX_WORD="Colibri=Kolibri" scripts/test-meeting.sh`, made-up TTS meetings in `$SOKKI_EVALS/fix-word/meeting/`):
  - One meeting: 2 places fixed, "heard as" and Wörterbuch set; Undo brings back both places and removes both entries. 1.7 ms.
  - With an earlier meeting kept (`NOTES_DIR`): "other meetings 1", 4 places in 2 meetings, Undo restores both notes. 4.5 ms.
  - The next meeting with the same voice and the pair learned: the note says "Kolibri" by itself (the live transcript gets the fix too). With another voice, Parakeet wrote "Colipri" once (not fixed: too far, as measured above) and "Kolibri" once.
- Not tested without a person: the bar and card with a real mouse in the installed app (needs the front window; the Playwright tests drive the same UI headless).
