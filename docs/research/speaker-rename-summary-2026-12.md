# A renamed speaker in the summary (2026-12-03)

**Task** (Robin, 3 Dec 2026, a first-meeting bug): a speaker was taken for
colleague A. Robin named the speaker B; the transcript then said B, the
summary still A. "Ideal would be that a model does a quick pass and replaces
A with B in the summary, or a simple find-replace … this stuff should happen
automatically."

## What each path changed before (code read, 3 Dec 2026)

All renames in the app go through `voices::name_voice` (chip card, Sprecher
page, voice question) → `speakers::rename` →
`note::rename_speaker_in_markdown`. "Jemand anderes …" in the card is the
same rename with a typed name; there is no "split a speaker" in the app.
Merging = naming a speaker after someone who spoke already
(`join_same_names`).

| Part | Rename A→B | Merge A→B | Placeholder "Speaker 2"→B | "Kein Sprecher" |
|---|---|---|---|---|
| Transcript, participants, `segments.jsonl` | yes | yes | yes | lines removed |
| Task owners `**A**:` | yes | yes | yes | no |
| Summary prose, decisions, task text | **no** | **no** | yes (word by word) | no (P18) |
| Search index (tasks, decisions, text) | from the note, so as the note | same | same | same |
| Title, file name | no | no | no | no |
| Mail / Slack already sent | not again | not again | not again | not again |

The coach and `sokki ask` read the index and the note, so they follow the
note.

## How others do it (sources below)

- Fireflies: speakers are renamed in the transcript; the summary changes only
  when the owner picks "Regenerate Summary", which takes a few minutes.
- Otter: summaries can be regenerated after corrections; a regenerated
  summary overrides manual edits.
- Jump: the notes follow the new speaker labels after the meeting is
  reprocessed.
- Dovetail users ask for it: the summary doesn't know the speaker names and
  each paragraph has to be edited by hand.

None does it automatically, and the common route (regenerate) loses edits.

## What Sokki does now (`meeting_core::summary_names`, `meeting/summary_names.rs`)

After a rename the meeting shows "Zusammenfassung wird an den neuen Namen
angepasst …" and a background thread (one meeting at a time) runs:

1. **Replace** when the name is unambiguous: no other speaker shares a word
   of A's name, nobody says A's name in the transcript, and B didn't speak
   already. Whole words only ("Annabelle" stays), German genitive ("Annas" →
   "Bernds", "Klaus'"), English possessive, full/first/last name forms.
   No model, milliseconds.
2. **Model pass** when the name is ambiguous (another speaker shares a word
   of it, or someone says it in the meeting): the summary model the person
   set (built-in Gemma or their CLI, background band, its own temperature)
   gets the summary, the mapping, up to 12 lines B said and every line that
   says A. Its answer is accepted only when it keeps every line, heading,
   Markdown prefix and `<!-- t= -->` mark, and its word changes are names,
   small grammar words (und/hat/ihre/seine/…) or a verb form of a dropped
   word ("prüfen" → "prüft"). A refused answer gets one more try, told why.
   It waits for a meeting being processed and yields to recording.
   **Merge with a clear name** (B spoke already): Sokki replaces A by B
   itself, and the model only writes a name that now stands twice in a line
   once ("Bernd Kurz und Bernd Kurz prüfen" → "Bernd prüft"); it may not
   bring A back. No line with B twice: no model.
3. **New summary** when the model fails or is refused twice, only if
   the summary is still as Sokki wrote it (`summary-mark.txt` next to the
   audio, an FNV hash of the summary lines; meetings from before 3 Dec have
   no mark and count as edited). Otherwise step 1 regardless: the person said
   who it is.

Never touched: the title, the person's own notes ("Meine Notizen"), the
transcript. The result is written only when the summary is still what the
step started from and B is still a speaker (an "Undo" in between wins).
The index is updated afterwards (`local_index::sync_meeting`), so tasks,
decisions and search have B.

## Measurements (3 Dec 2026, made-up meeting, `scripts/night/test-speaker-summary.sh`)

| Check | Result |
|---|---|
| Unit tests `summary_names` (8: replace, genitive, first/last name, own notes/title untouched, plan, answer check, merge tidy, all steps) | pass |
| e2e without a model: rename, index (task owner), merge, Undo | PASS; rename from click to summary on disk 0.9–1.8 s (includes the Accessibility steps) |
| e2e with Gemma 4 E4B, 1st version (model decides which mentions mean the merged speaker) | first answer refused (it put another attendee into a line); the retry was accepted but kept the old name in a decision. The check let "no change" through, so the identity question went back to code |
| e2e with Gemma 4 E4B, final version (replace, then the model only tidies doubles) | PASS, first answer accepted, 13.2 s in the background incl. model start: "Tom Feld und Bernd Kurz prüfen die Kosten" → "Bernd prüft die Kosten." |
| e2e Undo after a merge | summary back as before; the finished job does not write again |
| `live::tests::turns_transcribed_during_the_call…` (sokki-engine) | failed once in the full run under load, passes alone: a timing test, unrelated |

## Not done, proposed to Robin

- Notes already mailed or posted are not sent again (P22). Proposal: one
  "Korrektur senden" to the same recipients.
- Title and file name keep an old name (P24).

## Sources

- Fireflies, "How to edit speaker labels or names in a transcript":
  https://guide.fireflies.ai/hc/en-us/articles/360020248198-How-to-Change-the-Names-of-Speakers
- Fireflies, "AI Meeting Summaries: View, Customize, Expand, Regenerate":
  https://guide.fireflies.ai/articles/9547055509-learn-about-the-fireflies-ai-meeting-summaries
- Otter editing speakers (walkthrough): https://gotranscript.com/public/editing-and-assigning-speakers-in-otter-transcripts
- Jump, "How and why to rename speakers": https://help.jumpapp.com/en/articles/9842619-how-and-why-to-rename-speakers
- Dovetail feedback: https://feedback.dovetail.com/feedback/p/auto-generate-summary-is-great-but-it-doesnt-know-the-speaker-names-yet
