# What the index holds, and what to add (review, 29 Nov 2026)

**Task (Robin, 29 Nov 2026):** "review the data we have and review the data
structure that is available now? What else might we want to add in there?
Some data enrichments that would be very nice to have?" Read on Robin's
Mac with `sokki sql` and the app's data files, counts only. Builds on
`memory-layer-2026-11.md` (the three metadata tiers) and
`second-brain-2026-11.md` (the phases).

## What is there (index schema 2, Sokki 0.2.39)

| Data | Count | Complete? |
|---|---|---|
| Meetings | 43, 11.4 h, since 17 Nov | audio kept for all 43; online flag for 21; app missing for 15 |
| Turns | 2,693 | every turn has a time; 839 (31 %) are "Speaker N" with no person; mic or call side for 496 (6 meetings, since the sidecar on 26 Nov; IX16) |
| Summary bullets | 184 | – |
| Tasks | 58 | all open, none done (IX11); 7 without owner, 16 with an owner who is no known person; 57 with a quote found in the transcript |
| Decisions | 58 | all with a quote found in the transcript |
| People | 8 | 3 heard in one meeting only; no email |
| Dictations | 39, 20–26 Nov | language 0 of 39, cleaned text 1 of 39, target app 0 of 39 (none dictated since it exists; IX17) |
| Own notes, hook items | 0, 0 | features not used yet |

Fixed on the way: speakers per meeting needed a join on `m:<id>`; the new
view `meeting_people` joins on `meeting_id` like the others (IX15).

## In Sokki's files but not in the index

- `meetings/index.json`: `warnings` (6 meetings: the app quit during it 4×,
  the mic stopped 2×), `mailed` (3 summaries sent), `title_by_hand`,
  `title_provisional`.
- `meetings/<id>/speakers.json`: a voice embedding per speaker, 104
  speakers in 43 meetings.
- `voice-profiles.json`: named voices with emails and when each was last heard.
- The calendar event: Sokki reads it live (EventKit) and matches it to the
  recording for the reminder and the mail recipients
  (`crates/meeting-mail/src/calendar.rs`: title, attendees with emails,
  organizer, notes, link), but keeps none of it with the meeting.
- Settings: glossary, custom words, learned vocabulary.
- The typing journal stays out by design (`second-brain-2026-11.md`).

## Enrichments, most useful first

| # | What | Gives | Made by | Cost |
|---|---|---|---|---|
| 1 | Calendar event per meeting: keep the event Sokki already matches (title, attendees with emails, organizer, agenda) with the meeting, and index it | who was invited (also those who didn't speak), names for "Speaker N", every meeting of a series, people ↔ email; planned tier 0 | code; the matching exists | small to medium |
| 2 | Name old "Speaker N" turns: match the stored `speakers.json` embeddings against the named voice profiles, as suggestions (`name_confirmed = 0`) | 839 turns could get a person | code | small; speaker-names' area |
| 3 | Due dates on tasks: `due_text` from the summary, the date worked out in code ("bis Freitag" → a date) | "what's due this week"; planned tier 1 | Gemma, checked by code | needs a summary eval |
| 4 | Quality flags on `meetings`: warnings, title by hand or provisional | an agent knows a transcript is cut short | code | tiny |
| 5 | Email on `people`, from the voice profiles | from a meeting to the mail thread or CRM | code | tiny |
| 6 | Shared status: when and where a summary went (mail, Slack) | "which summaries did I send?" | code | tiny |
| 7 | Meeting threads: the previous and next meeting with the same people | "what did we say last time?" | SQL view | tiny |
| 8 | Task status over time: done when the note's box is ticked, or a later meeting says so (with a checked quote), or `sokki item done` | tasks stop piling up as open (IX11) | code, later Gemma | medium |
| 9 | Language per meeting, turn and dictation | filters, the right search mode | code or the ASR model | small (IX17) |
| 10 | Terms: glossary and learned words as a table | correct spelling of names in queries | code | tiny |
| 11 | Meeting type, key phrases, open questions | browsing by topic; planned tier 2 | Gemma | after an eval |

Left out, as in the earlier research: sentiment, relation triples (F1
0.55–0.73 at 7–8B), and embeddings until the private eval asks for them.

## Sources

The index and data files on Robin's Mac, read 29 Nov 2026 with
`sokki sql` and keys-only Python (no text read out); `memory-layer-2026-11.md`;
`second-brain-2026-11.md`; KNOWN_ISSUES IX11, IX15–IX17.
