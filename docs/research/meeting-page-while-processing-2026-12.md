# The meeting page while Sokki processes (2026-12-15)

**Task** (Robin, 15 Dec 2026, on a screenshot of the page that showed only
a spinner while a meeting was processed): "instead of this view, I should
be able to drop my own notes, and see the transcript already. And only on
the summary page should there be the summary still bein processed. And I
should already be able say whether I want to send out the summary or not."

## What Sokki does now

MEETINGS.md, "While the meeting is processed". In short (design B): the two
columns of the recording page stay until the note is done. Left: title,
speakers, the send line, the step, the notes field. Right: the live text,
then the finished transcript before the summary. Then the reader with its
tabs.

How notes reach the summary: processing used to read `notes.md` once, at
its start. It now reads it again right before the summary
(`sokki_engine::Deps::own_notes_now`). Measured in the engine test
`notes_typed_while_processing_reach_the_summary` (made-up lines). Lines
typed after that point stay in the notes but not in the note's section or
the summary (KNOWN_ISSUES PP1).

## Versions shown (canvas "Sokki · Meeting während der Verarbeitung", 15 Dec 2026)

| Version | What | Outcome |
|---|---|---|
| A | The page looks as when done (same tabs); only the summary tab spins | dropped: the transcript and the notes are two tabs apart; was built first as the recommendation, then replaced |
| **B** | Two columns as while recording: notes left, transcript right; the summary's state above the notes | **picked** 16.12. ("Man sieht das Transkript noch, kann noch Notizen weiter schreiben") |
| C | One page: notes, summary placeholder and transcript under each other | dropped |
| D | Opens on the summary tab with the steps and a big "send yes/no" | dropped |

Robin also asked whether board B looked "slightly" different from the real
app. It did: it was drawn by hand. The notes field had a blue frame, the
right column showed speaker names under "TRANSKRIPT" while the live text
has none, it had a toolbar and a switch for sending. The build takes the
real recording page instead: a plain notes field, the right column of the
live text (header "Transkript", its lines with times; speakers once the
transcript is done), and the send line known from the 15-minute mail
instead of the switch.

Failed summaries (asked in the same message): tried again 10 s after each
try (before: 10 min, 30 min, 2 h, then only by hand). After the second
review (16 Dec 2026) the retry slows to every 10 min after 30 tries and
covers meetings of the last day only: a summary that can never work (note
too long, rejected key) must not keep the ~6 GB model or a subscription
busy every 10 s. No summary in Robin's 107 meetings was missing on 16 Dec
2026 (index), so no real case yet (KNOWN_ISSUES PP5).

## Tests

- `tests/processing-page.spec.ts` (fake app, made-up meeting): notes typed
  while processing, live text, summary tab waits, send/hold calls, the
  typed notes and the open tab survive the switch to done.
- `scripts/test-meeting.sh` with `MAIL_CHOICE=hold|send MAIL_AUTO=0|1`
  (Sokki Test, made-up `say` audio from `$SOKKI_EVALS/fix-word`, fake
  CLI, dry mail to a made-up calendar): results below.

## Results (15 Dec 2026, Sokki Test, M1 Pro)

`MAIL_CHOICE=… scripts/test-meeting.sh Kolibri-0.wav Velmora-1.wav 15`
(`fix-word-v1` sample), fake CLI, dry mail due 5 s after the note,
processing paused 3 s before the summary (`SOKKI_TEST_BEFORE_SUMMARY_S`):

| Run | Said while processing | Mails | Line typed 1 s after the stop in "Meine Notizen" |
|---|---|---|---|
| auto on, "Nicht senden" | 1 s after the stop | 0 (want 0) | yes (2 of 2 lines) |
| auto on, "Senden" | 1 s after the stop | 1, to the named speaker (want 1) | – |
| auto off, "Senden" | 1 s after the stop | 1 (want 1) | – |

Playwright: `tests/processing-page.spec.ts` 4/4, `tests/own-notes.spec.ts`
4/4. Engine: `notes_typed_while_processing_reach_the_summary`.

### Retry of a failed summary (16 Dec 2026, Sokki Test)

`NO_BUILTIN=1 MAIL_CHOICE=send MAIL_AUTO=1 scripts/test-meeting.sh …` with
the fake CLI answering garbage and the test app's own copy of the
built-in model moved aside (else it takes over and nothing fails): the
summary failed at the stop + 4 s, the fake CLI was switched to "ok", the
background retry wrote the summary 18 s after the failure (10 s wait + the
10 s tick), and the mail went once. Playwright after the switch to B:
`tests/processing-page.spec.ts` 5/5, `own-notes` and `live-tail` green.
