# The notes mail waits 15 minutes (2026-12-03)

**Task** (Robin, 3 Dec 2026, after the speaker-rename fix): a wrong name in
the summary went out by mail before anyone could fix it. Robin: "Keine
Korrektur verschicken. Aber vielleicht generell 15 min warten bis die
summary verschickt wird, dann kann das vorher auffallen?"

## What Sokki does

- The automatic notes mail (`meetings.mail_notes_auto`) is planned 15
  minutes after the note is done (`MeetingRecord.mail_at`, `mail.rs`
  `AUTO_DELAY`) instead of going at once. A background tick every 10 s
  sends what is due; it waits while a meeting records or a renamed
  speaker's summary is being brought along. The plan survives a quit: the
  mail goes after the next start if the meeting is still from the last day.
- The mail is made when it goes, so a rename (or an edit of the note) in
  the wait is in it.
- In the meeting, one line under the speakers: "Notizen gehen um 14:47 an
  Lea Brandt, Jonas Weber · Jetzt senden · Nicht senden". "Jetzt senden"
  sends at once, "Nicht senden" holds it (`mail_held`); the toolbar's "An
  alle senden" still sends by hand. No banner for the wait (banners piled up,
  Robin 01.12.); the banner when the mail went stays.
- Not sent again after a fix (decided: "Keine Korrektur verschicken").

## Versions shown (canvas "Offen", 3 Dec 2026, fake-app screenshots)

| Version | What | Outcome |
|---|---|---|
| A | The toolbar button reads "Geht um 14:47 raus"; a click shows recipients with both buttons | dropped: recipients only after a click |
| **B** | One line under the speakers with both actions | **picked** ("passt, so machen! B") |
| C | A card above the summary asking to check the names | dropped: loud, every fresh note opens with it for 15 min |
| D | Toolbar "Jetzt senden 14:47" plus × | dropped: recipients hidden; the first draft was too wide and the toolbar hid its other buttons |

The older drafts "Ablauf 1, 2, 4" (send flow, 29.11., Robin picked 3) left
the canvas page "Offen" in the same cleanup.

## Tests

- `tests/mail-delay.spec.ts` (fake app): the line, "Nicht senden" and
  "Jetzt senden" call the backend; screenshot for the canvas board
  "S-Mail-wartet".
- `scripts/night/test-mail-delay.sh` (Sokki Test, off-screen, dry send to a
  file): the mail goes when due, a rename in the wait changes recipients and
  summary, a held mail never goes. Result: see the handover.
